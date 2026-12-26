//! One worker run: the agent's sessions on one task, the service's check after them, and the way
//! into the game. Everything that decides how it goes on is in its run log.

mod review;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, Result};
use jg_domain::card::write_card;
use jg_domain::common::{Entry, RelPath, RunId, TaskId};
use jg_domain::event::{AskKind, Event, Outcome, Role, StateKind};
use jg_domain::note::picture_path;
use jg_domain::project::Shape;
use jg_domain::review::needs_review;
use jg_domain::snapshot::{GAME_PREVIEW, ProjectSnapshot, RunState};
use jg_domain::task::{Department, Task, TaskStatus, write_task};
use jg_domain::version::version_picture;
use jg_drivers::{Session, SessionSpec, Tools};
use jg_engine_bevy::{Engine, Failure};
use jg_sandbox::SandboxSpec;
use time::OffsetDateTime;
use tokio::sync::{mpsc, watch};

use crate::agent_socket::AgentSocket;
use crate::git::{Git, Repo, task_branch, work_message};
use crate::merge::{Ask, Branch, Landed, Prepared};
use crate::projects::LoadedProject;
use crate::recorder::Recorder;
use crate::runs::{self, Next, Past};
use crate::tools::{Request, Run, WorkFolder, ask_question, find, set_status};
use crate::{Service, agents, builds, notes, plays, producer, versions};

/// The role, its rules and the engine's notes, in the order of `pack.toml`.
const INSTRUCTIONS: &[&str] = &[
    include_str!("../../../templates/process/roles/worker.md"),
    include_str!("../../../templates/process/rules/work.md"),
    include_str!("../../../templates/process/rules/director.md"),
    include_str!("../../../templates/process/rules/code.md"),
    include_str!("../../../templates/process/rules/assets.md"),
    include_str!("../../../templates/process/bevy/0.20/rules.md"),
    include_str!("../../../templates/process/bevy/0.20/api.md"),
];
const PACK: &str = include_str!("../../../templates/process/pack.toml");

/// The same for a reviewer.
const REVIEWER: &[&str] = &[
    include_str!("../../../templates/process/roles/reviewer.md"),
    include_str!("../../../templates/process/rules/work.md"),
    include_str!("../../../templates/process/rules/code.md"),
    include_str!("../../../templates/process/bevy/0.20/rules.md"),
];

/// When the vendor does not say when a limit ends.
pub const LIMIT_WAIT: Duration = Duration::from_mins(15);
pub const LIMIT_REASON: &str = "The subscription limit was reached";
pub const QUIT_REASON: &str = "Jam Goblin was closed";
/// A task gets one more try after a failed check. Then the director sees it.
const TRIES: usize = 2;
/// How often `main` can move during a check before the run gives up.
const LANDINGS: usize = 3;
const PREVIEW_SCENE: &str = "gameplay";
const PREVIEW_SIZE: (u32, u32) = (540, 960);
const WIDE_PREVIEW: (u32, u32) = (1280, 720);

/// Why a session or a check ended early.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stop {
    Director,
    Quit,
}

/// What the work of a run became.
struct Made {
    /// `None` when the game's files are the same.
    version: Option<u32>,
    /// The game's files on `main` then.
    tree: String,
}

struct Worker<'a> {
    service: &'a Arc<Service>,
    project: &'a Arc<LoadedProject>,
    task: TaskId,
    /// "Code 0003", for the commits.
    label: String,
    title: String,
    run: RunId,
    branch: String,
    recorder: Recorder,
    past: Past,
    /// The game's files that passed the check.
    checked: Option<String>,
    /// The log names the task already.
    begun: bool,
    /// The log says that the run works.
    working: bool,
    /// Sessions that ended without a result that can be used.
    lost: usize,
    stop: watch::Receiver<bool>,
}

