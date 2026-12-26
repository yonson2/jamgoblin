//! The producer chat. The director's message goes into the chat log at once. Then the producer gets
//! one turn: a new session that reads a brief of the game and answers. It changes the plan only
//! through the `jg` tools.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use anyhow::{Context as _, Result};
use jg_domain::card::{CardLine, GAME_CARD, write_card};
use jg_domain::common::{DecisionId, Entry, ItemRef, RelPath};
use jg_domain::decision::{DecisionStatus, write_decision};
use jg_domain::event::{Event, Outcome, Role, StateKind};
use jg_domain::note::{Note, picture_path};
use jg_domain::project::{Shape, Target, write_project_config};
use jg_domain::review::Weight;
use jg_domain::snapshot::{LogRef, ProjectSnapshot, RunState};
use jg_drivers::{Session, SessionSpec, Tools};
use jg_protocol::{NewNote, PushEvent, ReplyBody, ReplyResult};
use jg_sandbox::SandboxSpec;
use time::OffsetDateTime;
use tokio::sync::mpsc;

use crate::agent_socket::AgentSocket;
use crate::projects::{LoadedProject, rejected};
use crate::recorder::Recorder;
use crate::tools::{Run, find};
use crate::{Service, agents, awake, notes, runs, scheduler, versions, worker};

/// The role and its rules, in the order of `pack.toml`.
const INSTRUCTIONS: &[&str] = &[
    include_str!("../../../templates/process/roles/producer.md"),
    include_str!("../../../templates/process/rules/work.md"),
    include_str!("../../../templates/process/rules/director.md"),
    include_str!("../../../templates/process/starter/first-tasks.md"),
];
/// The same, while the game is only an idea.
const IDEA: &str = include_str!("../../../templates/process/roles/idea.md");
/// Why the card cannot change now.
const WORKS: &str = "Pec still works on the card";
const NO_PLACE: &str = "choose where people play the game";
/// What the director says with the button.
const MAKE_IT: &str = "Make it";
/// The role of the director's messages in a chat log.
const DIRECTOR: &str = "director";
const NO_AGENT: &str = "Jam Goblin needs an agent tool first, in Settings";
const BRIEF_MESSAGES: usize = 20;
const BRIEF_RUNS: usize = 10;
const BRIEF_REVIEWS: usize = 5;

/// The producer of one open project. One turn runs at a time.
#[derive(Default)]
pub struct Producer {
    running: bool,
    /// What was said since the running turn began. It goes into the next turn.
    next: Option<Turn>,
}

struct Turn {
    /// The end of the prompt, for example "# The director says".
    said: Vec<String>,
    recorder: Recorder,
}

fn director_says(text: &str, note: Option<&Note>) -> String {
    let mut said = format!("# The director says\n\n{text}\n");
    if let Some(note) = note {
        let _ = write!(
            said,
            "\nThis is a note. The director stopped the game and points at {}. Read the picture \
             that they saw: `{}`. A task for it has `note` = \"{}\".\n",
            notes::about(note),
            picture_path(&note.id).as_str(),
            note.id
        );
    }
    said
}

pub fn is_working(project: &LoadedProject) -> bool {
    lock(project).running
}

/// Makes a draft of the idea, and gives it to the producer.
pub async fn start_idea(service: &Arc<Service>, idea: &str, targets: Vec<Target>) -> ReplyResult {
    if idea.trim().is_empty() {
        return rejected("the idea is empty");
    }
    if targets.is_empty() {
        return rejected(NO_PLACE);
    }
    if !has_agent(service) {
        return rejected(NO_AGENT);
    }
    let made = service.projects.draft(targets).await;
    let project = match &made {
        ReplyResult::Ok(ReplyBody::Created { project, .. }) => service.projects.get(project),
        _ => None,
    };
    match project.map(|project| send_chat(service, &project, idea, None)) {
        None | Some(ReplyResult::Ok(_)) => made,
        Some(refused) => refused,
    }
}

/// The director writes one line of the card.
pub async fn change_card(
    project: &Arc<LoadedProject>,
    line: CardLine,
    text: String,
) -> ReplyResult {
    if !project.draft {
        return rejected("this game is made already");
    }
    if is_working(project) {
        return rejected(WORKS);
    }
    write_draft(project, move |snapshot| {
        let card = snapshot.card.as_ref().and_then(Entry::ok);
        let mut card = card.ok_or("there is no card yet")?.clone();
        *card.line_mut(line) = text;
        let card = card.tidy()?;
        Ok((RelPath::new(GAME_CARD), write_card(&card)))
    })
    .await
}

