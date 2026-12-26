//! Whole worker runs with a fake agent CLI and a fake toolchain: from a task to a new version of
//! the game.

use jg_domain::asset::Badge;
use jg_domain::common::{RelPath, RunId, TaskId};
use jg_domain::event::{Outcome, Role, StateKind};
use jg_domain::project::Target;
use jg_domain::review::{Review, Verdict, Weight};
use jg_domain::snapshot::{RunState, RunSummary};
use jg_domain::task::{Department, Task, TaskStatus, write_task};
use jg_domain::version::{Version, VersionState, sorted, version_picture};
use jg_protocol::PlayBuild;
use time::macros::date;

use super::*;

/// The fake Rust also has a `cargo` that "builds" a game. Its tests fail while a file of the game
/// says "broken".
const FAKE_TOOLS: &str = r#"
cat > "$CARGO_HOME/bin/cargo" <<'END'
#!/bin/sh
case "$1" in
  build)
    echo "Compiling the game"
    mkdir -p "$CARGO_TARGET_DIR/debug" && cat ./*.txt > "$CARGO_TARGET_DIR/debug/game" ;;
  test)
    if grep -q broken ./*.txt; then echo "it is broken"; exit 1; fi ;;
  run)
    if [ "$GAME_SHOT_SCENE" = replay ]; then
      echo "GAME_STATE step 1200: $(grep "^$GAME_SEED " replay-hashes.txt | cut -d' ' -f2) (x)"
    else
      echo picture > "$GAME_SHOT"
    fi ;;
esac
END
cat > "$bin/wasm-bindgen-0.2.130/wasm-bindgen" <<'END'
#!/bin/sh
mkdir -p "$7" && echo wasm > "$7/game_bg.wasm"
END
printf '#!/bin/sh\n' > "$bin/binaryen-134.a/bin/wasm-opt"
chmod +x "$CARGO_HOME/bin/cargo" "$bin/wasm-bindgen-0.2.130/wasm-bindgen" \
  "$bin/binaryen-134.a/bin/wasm-opt"
"#;

struct Studio {
    service: Service,
    client: Client,
    project: ProjectId,
    root: PathBuf,
    folder: TempDir,
}

/// A new game with every tool ready, or `None` when this computer cannot run the test.
async fn studio() -> Option<Studio> {
    studio_with(CLAUDE_CODE).await
}

const CLAUDE_CODE: &str = "claude-code";
const CODEX: &str = "codex";

async fn studio_with(agent: &str) -> Option<Studio> {
    studio_for("A knight made of moss", agent).await
}

async fn studio_for(idea: &str, agent: &str) -> Option<Studio> {
    let folder = tempfile::tempdir().unwrap();
    let tools = folder.path().join("tools");
    let fake = format!("{FAKE_RUSTUP_INIT}{FAKE_TOOLS}");
    let rustup_init = program(&tools, "rustup-init", &fake);
    let fake = include_str!("worker.py").replace("PROTOCOL_VERSION", &PROTOCOL_VERSION.to_string());
    let fake = program(&tools, "agent", &fake);
    let service = start_with(|command| {
        command
            .env("JAMGOBLIN_RUSTUP_INIT", rustup_init)
            .env("JAMGOBLIN_CLAUDE_PATH", &fake)
            .env("JAMGOBLIN_CODEX_PATH", &fake);
    })
    .await;
    let mut client = Client::ready(&service).await;
    client.toolchain_pushes = true;
    let mut pushed = Vec::new();
    client
        .command_with(CommandBody::CheckToolchain, &mut pushed)
        .await;
    let status = client
        .toolchain_until(&mut pushed, |status| !status.parts.is_empty())
        .await;
    let missing = status
        .parts
        .iter()
        .find(|part| part.part != Part::Rust && part.state != PartState::Ready);
    if let Some(missing) = missing {
        eprintln!("skipped: {missing:?}");
        return None;
    }
    let install = CommandBody::InstallToolchain {
        accept_build_tools_licence: false,
    };
    client.done(install).await;
    client
        .toolchain_until(&mut Vec::new(), |status| {
            !status.installing && state(status, Part::Rust) == Some(PartState::Ready)
        })
        .await;
    client.toolchain_pushes = false;
    if agent == CODEX {
        client.log_in_to_codex().await;
    }

    let start = CommandBody::StartIdea {
        idea: idea.to_owned(),
        targets: vec![Target::Ios],
    };
    let (draft, _) = created(client.command(start).await);
    // Pec first writes the card.
    let started = Instant::now();
    while is_rejected(&client.change_card(&draft).await) {
        assert!(started.elapsed() < WAIT, "there is no card");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let (project, path) = client.make_game(&draft, folder.path()).await;
    client.subscribe(&project).await;
    Some(Studio {
        service,
        client,
        project,
        root: path,
        folder,
    })
}

impl Client {
    async fn done(&mut self, body: CommandBody) {
        let reply = self.command(body).await;
        assert_eq!(reply, ReplyResult::Ok(ReplyBody::Done));
    }
}

impl Studio {
    fn add_task(&self, id: u32, title: &str) {
        let task = Task {
            id: TaskId(id),
            title: title.to_owned(),
            status: TaskStatus::Open,
            department: Department::Code,
            milestone: "First playable".to_owned(),
            depends_on: Vec::new(),
            thing: None,
            note: None,
            created: date!(2026 - 12 - 22),
            updated: date!(2026 - 12 - 22),
            body: "## Goal\n\nDo it.\n".to_owned(),
        };
        let folder = self.root.join(".jamgoblin/tasks");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(format!("{id:04}-t.md")), write_task(&task)).unwrap();
    }

    fn snapshot(&self) -> ProjectSnapshot {
        jg_store::load_project(&self.root).unwrap()
    }

    fn worker(&self, task: u32) -> Option<RunSummary> {
        let runs = self.snapshot().runs.into_iter();
        runs.filter(|run| run.role == Role::Worker && run.task == Some(TaskId(task)))
            .max_by_key(|run| run.started)
    }

    fn reviews(&self) -> Vec<Review> {
        let reviews = self.snapshot().reviews.into_iter();
        reviews.map(|entry| entry.parsed.unwrap()).collect()
    }

    fn reviewers(&self) -> Vec<RunSummary> {
        let runs = self.snapshot().runs.into_iter();
        let mut runs: Vec<_> = runs.filter(|run| run.role == Role::Reviewer).collect();
        runs.sort_by_key(|run| run.started);
        runs
    }

    /// Waits until the files on disk are as they should be.
    async fn until<T>(&self, what: &str, look: impl Fn(&Self) -> Option<T>) -> T {
        let started = Instant::now();
        loop {
            if let Some(found) = look(self) {
                return found;
            }
            assert!(
                started.elapsed() < 3 * WAIT,
                "{what}: {:#?}",
                self.snapshot().runs
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    async fn until_state(&self, task: u32, state: RunState) -> RunSummary {
        self.until(&format!("task {task} is not {state:?}"), |studio| {
            studio.worker(task).filter(|run| run.state == state)
        })
        .await
    }

    fn status(&self, task: u32) -> TaskStatus {
        let tasks = self.snapshot().tasks;
        let mut tasks = tasks.iter().filter_map(|entry| entry.ok());
        tasks.find(|item| item.id == TaskId(task)).unwrap().status
    }

    async fn until_done(&self, task: u32) {
        self.until(&format!("task {task} is not done"), |studio| {
            (studio.status(task) == TaskStatus::Done).then_some(())
        })
        .await;
    }

    fn log(&self, run: &RunId) -> Vec<Event> {
        let path = jg_store::log_path(&self.root, &LogRef::Run(run.clone())).unwrap();
        let lines = jg_store::read_lines(&path, 0, u32::MAX).unwrap();
        lines.into_iter().map(|line| line.event).collect()
    }

    /// Asks for the program of `main` and waits for it. Also returns its newest version.
    async fn play(&mut self) -> (PathBuf, Option<u32>) {
        self.play_version(None).await
    }

    async fn play_version(&mut self, wanted: Option<u32>) -> (PathBuf, Option<u32>) {
        let project = self.project.clone();
        let mut pushed = Vec::new();
        let play = CommandBody::Play {
            project,
            version: wanted,
        };
        let reply = self.client.command_with(play, &mut pushed).await;
        assert_eq!(reply, ReplyResult::Ok(ReplyBody::Done));
        let mut pushed = pushed.into_iter();
        loop {
            let push = match pushed.next() {
                Some(push) => push,
                None => self.client.push().await,
            };
            if let PushEvent::PlayBuild { build, version, .. } = push
                && version == wanted
            {
                match build {
                    PlayBuild::Ready {
                        program, version, ..
                    } => return (program, version),
                    PlayBuild::Failed { reason } => panic!("{reason}"),
                    PlayBuild::Building { .. } => {}
                }
            }
        }
    }

    fn versions(&self) -> Vec<(u32, String, VersionState)> {
        let versions = self.snapshot().versions;
        let state = |version: &Version| (version.number, version.name.clone(), version.state);
        sorted(&versions).into_iter().map(state).collect()
    }

    fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(args)
            .current_dir(&self.root)
            .output()
            .unwrap();
        String::from_utf8(output.stdout).unwrap()
    }
}

#[tokio::test]
async fn an_idea_becomes_one_game() {
    let Some(studio) = studio_for("A comet brings the post", CLAUDE_CODE).await else {
        return;
    };
    assert_eq!(studio.root.file_name().unwrap(), "comet-post");
    studio
        .until("there is no task", |studio| {
            studio.snapshot().tasks.first().cloned()
        })
        .await;
    studio.until_done(1).await;
    let snapshot = studio.snapshot();
    assert_eq!(snapshot.checks, []);
    let titles: Vec<_> = snapshot
        .tasks
        .iter()
        .map(|task| &task.ok().unwrap().title)
        .collect();
    assert_eq!(titles, ["The rocket flies"]);
    // The talk about the idea came along.
    let LogRef::Chat(day) = snapshot.chat[0].log else {
        panic!("no chat");
    };
    let chat = jg_store::log_path(&studio.root, &LogRef::Chat(day)).unwrap();
    let lines = jg_store::read_lines(&chat, 0, u32::MAX).unwrap();
    let said: Vec<_> = lines
        .iter()
        .filter_map(|line| match &line.event {
            Event::Message { role, text, .. } if role == "director" => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(said, ["A comet brings the post", "Make it"]);
}

#[tokio::test]
async fn a_task_becomes_a_new_version_of_the_game() {
    let Some(mut studio) = studio().await else {
        return;
    };
    studio.add_task(1, "Jump");
    // The first build has the game of the template, so it names no run.
    let run = loop {
        if let PushEvent::WebBuild { build, .. } = studio.client.push().await {
            match build {
                WebBuild::Ready {
                    run: Some(run),
                    folder,
                } => {
                    assert!(folder.join("index.html").is_file());
                    break run;
                }
                WebBuild::Failed { reason } => panic!("{reason}"),
                _ => {}
            }
        }
    };
    studio.until_done(1).await;
    assert_eq!(studio.worker(1).unwrap().run, run);
    let jump = studio.root.join("game/jump.txt");
    assert_eq!(std::fs::read_to_string(jump).unwrap(), "fixed");

    let checks: Vec<(bool, String)> = studio
        .log(&run)
        .into_iter()
        .filter_map(|event| match event {
            Event::ToolResult {
                call_id,
                ok,
                summary,
                ..
            } if call_id.starts_with("check-") || call_id == "review-1" => Some((ok, summary)),
            _ => None,
        })
        .collect();
    let failed = "The tests check failed:\n\nit is broken".to_owned();
    let passed = (true, "Passed".to_owned());
    let review = (true, "It found nothing that must change".to_owned());
    assert_eq!(checks, [(false, failed), passed.clone(), review, passed]);

    studio
        .until("no picture", |studio| studio.snapshot().game_preview)
        .await;
    studio
        .until("the logs are not saved", |studio| {
            let saved = studio.git(&["ls-tree", "-r", "--name-only", "jamgoblin/runs"]);
            saved.contains(run.as_str()).then_some(())
        })
        .await;
    assert!(
        studio
            .git(&["log", "--format=%s", "main"])
            .starts_with("Finish 0001: Jump\n")
    );
    assert_eq!(studio.git(&["status", "--porcelain"]), "");

    // The stage has the program of this version.
    let (program, by) = studio.play().await;
    assert_eq!(by, Some(1));
    let versions = studio.snapshot().versions;
    let version = versions[0].ok().unwrap();
    assert_eq!(version.run, Some(run));
    assert_eq!(version.what.as_deref(), Some("It is fixed"));
    assert_eq!(version.before, None);
    let picture = studio.root.join(version_picture(1).as_str());
    assert!(picture.is_file());
    assert!(std::fs::read_to_string(&program).unwrap().contains("fixed"));
    assert!(program.with_file_name("assets").is_dir());
}

#[tokio::test]
async fn the_director_goes_back_and_forward() {
    use VersionState::{Kept, Left, New};
    let Some(mut studio) = studio().await else {
        return;
    };
    for (task, title) in [(1, "Knight"), (2, "Cape"), (3, "Moon")] {
        studio.add_task(task, title);
        studio.until_done(task).await;
    }
    let version = |number: u32, name: &str, state| (number, name.to_owned(), state);
    assert_eq!(
        studio.versions(),
        [
            version(1, "Knight", Kept),
            version(2, "Cape", New),
            version(3, "Moon", New)
        ]
    );
    let game = |studio: &Studio| studio.git(&["rev-parse", "main:game"]);
    let newest = game(&studio);
    let has = |studio: &Studio| {
        let has = |name: &str| studio.root.join(format!("game/{name}.txt")).is_file();
        [has("knight"), has("cape"), has("moon")]
    };
    // The director's own work in another file, not in git yet.
    let mine = studio.root.join("game/mine.txt");
    std::fs::write(&mine, "mine").unwrap();

    let project = studio.project.clone();
    let go = |version: u32| CommandBody::GoToVersion {
        project: project.clone(),
        version,
    };
    studio.client.done(go(1)).await;
    assert_eq!(has(&studio), [true, false, false]);
    assert_eq!(
        studio.versions(),
        [
            version(1, "Knight", Kept),
            version(2, "Cape", Left),
            version(3, "Moon", Left)
        ]
    );
    let first = studio.play().await;
    assert_eq!(first.1, Some(1));
    // An older program is built again.
    std::fs::remove_dir_all(first.0.parent().unwrap()).unwrap();
    assert_eq!(studio.play_version(Some(1)).await, first);
    assert!(first.0.is_file());

    studio.client.done(go(3)).await;
    assert_eq!(game(&studio), newest);
    assert_eq!(has(&studio), [true, true, true]);
    assert_eq!(studio.play().await.1, Some(3));
    assert!(
        is_rejected(&studio.client.command(go(3)).await),
        "it is there"
    );
    assert!(is_rejected(&studio.client.command(go(9)).await));

    // The next work stands on what the director chose.
    studio.client.done(go(2)).await;
    studio.add_task(4, "Sun");
    studio.until_done(4).await;
    assert_eq!(has(&studio), [true, true, false]);
    let keep = |version: u32| CommandBody::KeepVersion {
        project: project.clone(),
        version,
    };
    studio.client.done(keep(4)).await;
    assert!(is_rejected(&studio.client.command(keep(3)).await));
    assert_eq!(
        studio.versions()[1..],
        [
            version(2, "Cape", Kept),
            version(3, "Moon", Left),
            version(4, "Sun", Kept)
        ]
    );
    let versions = studio.snapshot().versions;
    assert_eq!(versions[3].ok().unwrap().before, Some(2));
    assert_eq!(std::fs::read_to_string(&mine).unwrap(), "mine");
    assert_eq!(studio.git(&["status", "--porcelain"]), "?? game/mine.txt\n");
}

#[tokio::test]
async fn the_stage_gets_a_program_between_two_runs() {
    let Some(mut studio) = studio().await else {
        return;
    };
    // The game of the template, before any run.
    let (first, by) = studio.play().await;
    assert_eq!(by, None);

    // A run stops with work in its folder. The program is still the one of `main`.
    studio.add_task(1, "Wait");
    let run = studio.until_state(1, RunState::Working).await.run;
    let project = studio.project.clone();
    let stop = CommandBody::StopRun {
        project: project.clone(),
        run: run.clone(),
    };
    studio.client.done(stop).await;
    studio.until_state(1, RunState::Paused).await;
    std::fs::remove_dir_all(first.parent().unwrap()).unwrap();
    assert_eq!(studio.play().await.0, first);

    let resume = CommandBody::ResumeRun { project, run };
    studio.client.done(resume).await;
    studio.until_done(1).await;
}

#[tokio::test]
async fn codex_works_too_and_another_tool_can_go_on() {
    let Some(mut studio) = studio_with(CODEX).await else {
        return;
    };
    studio.add_task(1, "Jump");
    studio.until_done(1).await;
    studio.add_task(2, "Limit");
    let limited = studio.until_state(2, RunState::Paused).await;
    assert!(limited.until.is_some());
    let run = limited.run;
    // The limit is only the one of Codex, so the run goes on at once.
    let choose = CommandBody::UseAgent {
        runtime: CLAUDE_CODE.to_owned(),
    };
    studio.client.done(choose).await;
    studio.until_done(2).await;
    // Claude Code does not get the session of Codex.
    let sessions: Vec<_> = studio
        .log(&run)
        .into_iter()
        .filter_map(|event| match event {
            Event::RunStarted {
                runtime, session, ..
            } => Some((runtime, session.unwrap())),
            _ => None,
        })
        .collect();
    let session = |runtime: &str, id: &str| (runtime.to_owned(), id.to_owned());
    assert_eq!(
        sessions,
        [session(CODEX, "codex-1"), session(CLAUDE_CODE, "claude-1")]
    );
}

#[tokio::test]
async fn a_question_goes_to_the_director_and_the_answer_back() {
    let Some(mut studio) = studio().await else {
        return;
    };
    studio.add_task(1, "Ask");
    studio.add_task(2, "Other");
    let run = studio.until_state(1, RunState::Waiting).await;
    // The other task does not wait.
    studio.until_done(2).await;
    let decision = run.decision.unwrap();
    // The producer gives the question its options.
    studio
        .until("the question has no options", |studio| {
            let decisions = studio.snapshot().decisions;
            let mut decisions = decisions.iter().filter_map(|entry| entry.ok());
            decisions.find(|item| item.id == decision && item.options.len() == 2)?;
            Some(())
        })
        .await;
    let decide = CommandBody::Decide {
        project: studio.project.clone(),
        decision,
        choice: "High".to_owned(),
    };
    studio.client.done(decide).await;
    studio.until_done(1).await;
    assert_eq!(studio.worker(1).unwrap().run, run.run, "the same run");
    let answer = std::fs::read_to_string(studio.root.join("game/ask.txt")).unwrap();
    assert_eq!(answer, "high");
}

#[tokio::test]
async fn runs_stop_and_go_on() {
    let Some(mut studio) = studio().await else {
        return;
    };
    studio.add_task(1, "Wait");
    let run = studio.until_state(1, RunState::Working).await.run;
    let project = studio.project.clone();
    let stop = CommandBody::StopRun {
        project: project.clone(),
        run: run.clone(),
    };
    studio.client.done(stop.clone()).await;
    let stopped = studio
        .until("not stopped", |studio| {
            studio
                .worker(1)
                .filter(|run| run.state == RunState::Paused && run.outcome.is_some())
        })
        .await;
    assert_eq!(stopped.outcome, Some(Outcome::Cancelled));
    // It waits for the director, and does not start again by itself.
    studio.add_task(2, "Other");
    studio.until_done(2).await;
    assert_eq!(studio.status(1), TaskStatus::Active);
    assert!(is_rejected(&studio.client.command(stop).await));

    let resume = CommandBody::ResumeRun { project, run };
    studio.client.done(resume.clone()).await;
    studio.until_done(1).await;
    assert!(is_rejected(&studio.client.command(resume).await));
}

#[tokio::test]
async fn the_goblins_rest_until_the_director_wakes_them() {
    let Some(mut studio) = studio().await else {
        return;
    };
    studio.add_task(1, "Wait");
    let run = studio.until_state(1, RunState::Working).await.run;
    studio.client.done(CommandBody::Rest { rests: true }).await;
    let paused = studio.until_state(1, RunState::Paused).await;
    assert_eq!(paused.outcome, Some(Outcome::Paused));
    studio.add_task(2, "Other");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(studio.worker(2).is_none(), "no goblin works");
    studio.client.done(CommandBody::Rest { rests: false }).await;
    studio.until_done(1).await;
    studio.until_done(2).await;
    assert_eq!(studio.worker(1).unwrap().run, run);
}

#[tokio::test]
async fn the_director_leaves_work_out_and_answers_for_a_file() {
    let Some(mut studio) = studio().await else {
        return;
    };
    studio.add_task(1, "Wait");
    let run = studio.until_state(1, RunState::Working).await.run;
    let project = studio.project.clone();
    let leave = CommandBody::LeaveOut {
        project: project.clone(),
        task: TaskId(1),
    };
    let refused = studio.client.command(leave.clone()).await;
    assert!(is_rejected(&refused), "a goblin works on it");
    let stop = CommandBody::StopRun {
        project: project.clone(),
        run,
    };
    studio.client.done(stop).await;
    studio.until_state(1, RunState::Paused).await;
    studio.client.done(leave.clone()).await;
    assert_eq!(studio.status(1), TaskStatus::Done);
    assert!(is_rejected(&studio.client.command(leave).await));

    let media = RelPath::new("game/assets/photo.png");
    std::fs::create_dir_all(studio.root.join("game/assets")).unwrap();
    std::fs::write(studio.root.join(media.as_str()), "a picture").unwrap();
    let answer = |yours| CommandBody::AnswerRights {
        project: project.clone(),
        media: media.clone(),
        yours,
    };
    let badge = |studio: &Studio| {
        let assets = studio.snapshot().assets;
        assets.iter().find(|a| a.media == media).unwrap().badge
    };
    assert_eq!(badge(&studio), Badge::Unknown);
    for (yours, now) in [(false, Badge::Placeholder), (true, Badge::Sellable)] {
        studio.client.done(answer(yours)).await;
        assert_eq!(badge(&studio), now);
    }
    let none = CommandBody::AnswerRights {
        project: project.clone(),
        media: RelPath::new("game/assets/none.png"),
        yours: true,
    };
    assert!(is_rejected(&studio.client.command(none).await));
}

#[tokio::test]
async fn the_worker_repairs_what_the_reviewer_found() {
    let Some(studio) = studio().await else {
        return;
    };
    studio.add_task(1, "Fall");
    studio.until_done(1).await;
    let fall = std::fs::read_to_string(studio.root.join("game/fall.txt")).unwrap();
    assert_eq!(fall, "repaired");
    assert!(!studio.root.join("game/stolen.txt").exists());
    let reviews = studio.reviews();
    assert_eq!(reviews.len(), 1, "one round only");
    assert_eq!(reviews[0].verdict, Verdict::Findings);
    let weights: Vec<_> = reviews[0].findings.iter().map(|f| f.weight).collect();
    assert_eq!(weights, [Weight::Must, Weight::Could]);
    assert_eq!(reviews[0].body, "## Not checked\n\nThe boss\n");
    let reviewers = studio.reviewers();
    assert_eq!(reviewers.len(), 1);
    assert_eq!(reviewers[0].outcome, Some(Outcome::Done));
    assert_eq!(studio.versions().len(), 1, "{:?}", studio.versions());
}

#[tokio::test]
async fn an_opinion_never_blocks() {
    let Some(studio) = studio().await else {
        return;
    };
    studio.add_task(1, "Silent");
    studio.until_done(1).await;
    let reviews = studio.reviews();
    assert_eq!(reviews[0].verdict, Verdict::Unfinished);
    assert!(reviews[0].body.contains("it has no words"));
    assert_eq!(studio.reviewers()[0].outcome, Some(Outcome::Failed));
}

#[tokio::test]
async fn a_review_waits_for_the_end_of_a_limit() {
    let Some(mut studio) = studio().await else {
        return;
    };
    studio.add_task(1, "Tired");
    let run = studio.until_state(1, RunState::Paused).await;
    assert!(run.until.is_some());
    assert_eq!(studio.reviews(), []);
    let resume = CommandBody::ResumeRun {
        project: studio.project.clone(),
        run: run.run,
    };
    // The run says that it pauses, and then it ends.
    let started = Instant::now();
    while is_rejected(&studio.client.command(resume.clone()).await) {
        assert!(started.elapsed() < WAIT, "the run does not go on");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    studio.until_done(1).await;
    assert_eq!(studio.reviews()[0].verdict, Verdict::Pass);
    assert_eq!(studio.reviewers().len(), 2);
}

#[tokio::test]
async fn a_stopped_review_begins_again() {
    let Some(mut studio) = studio().await else {
        return;
    };
    studio.add_task(1, "Slow");
    let reviews = |studio: &Studio| !studio.reviewers().is_empty();
    studio
        .until("nobody reviews", |studio| reviews(studio).then_some(()))
        .await;
    let run = studio.worker(1).unwrap().run;
    let project = studio.project.clone();
    let stop = CommandBody::StopRun {
        project: project.clone(),
        run: run.clone(),
    };
    studio.client.done(stop).await;
    let stopped = studio.until_state(1, RunState::Paused).await;
    assert_eq!(stopped.outcome, Some(Outcome::Cancelled));
    let outcomes = |studio: &Studio| -> Vec<_> {
        let reviewers = studio.reviewers().into_iter();
        reviewers.map(|run| run.outcome).collect()
    };
    assert_eq!(outcomes(&studio), [Some(Outcome::Cancelled)]);
    assert_eq!(studio.reviews(), []);

    let resume = CommandBody::ResumeRun {
        project,
        run: run.clone(),
    };
    studio.client.done(resume).await;
    studio.until_done(1).await;
    assert_eq!(studio.worker(1).unwrap().run, run);
    assert_eq!(studio.reviews()[0].verdict, Verdict::Pass);
    // Both can start in the same second, so their order is open.
    let ends = outcomes(&studio);
    assert_eq!(ends.len(), 2);
    assert!(ends.contains(&Some(Outcome::Cancelled)) && ends.contains(&Some(Outcome::Done)));
}

#[tokio::test]
async fn a_quit_pauses_the_run_and_the_next_start_goes_on() {
    let Some(mut studio) = studio().await else {
        return;
    };
    studio.add_task(1, "Wait");
    let run = studio.until_state(1, RunState::Working).await.run;
    studio.client.done(CommandBody::PauseAll).await;
    let Studio {
        mut service,
        client,
        root,
        folder,
        ..
    } = studio;
    drop(client);
    // The idle time is a minute, but after a quit the service leaves at once.
    let started = Instant::now();
    while service.child.try_wait().unwrap().is_none() {
        assert!(started.elapsed() < 3 * WAIT, "the service did not exit");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    let tools = folder.path().join("tools");
    let home = service.home.clone();
    let next = start_in(home, |command| {
        command.env("JAMGOBLIN_CLAUDE_PATH", tools.join("agent"));
    })
    .await;
    let mut client = Client::ready(&next).await;
    let project = client.open(&root).await;
    let studio = Studio {
        service: next,
        client,
        project,
        root,
        folder,
    };
    studio.until_done(1).await;
    assert_eq!(studio.worker(1).unwrap().run, run);
    let states: Vec<Event> = studio
        .log(&run)
        .into_iter()
        .filter(|event| matches!(event, Event::State { .. } | Event::RunEnded { .. }))
        .collect();
    assert!(
        matches!(
            &states[..],
            [
                Event::RunEnded {
                    outcome: Outcome::Paused,
                    reason: Some(_)
                },
                Event::State {
                    state: StateKind::Working,
                    ..
                },
                Event::RunEnded {
                    outcome: Outcome::Done,
                    ..
                }
            ]
        ),
        "{states:#?}"
    );
    drop(studio.service);
}