/// Starts a run on a task, or goes on with one. An error means that nothing could be recorded.
pub async fn run(
    service: &Arc<Service>,
    project: &Arc<LoadedProject>,
    task: TaskId,
    resume: Option<RunId>,
    stop: watch::Receiver<bool>,
    set_live: impl FnOnce(&RunId),
) -> Result<()> {
    let snapshot = load(project).await?;
    let (_, item) =
        find(&snapshot.tasks, |item| item.id == task).context("the task file is gone")?;
    let known = resume.and_then(|id| snapshot.runs.iter().find(|run| run.run == id));
    let (recorder, past, id, working) = if let Some(summary) = known {
        let (recorder, lines) = runs::reopen(service, project, summary)?;
        let working = summary.state == RunState::Working;
        (recorder, Past::new(&lines), summary.run.clone(), working)
    } else {
        let id = runs::new_id("r")?;
        let recorder = runs::record(service, project, id.clone(), false)?;
        (recorder, Past::new(&[]), id, true)
    };
    set_live(&id);
    let mut worker = Worker {
        service,
        project,
        task,
        label: format!("{} {task}", department(item.department)),
        title: item.title.clone(),
        branch: task_branch(&task.to_string(), id.as_str()),
        run: id,
        recorder,
        past,
        checked: None,
        begun: known.is_some(),
        working,
        lost: 0,
        stop,
    };
    if let Err(error) = worker.go().await {
        tracing::warn!(project = project.id.as_str(), run = %worker.run, ?error, "a run failed");
        worker.fail(format!("{error:#}"))?;
    }
    worker.save_records("Update the plan").await;
    Ok(())
}

async fn load(project: &LoadedProject) -> Result<ProjectSnapshot> {
    let root = project.root.clone();
    Ok(tokio::task::spawn_blocking(move || jg_store::load_project(&root)).await??)
}

/// "Code", as in the messages of the commits.
fn department(department: Department) -> String {
    let word = department.as_str();
    let (first, rest) = word.split_at(1);
    format!("{}{rest}", first.to_uppercase())
}

/// The engine in the work folder of the workers.
pub fn engine(service: &Service, project: &LoadedProject, temp: PathBuf) -> Engine {
    Engine {
        tools: service.toolchain.tools(),
        root: project.work.folder.clone(),
        build: project.work.build.clone(),
        temp,
        denied: service.secret_paths.clone(),
    }
}