/// The director changes where people play the game.
pub async fn change_targets(project: &Arc<LoadedProject>, targets: Vec<Target>) -> ReplyResult {
    if !project.draft {
        return rejected("this game is made already");
    }
    if targets.is_empty() {
        return rejected(NO_PLACE);
    }
    if is_working(project) {
        return rejected(WORKS);
    }
    write_draft(project, move |snapshot| {
        let config = snapshot.config.ok().ok_or("the idea does not open")?;
        let mut config = config.clone();
        config.shape = Shape::of(&targets);
        config.targets = targets;
        let path = RelPath::new("jamgoblin.toml");
        Ok((path, write_project_config(&config)))
    })
    .await
}

async fn write_draft(
    project: &Arc<LoadedProject>,
    change: impl FnOnce(&ProjectSnapshot) -> Result<(RelPath, String), String> + Send + 'static,
) -> ReplyResult {
    let project = Arc::clone(project);
    let written = tokio::task::spawn_blocking(move || {
        project
            .write_item(|snapshot| change(snapshot).map(|(path, text)| (path, text, String::new())))
    });
    match written.await {
        Ok(Ok(_)) => ReplyResult::Ok(ReplyBody::Done),
        Ok(Err(reason)) => rejected(reason),
        Err(error) => ReplyResult::Error {
            message: error.to_string(),
        },
    }
}

/// The director agrees to the card. The producer then plans the first version.
pub async fn make_game(
    service: &Arc<Service>,
    draft: &Arc<LoadedProject>,
    parent: PathBuf,
) -> ReplyResult {
    if !draft.draft {
        return rejected("this game is made already");
    }
    if is_working(draft) {
        return rejected(WORKS);
    }
    let made = service.projects.create(draft, parent).await;
    if let ReplyResult::Ok(ReplyBody::Created { project, .. }) = &made
        && let Some(project) = service.projects.get(project)
    {
        project.work.allow();
        scheduler::start(service, &project);
        tell(service, &project, MAKE_IT);
    }
    made
}

/// Records what the director says, and starts the producer's turn.
pub fn send_chat(
    service: &Arc<Service>,
    project: &Arc<LoadedProject>,
    text: &str,
    note: Option<NewNote>,
) -> ReplyResult {
    let text = text.trim();
    if project.is_replayed() {
        return rejected("a replayed project is read-only");
    }
    if text.is_empty() {
        return rejected("the message is empty");
    }
    if let Some(refused) = note.as_ref().and_then(notes::refuse) {
        return rejected(refused);
    }
    if !has_agent(service) {
        return rejected(NO_AGENT);
    }
    let note = note
        .map(|note| notes::save(&project.root, note))
        .transpose();
    match note.and_then(|note| say(service, project, text, note.as_ref())) {
        Ok(()) => ReplyResult::Ok(ReplyBody::Done),
        Err(error) => ReplyResult::Error {
            message: format!("{error:#}"),
        },
    }
}

/// Writes the director's choice. Then the producer goes on with it.
pub async fn decide(
    service: &Arc<Service>,
    project: &Arc<LoadedProject>,
    id: DecisionId,
    choice: String,
) -> ReplyResult {
    if project.is_replayed() {
        return rejected("a replayed project is read-only");
    }
    let written = Arc::clone(project);
    let written = tokio::task::spawn_blocking(move || {
        written.work.allow();
        written.write_item(|snapshot| {
            let (path, decision) = find(&snapshot.decisions, |decision| decision.id == id)
                .ok_or_else(|| format!("there is no decision {id}"))?;
            if decision.status() == DecisionStatus::Decided {
                return Err("this is already decided".to_owned());
            }
            if !decision.options.iter().any(|o| o.label == choice) {
                return Err(format!("\"{choice}\" is not an option"));
            }
            let mut decision = decision.clone();
            let said = format!("{}: {choice}", decision.title);
            decision.choice = Some(choice);
            decision.decided_at = Some(runs::now());
            Ok((path.clone(), write_decision(&decision), said))
        })
    });
    let said = match written.await {
        Ok(Ok(said)) => said,
        Ok(Err(reason)) => return rejected(reason),
        Err(error) => {
            return ReplyResult::Error {
                message: error.to_string(),
            };
        }
    };
    tell(service, project, &said);
    ReplyResult::Ok(ReplyBody::Done)
}

/// What the director did, in the chat. It is done, also when the producer cannot answer now.
pub fn tell(service: &Arc<Service>, project: &Arc<LoadedProject>, text: &str) {
    if has_agent(service)
        && let Err(error) = say(service, project, text, None)
    {
        tracing::warn!(?error, "the producer did not hear the director");
    }
}

fn has_agent(service: &Service) -> bool {
    service.agents.current().is_some()
}

fn say(
    service: &Arc<Service>,
    project: &Arc<LoadedProject>,
    text: &str,
    note: Option<&Note>,
) -> Result<()> {
    project.work.allow();
    turn(service, project, |turn| {
        turn.recorder.record(Event::Message {
            role: DIRECTOR.to_owned(),
            text: text.to_owned(),
            note: note.cloned(),
        })?;
        turn.said.push(director_says(text, note));
        Ok(())
    })
}

/// The studio tells the producer something, for example that a worker has a question.
pub fn hear(service: &Arc<Service>, project: &Arc<LoadedProject>, text: &str) {
    let heard = turn(service, project, |turn| {
        turn.said.push(format!("# The studio says\n\n{text}\n"));
        Ok(())
    });
    if let Err(error) = heard {
        tracing::warn!(?error, "the producer did not hear the studio");
    }
}

/// Adds to the next turn, and starts it when no turn runs.
fn turn(
    service: &Arc<Service>,
    project: &Arc<LoadedProject>,
    add: impl FnOnce(&mut Turn) -> Result<()>,
) -> Result<()> {
    let mut producer = lock(project);
    let turn = match &mut producer.next {
        Some(turn) => turn,
        next => next.insert(Turn {
            said: Vec::new(),
            recorder: runs::record(service, project, runs::new_id("c")?, true)?,
        }),
    };
    add(turn)?;
    start(service, project, &mut producer);
    Ok(())
}

fn start(service: &Arc<Service>, project: &Arc<LoadedProject>, producer: &mut Producer) {
    if !producer.running {
        producer.running = true;
        tokio::spawn(work(Arc::clone(service), Arc::clone(project)));
    }
}

/// Answers what the director said before the app quit or the service crashed.
pub fn go_on(service: &Arc<Service>, project: &Arc<LoadedProject>) {
    if project.is_replayed() || !project.work.is_allowed() || !has_agent(service) {
        return;
    }
    let (service, project) = (Arc::clone(service), Arc::clone(project));
    tokio::task::spawn_blocking(move || {
        let mut producer = lock(&project);
        if producer.running || producer.next.is_some() {
            return;
        }
        match left_over(&service, &project) {
            Ok(Some(turn)) => {
                producer.next = Some(turn);
                start(&service, &project, &mut producer);
            }
            Ok(None) => {}
            Err(error) => tracing::warn!(?error, "cannot go on with the chat"),
        }
    });
}

/// The turns that did not end, as one turn (blocking).
fn left_over(service: &Service, project: &LoadedProject) -> Result<Option<Turn>> {
    let snapshot = jg_store::load_project(&project.root)?;
    let mut cut: Vec<_> = snapshot
        .runs
        .iter()
        .filter(|run| run.role == Role::Producer)
        .filter(|run| matches!(run.state, RunState::Working | RunState::Paused))
        .collect();
    cut.sort_by_key(|run| run.started);
    let mut said = Vec::new();
    let mut turn: Option<Turn> = None;
    for run in cut {
        let (recorder, lines) = runs::reopen(service, project, run)?;
        said.extend(lines.iter().filter_map(|line| match &line.event {
            Event::Message { role, text, note } if role == DIRECTOR => {
                Some(director_says(text, note.as_ref()))
            }
            _ => None,
        }));
        let next = Turn {
            said: Vec::new(),
            recorder,
        };
        if let Some(mut before) = turn.replace(next) {
            before.recorder.record(cancelled())?;
        }
    }
    if let Some(turn) = &mut turn {
        if said.is_empty() {
            // The director did not wait for this one.
            turn.recorder.record(cancelled())?;
            return Ok(None);
        }
        turn.said = said;
        turn.recorder.record(working())?;
    }
    Ok(turn)
}