impl Worker<'_> {
    async fn go(&mut self) -> Result<()> {
        self.set_up().await?;
        loop {
            let next = std::mem::replace(&mut self.past.next, Next::Work);
            let goes_on = match next {
                Next::Check => self.check().await?,
                Next::Review => self.review().await?,
                next => self.session(next).await?,
            };
            if !goes_on {
                return Ok(());
            }
        }
    }

    /// The task is active, and the work folder has its branch.
    async fn set_up(&mut self) -> Result<()> {
        let project = self.project;
        let _main = project.work.main.lock().await;
        let new = !self.begun;
        let (task, branch) = (self.task, self.branch.clone());
        let message = self.message("Save the work");
        self.blocking(move |project| {
            let _head = project.work.head();
            set_status(project, task, TaskStatus::Active).map_err(anyhow::Error::msg)?;
            let repo = Repo::open(&project.root)?;
            versions::add_own(project, &repo.game_tree()?).map_err(anyhow::Error::msg)?;
            repo.commit_records("Update the plan")?;
            if let Some(parent) = project.work.folder.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let work = repo.work_folder(&project.work.folder)?;
            if new {
                work.start_task(&branch)
            } else {
                work.resume_task(&branch, &message)
            }
        })
        .await
    }

    async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Arc<LoadedProject>) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let project = Arc::clone(self.project);
        tokio::task::spawn_blocking(move || work(&project)).await?
    }

    fn message(&self, text: &str) -> String {
        work_message(&self.label, text, self.run.as_str())
    }

    /// One session of the agent. False when the run stops here.
    async fn session(&mut self, next: Next) -> Result<bool> {
        let snapshot = load(self.project).await?;
        let temp = tempfile::Builder::new().prefix("jg-").tempdir()?;
        let folder = temp.path().canonicalize()?;
        let (sender, mut requests) = mpsc::unbounded_channel();
        let socket = AgentSocket::open(
            &folder.join("s"),
            Run {
                project: Arc::clone(self.project),
                role: Role::Worker,
                task: Some(self.task),
                work_folder: Some(WorkFolder {
                    path: self.project.work.folder.clone(),
                    label: self.label.clone(),
                    run: self.run.clone(),
                }),
                secrets: Arc::clone(&self.service.secrets),
                requests: sender,
            },
        )?;
        let spec = self.spec(&snapshot, &next, folder, &socket)?;
        self.set_working(None)?;

        let mut session = Session::start(&spec)?;
        let mut ended = (Outcome::Failed, None);
        let mut greeted = false;
        let mut stopped = None;
        let mut asked = None;
        let mut questions = Vec::new();
        let mut closed = false;
        loop {
            tokio::select! {
                // A request comes before the end of the turn, so it is read first.
                biased;
                Some(request) = requests.recv() => match request {
                    Request::WriteAccess { path, reason } => {
                        asked = Some((path, reason));
                        session.stop(Outcome::Paused);
                    }
                    Request::Question { text } => questions.push(text),
                    Request::TaskClosed => closed = true,
                    Request::Review { .. } => {}
                },
                stop = self.stopped(), if stopped.is_none() => {
                    stopped = Some(stop);
                    session.stop(Outcome::Paused);
                }
                event = session.next() => match event {
                    None => break,
                    Some(Event::RunEnded { outcome, reason }) => ended = (outcome, reason),
                    Some(event) => {
                        greeted |= matches!(event, Event::RunStarted { .. });
                        self.hear(event)?;
                    }
                },
            }
        }
        session.end().await;
        drop(socket);
        self.recorder.end_turn()?;
        self.save_work().await?;

        if let Some((path, reason)) = asked {
            let ask = Ask {
                id: format!("write-{}", &runs::new_id("a")?.as_str()[2..]),
                kind: AskKind::WriteAccess,
                summary: reason,
                paths: vec![path],
            };
            return self.ask(ask);
        }
        if let Some(stop) = stopped {
            return self.pause(stop);
        }
        match ended {
            (Outcome::Paused, _) => {
                self.state(StateKind::Paused, Some(LIMIT_REASON))?;
                self.end(Outcome::Paused, None)
            }
            (Outcome::Done, _) if closed => {
                self.past.next = Next::Check;
                Ok(true)
            }
            (Outcome::Done, _) if !questions.is_empty() => self.wait_for(&questions).await,
            (Outcome::Done, _) => self.try_again(
                "the worker stopped before the task was done",
                Next::Tell(
                    "You ended your turn, but the task is not closed. If it is done, call \
                     `close_task`. If something is missing, finish it. If you cannot, say why in \
                     the task and stop."
                        .to_owned(),
                ),
            ),
            (_, reason) => {
                if !greeted {
                    // The CLI does not have the session any more, for example.
                    self.past.session = None;
                }
                let reason = reason.unwrap_or_else(|| "the agent tool failed".to_owned());
                self.try_again(&reason, next)
            }
        }
    }

    /// Records an event of the agent.
    fn hear(&mut self, event: Event) -> Result<()> {
        let event = match event {
            Event::RunStarted {
                ref session,
                ref runtime,
                ..
            } => {
                self.past.runtime.clone_from(runtime);
                if self.begun && *session == self.past.session {
                    return Ok(());
                }
                self.past.session.clone_from(session);
                self.begun = true;
                event
            }
            event => self.limited(event),
        };
        Ok(self.recorder.record(event)?)
    }

    /// Every goblin rests until the end of a limit.
    fn limited(&self, event: Event) -> Event {
        let Event::RateLimited { until, source } = event else {
            return event;
        };
        let until = until.unwrap_or_else(|| OffsetDateTime::now_utc() + LIMIT_WAIT);
        self.service.set_limit(Some(until));
        Event::RateLimited {
            until: Some(until),
            source,
        }
    }

    /// Returns when the director stops this run, lets the goblins rest, or quits the app.
    async fn stopped(&self) -> Stop {
        let mut stop = self.stop.clone();
        let director = async {
            if stop.wait_for(|stop| *stop).await.is_err() {
                std::future::pending::<()>().await;
            }
        };
        tokio::select! {
            () = director => Stop::Director,
            () = self.service.halt() => Stop::Quit,
        }
    }

    /// The check of the service, and then the way into the game. False when the run stops here.
    async fn check(&mut self) -> Result<bool> {
        self.set_working(None)?;
        self.past.checks += 1;
        let call_id = runs::check_call(self.past.checks);
        self.recorder.record(Event::ToolCall {
            tool: runs::CHECK.to_owned(),
            summary: "Jam Goblin checks the work".to_owned(),
            call_id: call_id.clone(),
            detail: None,
        })?;
        let result = |ok: bool, summary: String| Event::ToolResult {
            call_id: call_id.clone(),
            ok,
            summary,
            detail: None,
        };
        let project = self.project;
        let main = project.work.main.lock().await;
        for _ in 0..LANDINGS {
            let answers = self.past.answers.clone();
            let prepared = self.on_branch(move |branch, project| {
                let _head = project.work.head();
                branch.prepare(&answers)
            });
            let (at, changed, tree) = match prepared.await? {
                Prepared::Ready {
                    main,
                    changed,
                    tree,
                } => (main, changed, tree),
                Prepared::Ask(ask) => return self.ask(ask),
                Prepared::Fix(problem) => {
                    self.recorder.record(result(false, problem.clone()))?;
                    return self.checked(problem);
                }
            };
            if !changed.is_empty() && self.checked.as_ref() != Some(&tree) {
                let temp = tempfile::tempdir()?;
                let engine = engine(self.service, self.project, temp.path().to_path_buf());
                let checked = tokio::select! {
                    checked = engine.check(&|_| {}) => checked,
                    stop = self.stopped() => return self.pause(stop),
                };
                match checked {
                    Ok(()) => {}
                    Err(Failure::Game { stage, output }) => {
                        let problem = format!("The {stage} check failed:\n\n{output}");
                        self.recorder.record(result(false, problem.clone()))?;
                        return self.checked(problem);
                    }
                    Err(Failure::Engine(error)) => return Err(error),
                }
                self.checked = Some(tree);
            }
            if !self.past.reviewed && self.needs_review(&changed).await? {
                self.recorder.record(result(true, "Passed".to_owned()))?;
                self.past.next = Next::Review;
                return Ok(true);
            }
            match self.land(at).await? {
                (Landed::Moved, _) => {}
                (Landed::Blocked(paths), _) => anyhow::bail!(
                    "Your edits to these files are not saved in the game yet: {}. Save them with \
                     git, then resume this work",
                    paths.join(", ")
                ),
                (Landed::Done, made) => {
                    self.recorder.record(result(true, "Passed".to_owned()))?;
                    self.end(Outcome::Done, None)?;
                    self.finish(!changed.is_empty(), made, main).await?;
                    return Ok(false);
                }
            }
        }
        anyhow::bail!("the game changed again and again during the check")
    }

    async fn needs_review(&self, changed: &[RelPath]) -> Result<bool> {
        let snapshot = load(self.project).await?;
        let task = find(&snapshot.tasks, |item| item.id == self.task);
        Ok(task.is_some_and(|(_, task)| needs_review(task, changed)))
    }

    /// Moves `main` to the work, and writes the version that it makes. Also returns the version
    /// and the game's files of `main`.
    async fn land(&self, main: String) -> Result<(Landed, Made)> {
        let (task, run) = (self.task, self.run.clone());
        self.on_branch(move |branch, project| {
            let _head = project.work.head();
            let before = branch.repo.game_tree()?;
            let landed = branch.land(&main)?;
            let tree = branch.repo.game_tree()?;
            let mut version = None;
            if landed == Landed::Done && tree != before {
                match versions::add(project, &before, &tree, task, &run) {
                    Ok(number) => version = Some(number),
                    // The work is in the game. Only its jar is missing.
                    Err(reason) => tracing::warn!(reason, "cannot write the version"),
                }
            }
            Ok((landed, Made { version, tree }))
        })
        .await
    }

    /// Runs git work for this run's branch.
    async fn on_branch<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Branch<'_>, &LoadedProject) -> Result<T> + Send + 'static,
    ) -> Result<T> {
        let (name, label, run) = (self.branch.clone(), self.label.clone(), self.run.clone());
        self.blocking(move |project| {
            let (repo, git) = open(project)?;
            let branch = Branch {
                repo: &repo,
                work: &git,
                folder: &project.work.folder,
                root: &project.root,
                name: &name,
                label: &label,
                run: &run,
            };
            work(&branch, project)
        })
        .await
    }

    /// A failed check goes back to the same session once.
    fn checked(&mut self, problem: String) -> Result<bool> {
        self.past.failures += 1;
        if self.past.failures >= TRIES {
            return self.end(Outcome::Failed, Some(problem));
        }
        self.past.next = Next::Tell(problem);
        Ok(true)
    }

    /// The work is in the game: closes the task, keeps the program, takes the picture and starts the web
    /// build.
    async fn finish(
        &self,
        changed: bool,
        made: Made,
        main: tokio::sync::MutexGuard<'_, ()>,
    ) -> Result<()> {
        let task = self.task;
        let message = format!("Finish {}: {}", self.task, self.title);
        let finished = self.blocking(move |project| {
            let _head = project.work.head();
            set_status(project, task, TaskStatus::Done).map_err(anyhow::Error::msg)?;
            project.tidy_rights()?;
            let repo = Repo::open(&project.root)?;
            repo.commit_records(&message)
        });
        finished.await?;
        drop(main);
        if changed {
            plays::keep(self.service, self.project, None, &made.tree).await;
            builds::start_web_build(self.service, self.project);
            // Without a new picture the studio shows the last one.
            if let Err(error) = self.take_picture(made.version).await {
                tracing::warn!(?error, "no picture of the game");
            }
        }
        Ok(())
    }

    async fn take_picture(&self, version: Option<u32>) -> Result<()> {
        let temp = tempfile::tempdir()?;
        let folder = temp.path().canonicalize()?;
        let picture = folder.join("preview.png");
        let engine = engine(self.service, self.project, folder);
        let snapshot = load(self.project).await?;
        let shape = snapshot.config.ok().map(|config| config.shape);
        let size = if shape == Some(Shape::Wide) {
            WIDE_PREVIEW
        } else {
            PREVIEW_SIZE
        };
        let shot = engine.screenshot(PREVIEW_SCENE, size, &picture, &|_| {});
        tokio::select! {
            shot = shot => shot.map_err(|failure| match failure {
                Failure::Game { output, .. } => anyhow::anyhow!(output),
                Failure::Engine(error) => error,
            })?,
            () = self.service.quit() => return Ok(()),
        }
        if let Some(version) = version {
            let own = self.project.root.join(version_picture(version).as_str());
            tokio::fs::copy(&picture, own).await?;
        }
        // A rename, so nothing reads half a picture.
        let target = self.project.root.join(GAME_PREVIEW);
        let new = target.with_extension("new");
        tokio::fs::copy(&picture, &new).await?;
        tokio::fs::rename(&new, &target).await?;
        Ok(())
    }

    /// Commits what the agent left in the work folder.
    async fn save_work(&self) -> Result<()> {
        let message = self.message("Save the work");
        self.blocking(move |project| open(project)?.1.checkpoint(&message).map(drop))
            .await
    }

    /// Commits the tasks and decisions, and saves the run logs on their branch.
    async fn save_records(&self, message: &'static str) {
        save_records(self.project, message).await;
    }

    fn state(&mut self, state: StateKind, reason: Option<&str>) -> Result<()> {
        self.working = state == StateKind::Working;
        Ok(self.recorder.record(Event::State {
            state,
            reason: reason.map(str::to_owned),
            decision: None,
        })?)
    }

    /// A new run works from its first line, so only a run that stopped needs to say it.
    fn set_working(&mut self, reason: Option<&str>) -> Result<()> {
        if self.working && reason.is_none() {
            return Ok(());
        }
        self.state(StateKind::Working, reason)
    }

    fn end(&mut self, outcome: Outcome, reason: Option<String>) -> Result<bool> {
        self.recorder.record(Event::RunEnded { outcome, reason })?;
        Ok(false)
    }

    fn pause(&mut self, stop: Stop) -> Result<bool> {
        match stop {
            Stop::Quit => self.end(Outcome::Paused, Some(QUIT_REASON.to_owned())),
            // Cancelled and then paused: the scheduler leaves it until the director resumes it.
            Stop::Director => {
                self.end(Outcome::Cancelled, None)?;
                self.state(StateKind::Paused, Some("You stopped it"))?;
                Ok(false)
            }
        }
    }

    fn ask(&mut self, ask: Ask) -> Result<bool> {
        let reason = match ask.kind {
            AskKind::WriteAccess => "It asks to write outside its folder",
            AskKind::NewDependencies => "It asks to use new outside code",
            AskKind::DeletedFiles => "It asks to delete files",
        };
        self.recorder.record(Event::Ask {
            ask: ask.id,
            ask_kind: ask.kind,
            summary: ask.summary,
            paths: ask.paths,
        })?;
        self.state(StateKind::Paused, Some(reason))?;
        self.end(Outcome::Paused, None)
    }

    /// The questions become open decisions, and the task waits for them. The producer brings
    /// them to the director.
    async fn wait_for(&mut self, questions: &[String]) -> Result<bool> {
        let mut first = None;
        for question in questions {
            let (task, text) = (self.task, question.clone());
            let asked = self.blocking(move |project| {
                ask_question(project, task, &text).map_err(anyhow::Error::msg)
            });
            let decision = asked.await?;
            first.get_or_insert(decision);
            producer::hear(
                self.service,
                self.project,
                &format!(
                    "The worker on task {}, \"{}\", needs a decision from the director. It is \
                     decision {decision}, with no options yet:\n\n{question}\n\nGive it options \
                     with `propose_decision`, or ask the director in the chat.",
                    self.task, self.title
                ),
            );
        }
        self.working = false;
        self.recorder.record(Event::State {
            state: StateKind::Waiting,
            reason: None,
            decision: first,
        })?;
        Ok(false)
    }

    /// Once more, then the director sees the reason.
    fn try_again(&mut self, reason: &str, next: Next) -> Result<bool> {
        self.lost += 1;
        if self.lost >= TRIES {
            anyhow::bail!("{reason}");
        }
        self.set_working(Some(&format!("It tries again: {reason}")))?;
        self.past.next = next;
        Ok(true)
    }

    fn fail(&mut self, reason: String) -> Result<()> {
        if !self.begun {
            self.recorder.record(self.not_started(Role::Worker))?;
        }
        self.end(Outcome::Failed, Some(reason)).map(drop)
    }

    /// For the log of an agent that never started: the log must name the task.
    fn not_started(&self, role: Role) -> Event {
        let agent = self.service.agents.current();
        let (runtime, version) = agent.map(|agent| (agent.id, agent.version)).unzip();
        Event::RunStarted {
            task: Some(self.task),
            role,
            runtime: runtime.unwrap_or_default().to_owned(),
            runtime_version: version.flatten().unwrap_or_default(),
            model: String::new(),
            effort: None,
            session: None,
        }
    }

    /// The session of the worker, or of its reviewer for `Next::Review`. A reviewer begins with an
    /// empty session, and can write only to the build folder.
    fn spec(
        &mut self,
        snapshot: &ProjectSnapshot,
        next: &Next,
        temp: PathBuf,
        socket: &AgentSocket,
    ) -> Result<SessionSpec> {
        let agent = self.service.agents.current().context("no agent tool")?;
        if self.past.runtime != agent.id {
            // Only the tool that has the session can go on with it.
            self.past.session = None;
        }
        let project = self.project;
        let tools = self.service.toolchain.tools();
        let work = &project.work;
        std::fs::create_dir_all(&work.build)?;
        let (_, task) =
            find(&snapshot.tasks, |item| item.id == self.task).context("the task file is gone")?;

        let role = if *next == Next::Review {
            Role::Reviewer
        } else {
            Role::Worker
        };
        let mut writable = vec![
            work.build.clone(),
            temp.clone(),
            tools.cargo_home.join("registry"),
            tools.cargo_home.join("git"),
        ];
        if role == Role::Worker {
            writable.push(work.folder.clone());
            writable.extend(self.past.allowed.iter().map(|p| PathBuf::from(p.as_str())));
        }
        let mut denied = self.service.secret_paths.clone();
        denied.extend([".env", "game/.env"].map(|name| project.root.join(name)));
        let mut path = vec![tools.cargo_home.join("bin")];
        path.extend(std::env::split_paths(
            &std::env::var_os("PATH").unwrap_or_default(),
        ));
        let cache = temp.join("cache");
        let env: Vec<(String, OsString)> = [
            ("PATH", std::env::join_paths(path)?),
            ("RUSTUP_HOME", tools.rustup_home.into_os_string()),
            ("CARGO_HOME", tools.cargo_home.into_os_string()),
            ("CARGO_TARGET_DIR", work.build.clone().into_os_string()),
            ("CARGO_TERM_COLOR", "never".into()),
            // A game that the agent starts without cargo finds its files.
            ("BEVY_ASSET_ROOT", work.folder.join("game").into_os_string()),
            ("XDG_CACHE_HOME", cache.join("xdg").into_os_string()),
            ("npm_config_cache", cache.join("npm").into_os_string()),
            ("PIP_CACHE_DIR", cache.join("pip").into_os_string()),
        ]
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
        Ok(SessionSpec {
            runtime: agent.runtime,
            program: agent.program,
            role,
            task: Some(self.task),
            folder: work.folder.clone(),
            instructions: instructions(role, &project.root, task, snapshot),
            prompt: self.prompt(next, snapshot),
            model: None,
            effort: Some(agents::EFFORT.into()),
            resume: self.past.session.clone().filter(|_| role == Role::Worker),
            tools: Tools {
                program: producer::shim()?,
                socket: socket.name.to_string(),
                token: socket.token.clone(),
            },
            env,
            sandbox: SandboxSpec {
                writable,
                // The records too: only the service writes them.
                read_only: vec![
                    work.folder.join(".git"),
                    project.root.join(".git"),
                    project.root.join(".jamgoblin"),
                    project.root.join("jamgoblin.toml"),
                ],
                denied,
                marker: temp.join("run-marker"),
                allow_gpu: true,
                allow_network: true,
            },
            temp,
        })
    }

    fn prompt(&self, next: &Next, snapshot: &ProjectSnapshot) -> String {
        let said = match next {
            Next::Tell(text) => format!("{text}\n\nCall `close_task` when the task is done."),
            Next::Decided(id) => runs::decided(snapshot, *id),
            Next::Review => return "Review the task at the end of your instructions.".to_owned(),
            Next::Work | Next::Check => String::new(),
        };
        match (&self.past.session, self.begun) {
            (_, false) => "Do the task at the end of your instructions.".to_owned(),
            (Some(_), true) if said.is_empty() => {
                "Your session was cut off. Look at what is there, and go on with the task."
                    .to_owned()
            }
            (Some(_), true) => said,
            // The work is there, but the agent does not remember it.
            (None, true) => format!(
                "An earlier session began the task at the end of your instructions, and its work \
                 is in the folder. Read the work log of the task and `git diff main`, and go on.\n\
                 \n{said}"
            ),
        }
    }
}