fn cancelled() -> Event {
    Event::RunEnded {
        outcome: Outcome::Cancelled,
        reason: None,
    }
}

fn working() -> Event {
    Event::State {
        state: StateKind::Working,
        reason: None,
        decision: None,
    }
}

fn lock(project: &LoadedProject) -> std::sync::MutexGuard<'_, Producer> {
    project
        .producer
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Runs turns until the director has said nothing new.
async fn work(service: Arc<Service>, project: Arc<LoadedProject>) {
    let _guard = service.work();
    let mut quits = false;
    loop {
        let next = {
            let mut producer = lock(&project);
            let next = producer.next.take();
            producer.running = next.is_some();
            next
        };
        let Some(mut turn) = next else {
            // A quit can stop a turn after the next app has opened the game.
            if quits && service.takes_work() {
                go_on(&service, &project);
            }
            return;
        };
        let answered = answer(&service, &project, &mut turn).await;
        quits = matches!(answered, Ok(End::Quit));
        if let Err(error) = answered {
            tracing::warn!(project = project.id.as_str(), ?error, "the producer failed");
            let reason = format!("{error:#}");
            let ended = turn.recorder.record(Event::RunEnded {
                outcome: Outcome::Failed,
                reason: Some(reason.clone()),
            });
            if let Err(error) = ended {
                tracing::warn!(%error, "cannot write the chat log");
            }
            let _ = project.events.send(PushEvent::ServiceNotice {
                text: reason.clone(),
            });
        }
        worker::save_records(&project, "Update the plan").await;
    }
}

/// One turn. When the subscription is at its limit, it waits and asks again. When the director
/// quits the app, the turn stops, and the next start of the app answers.
async fn answer(service: &Service, project: &Arc<LoadedProject>, turn: &mut Turn) -> Result<End> {
    loop {
        let mut pushes = service.pushes.subscribe();
        if let Some(until) = service.limited_until() {
            turn.recorder.record(Event::RateLimited {
                until: Some(until),
                source: "The subscription".to_owned(),
            })?;
            turn.recorder.record(Event::State {
                state: StateKind::Paused,
                reason: Some(worker::LIMIT_REASON.to_owned()),
                decision: None,
            })?;
            let wait = Duration::try_from(until - OffsetDateTime::now_utc()).unwrap_or_default();
            tokio::select! {
                () = tokio::time::sleep(wait) => {}
                // Another tool has no limit.
                () = agents::until_changed(&mut pushes) => {}
                () = service.quit() => return quit(turn),
            }
            turn.recorder.record(working())?;
        }
        match session(service, project, turn).await? {
            End::Done => return Ok(End::Done),
            End::Limit => {}
            End::Quit => return quit(turn),
        }
    }
}

fn quit(turn: &mut Turn) -> Result<End> {
    turn.recorder.record(Event::RunEnded {
        outcome: Outcome::Paused,
        reason: Some(worker::QUIT_REASON.to_owned()),
    })?;
    Ok(End::Quit)
}

enum End {
    Done,
    Limit,
    Quit,
}

/// Runs one session and records it.
async fn session(service: &Service, project: &Arc<LoadedProject>, turn: &mut Turn) -> Result<End> {
    let agent = service.agents.current().context("no agent tool")?;
    let temp = tempfile::Builder::new().prefix("jg-").tempdir()?;
    let folder = temp.path().canonicalize()?;
    // The producer asks for nothing: it talks to the director.
    let (requests, _) = mpsc::unbounded_channel();
    let socket = AgentSocket::open(
        &folder.join("s"),
        Run {
            project: Arc::clone(project),
            role: Role::Producer,
            task: None,
            work_folder: None,
            secrets: Arc::clone(&service.secrets),
            requests,
        },
    )?;
    let from = Arc::clone(project);
    let brief = tokio::task::spawn_blocking(move || brief(&from.root, from.draft)).await??;
    let mut denied = service.secret_paths.clone();
    denied.extend([".env", "game/.env"].map(|name| project.root.join(name)));
    let spec = SessionSpec {
        runtime: agent.runtime,
        program: agent.program,
        role: Role::Producer,
        task: None,
        folder: project.root.clone(),
        instructions: if project.draft {
            IDEA.to_owned()
        } else {
            INSTRUCTIONS.join("\n")
        },
        prompt: format!("{brief}\n{}", turn.said.join("\n")),
        model: None,
        effort: Some(agents::EFFORT.into()),
        resume: None,
        tools: Tools {
            program: shim()?,
            socket: socket.name.to_string(),
            token: socket.token.clone(),
        },
        env: Vec::new(),
        sandbox: SandboxSpec {
            writable: vec![folder.clone()],
            read_only: Vec::new(),
            denied,
            marker: folder.join("run-marker"),
            allow_gpu: false,
            allow_network: true,
        },
        temp: folder,
    };
    let _awake = awake::hold();
    let mut session = Session::start(&spec)?;
    let recorded = record(service, &mut session, &mut turn.recorder).await;
    session.end().await;
    recorded
}