fn open(project: &LoadedProject) -> Result<(Repo, Git)> {
    let repo = Repo::open(&project.root)?;
    let work = repo.work_folder(&project.work.folder)?;
    Ok((repo, work))
}

/// The role, the rules, what the director decided, and the task.
pub fn instructions(role: Role, root: &Path, task: &Task, snapshot: &ProjectSnapshot) -> String {
    let pack: toml::Table = PACK.parse().unwrap_or_default();
    let makes = pack["departments"][task.department.as_str()].as_str();
    let (rules, department, your) = if role == Role::Reviewer {
        (REVIEWER, String::new(), "The")
    } else {
        let (name, makes) = (department(task.department), makes.unwrap_or_default());
        let department = format!("# Your department\n\n{name}: {makes}\n\n");
        (INSTRUCTIONS, department, "Your")
    };
    let decided: String = snapshot
        .decisions
        .iter()
        .filter_map(Entry::ok)
        .filter_map(|decision| {
            let choice = decision.choice.as_ref()?;
            let chosen = decision.options.iter().find(|o| o.label == *choice);
            let about = chosen.map_or("", |option| option.description.as_str());
            Some(format!("- {}: {choice}. {about}\n", decision.title))
        })
        .collect();
    let card = snapshot.card.as_ref().and_then(Entry::ok);
    let places = producer::places(snapshot);
    let game = card.map_or(String::new(), |card| {
        format!("# The game\n\n{}\n", write_card(card))
    });
    let note = task.note.as_ref();
    let note = note.and_then(|id| notes::find(root, snapshot, id));
    let note = note.map_or(String::new(), |(text, note)| {
        format!(
            "# The director's note\n\n{text}\n\nThe director points at {}. Read the picture that \
             they saw: `{}`.\n\n",
            notes::about(&note),
            root.join(picture_path(&note.id).as_str()).display()
        )
    });
    format!(
        "{}\n{game}{places}{department}# What the director decided\n\n{decided}\n{note}# {your} task\n\n{}",
        rules.join("\n"),
        write_task(task)
    )
}