async fn record(service: &Service, session: &mut Session, recorder: &mut Recorder) -> Result<End> {
    let mut quits = false;
    loop {
        let event = tokio::select! {
            event = session.next() => event,
            () = service.quit(), if !quits => {
                quits = true;
                session.stop(Outcome::Paused);
                continue;
            }
        };
        match event {
            None => return Ok(End::Done),
            Some(Event::RateLimited { until, .. }) => {
                let until = until.unwrap_or_else(|| OffsetDateTime::now_utc() + worker::LIMIT_WAIT);
                service.set_limit(Some(until));
            }
            // The turn goes on later, so the run has not ended.
            Some(Event::RunEnded {
                outcome: Outcome::Paused,
                ..
            }) => {
                recorder.end_turn()?;
                return Ok(if quits { End::Quit } else { End::Limit });
            }
            Some(Event::RunEnded {
                outcome: Outcome::Failed,
                reason,
            }) => anyhow::bail!(reason.unwrap_or_default()),
            Some(event) => recorder.record(event)?,
        }
    }
}

/// `jamgoblin-mcp` is beside the service.
pub fn shim() -> Result<PathBuf> {
    let name = format!("jamgoblin-mcp{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::current_exe()?.with_file_name(name);
    if !path.is_file() {
        tracing::warn!(path = %path.display(), "the agent gets no jg tools: the shim is missing");
    }
    Ok(path)
}

/// What the producer must know before it answers (blocking).
fn brief(root: &Path, draft: bool) -> Result<String> {
    let snapshot = jg_store::load_project(root)?;
    let mut text = String::from("# The brief\n\n");
    text.push_str(&places(&snapshot));
    text.push_str("## The card\n\n");
    match snapshot.card.as_ref().and_then(Entry::ok) {
        Some(card) => text.push_str(&write_card(card)),
        None => text.push_str("None yet.\n"),
    }
    if !draft {
        if let Some(config) = snapshot.config.ok() {
            let _ = writeln!(text, "\nThe game is \"{}\".\n", config.title);
        }
        write_decisions(&mut text, &snapshot);
        write_tasks(&mut text, &snapshot);
        write_versions(&mut text, &snapshot);
        write_findings(&mut text, &snapshot);
        write_runs(&mut text, &snapshot);
    }
    write_chat(&mut text, root, &snapshot)?;
    Ok(text)
}

/// Where people play the game, as the director chose it, and its shape.
pub fn places(snapshot: &ProjectSnapshot) -> String {
    let config = snapshot.config.ok();
    let Some(config) = config.filter(|config| !config.targets.is_empty()) else {
        return String::new();
    };
    let names: Vec<_> = config.targets.iter().map(|t| t.as_str()).collect();
    let shape = match config.shape {
        Shape::Upright => "upright, for one finger or the mouse",
        Shape::Wide => "wide, for keys and the mouse",
    };
    format!(
        "## Where people play it\n\nThe director chose: {}. The game is {shape}.\n\n",
        names.join(", ")
    )
}

fn write_decisions(text: &mut String, snapshot: &ProjectSnapshot) {
    text.push_str("## Decisions\n\n");
    for decision in snapshot.decisions.iter().filter_map(Entry::ok) {
        let state = match &decision.choice {
            Some(choice) => format!("decided: {choice}"),
            None if decision.options.is_empty() => "open, with no options yet".to_owned(),
            None => {
                let labels: Vec<_> = decision.options.iter().map(|o| o.label.as_str()).collect();
                let after = decision
                    .after
                    .map_or(String::new(), |task| format!(", after {task}"));
                format!("waits for the director{after}: {}", labels.join(" / "))
            }
        };
        let _ = writeln!(text, "- {} {}: {state}", decision.id, decision.title);
    }
}

fn write_tasks(text: &mut String, snapshot: &ProjectSnapshot) {
    text.push_str("\n## Tasks\n\n");
    if snapshot.tasks.is_empty() {
        text.push_str("None yet.\n");
    }
    for task in snapshot.tasks.iter().filter_map(Entry::ok) {
        let _ = write!(
            text,
            "- {} {}: {}, {}, {}",
            task.id,
            task.title,
            task.status.as_str(),
            task.department.as_str(),
            task.milestone
        );
        if !task.depends_on.is_empty() {
            let items: Vec<_> = task.depends_on.iter().map(ItemRef::to_string).collect();
            let _ = write!(text, ", after {}", items.join(" and "));
        }
        text.push('\n');
    }
}

fn write_versions(text: &mut String, snapshot: &ProjectSnapshot) {
    text.push_str("\n## The versions of the game, oldest first\n\n");
    let versions = versions::brief(snapshot);
    if versions.is_empty() {
        text.push_str("None yet.\n");
    }
    for version in versions {
        let _ = writeln!(text, "- {version}");
    }
}

/// What the last reviewers saw and nobody repaired.
fn write_findings(text: &mut String, snapshot: &ProjectSnapshot) {
    let reviews: Vec<_> = snapshot.reviews.iter().filter_map(Entry::ok).collect();
    let last = reviews.len().saturating_sub(BRIEF_REVIEWS);
    let mut lines = String::new();
    for review in &reviews[last..] {
        let could = review.findings.iter().filter(|f| f.weight == Weight::Could);
        for finding in could {
            let _ = writeln!(lines, "- after task {}: {}", review.task, finding.text);
        }
    }
    if !lines.is_empty() {
        let _ = write!(
            text,
            "\n## Small things that the second goblin saw\n\n{lines}"
        );
    }
}

fn write_runs(text: &mut String, snapshot: &ProjectSnapshot) {
    let mut runs: Vec<_> = snapshot
        .runs
        .iter()
        .filter(|run| run.role == Role::Worker)
        .collect();
    runs.sort_by_key(|run| std::cmp::Reverse(run.started));
    text.push_str("\n## The last runs, newest first\n\n");
    if runs.is_empty() {
        text.push_str("None yet.\n");
    }
    for run in runs.into_iter().take(BRIEF_RUNS) {
        let task = run
            .task
            .map_or("no task".to_owned(), |id| format!("task {id}"));
        let state = format!("{:?}", run.state).to_lowercase();
        let _ = write!(text, "- {task}: {state}");
        if let Some(reason) = &run.reason {
            let _ = write!(text, " ({reason})");
        }
        text.push('\n');
    }
}

/// The last messages, from the newest chat logs. The newest message is also the prompt.
fn write_chat(text: &mut String, root: &Path, snapshot: &ProjectSnapshot) -> Result<()> {
    let mut days: Vec<_> = snapshot.chat.iter().map(|cursor| &cursor.log).collect();
    days.sort_by_key(|log| match log {
        LogRef::Chat(day) => Some(std::cmp::Reverse(*day)),
        LogRef::Run(_) => None,
    });
    let mut messages: Vec<String> = Vec::new();
    for log in days {
        if messages.len() >= BRIEF_MESSAGES {
            break;
        }
        let Some(path) = jg_store::log_path(root, log) else {
            continue;
        };
        let lines = jg_store::read_lines(&path, 0, u32::MAX)?;
        messages.extend(lines.into_iter().rev().filter_map(|line| match line.event {
            Event::Message { role, text, note } if role == DIRECTOR => Some(match note {
                Some(note) => {
                    let about = notes::about(&note);
                    format!("Director, note \"{}\", about {about}: {text}", note.id)
                }
                None => format!("Director: {text}"),
            }),
            Event::Message { text, .. } => Some(format!("You: {text}")),
            _ => None,
        }));
    }
    messages.truncate(BRIEF_MESSAGES);
    messages.reverse();
    text.push_str("\n## The chat so far\n\n");
    for message in messages {
        let _ = writeln!(text, "{message}\n");
    }
    Ok(())
}