/// Commits the tasks and decisions on `main`, and the run logs on their branch. A problem here
/// loses nothing: the files stay, and the next time saves them.
pub async fn save_records(project: &Arc<LoadedProject>, message: &'static str) {
    // During a merge the commit waits: the merge makes one itself.
    let main = project.work.main.try_lock();
    let commit = main.is_ok();
    let saved = Arc::clone(project);
    let result = tokio::task::spawn_blocking(move || -> Result<()> {
        // A folder with no git of its own is a demo or a copy.
        if !saved.root.join(".git").exists() {
            return Ok(());
        }
        let repo = Repo::open(&saved.root)?;
        let _head = saved.work.head();
        if commit {
            repo.commit_records(message)?;
        }
        repo.save_runs("Save the run logs").map(drop)
    })
    .await;
    drop(main);
    if !matches!(result, Ok(Ok(()))) {
        tracing::warn!(
            project = project.id.as_str(),
            ?result,
            "cannot save the records"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_instructions_end_with_the_task() {
        let home = tempfile::tempdir().unwrap();
        let root = crate::new_game::tests::moss_knight(home.path());
        let mut snapshot = jg_store::load_project(&root).unwrap();
        if let Ok(decision) = &mut snapshot.decisions[0].parsed {
            decision.choice = Some("Make this game".into());
            decision.options = vec![jg_domain::decision::DecisionOption {
                label: "Make this game".into(),
                description: "A knight of moss.".into(),
                choice: None,
            }];
        }
        let today = OffsetDateTime::now_utc().date();
        let task = Task {
            id: TaskId(3),
            title: "The core loop".into(),
            status: TaskStatus::Active,
            department: Department::Code,
            milestone: "First playable".into(),
            depends_on: Vec::new(),
            reviews: Vec::new(),
            thing: None,
            note: None,
            created: today,
            updated: today,
            body: "Jump on moss.\n".into(),
        };
        let text = instructions(Role::Reviewer, &root, &task, &snapshot);
        assert!(text.starts_with("# You are a reviewer"));
        assert!(!text.contains("# Your department"));
        assert!(text.contains("\n# The task\n") && text.ends_with("Jump on moss.\n"));
        let text = instructions(Role::Worker, &root, &task, &snapshot);
        assert!(text.starts_with("# You are a worker"));
        assert!(text.contains("\nCode: Writes the game in Rust"), "{text}");
        assert!(text.contains(": Make this game. A knight of moss.\n"));
        assert!(text.contains("The director chose: web. The game is upright"));
        assert!(text.ends_with("Jump on moss.\n"));
        let pack: toml::Table = PACK.parse().unwrap();
        for department in ["producer", "art", "audio", "story", "code", "qa"] {
            assert!(pack["departments"][department].is_str());
        }
        assert_eq!(super::department(Department::Qa), "Qa");
    }
}
