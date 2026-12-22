//! The producer chat. The director's message goes into the chat log at once. Then the producer gets
//! one turn: a new session that reads a brief of the game and answers. It changes the plan only
//! through the `jg` tools.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError};
use std::time::Duration;

use anyhow::{Context as _, Result};
use jg_domain::common::{DateTime, DecisionId, Entry, ItemRef, RunId};
use jg_domain::decision::{DecisionStatus, write_decision};
use jg_domain::event::{Event, Outcome, Role, StateKind};
use jg_domain::snapshot::{LogRef, ProjectSnapshot};
use jg_drivers::{CLAUDE_CODE, Session, SessionSpec, Tools};
use jg_protocol::{PushEvent, ReplyBody, ReplyResult};
use jg_sandbox::SandboxSpec;
use time::OffsetDateTime;
use tokio::sync::mpsc;

use crate::agent_socket::AgentSocket;
use crate::projects::{LoadedProject, rejected};
use crate::recorder::{Recorder, Sinks};
use crate::tools::{Run, find};
use crate::{Service, tokens};

/// The role and its rules, in the order of `pack.toml`.
const INSTRUCTIONS: &[&str] = &[
    include_str!("../../../templates/process/roles/producer.md"),
    include_str!("../../../templates/process/rules/work.md"),
    include_str!("../../../templates/process/rules/director.md"),
    include_str!("../../../templates/process/starter/first-tasks.md"),
];
const BRIEF_MESSAGES: usize = 20;
const BRIEF_RUNS: usize = 10;
/// When the vendor does not say when a limit ends.
const LIMIT_WAIT: Duration = Duration::from_mins(15);

/// The producer of one open project. One turn runs at a time.
#[derive(Default)]
pub struct Producer {
    running: bool,
    /// What the director said since the running turn began. It goes into the next turn.
    next: Option<Turn>,
}

struct Turn {
    said: Vec<String>,
    recorder: Recorder,
}

/// Records what the director says, and starts the producer's turn.
pub fn send_chat(service: &Arc<Service>, project: &Arc<LoadedProject>, text: &str) -> ReplyResult {
    let text = text.trim();
    if project.is_replayed() {
        return rejected("a replayed project is read-only");
    }
    if text.is_empty() {
        return rejected("the message is empty");
    }
    if !has_agent(service) {
        return rejected("Jam Goblin needs an agent tool first, in Settings");
    }
    match say(service, project, text) {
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
            decision.decided_at = Some(now());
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
    // The choice is made, also when the producer cannot answer now.
    if has_agent(service)
        && let Err(error) = say(service, project, &said)
    {
        tracing::warn!(?error, "the producer did not hear a decision");
    }
    ReplyResult::Ok(ReplyBody::Done)
}

fn has_agent(service: &Service) -> bool {
    service.program(CLAUDE_CODE).is_some()
}

fn say(service: &Arc<Service>, project: &Arc<LoadedProject>, text: &str) -> Result<()> {
    let mut producer = lock(project);
    let turn = match &mut producer.next {
        Some(turn) => turn,
        next => next.insert(Turn {
            said: Vec::new(),
            recorder: recorder(service, project)?,
        }),
    };
    turn.recorder.record(Event::Message {
        role: "director".to_owned(),
        text: text.to_owned(),
    })?;
    turn.said.push(text.to_owned());
    if !producer.running {
        producer.running = true;
        tokio::spawn(work(Arc::clone(service), Arc::clone(project)));
    }
    Ok(())
}

fn lock(project: &LoadedProject) -> std::sync::MutexGuard<'_, Producer> {
    project
        .producer
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

fn recorder(service: &Service, project: &LoadedProject) -> Result<Recorder> {
    let run: RunId = format!("c-{}", &tokens::random()?[..12])
        .parse()
        .map_err(anyhow::Error::msg)?;
    let sinks = Sinks {
        project: project.id.clone(),
        secrets: Arc::clone(&service.secrets),
        events: project.events.clone(),
        own_writes: project.own_writes.clone(),
    };
    Ok(Recorder::new(&project.root, run, true, now(), sinks)?)
}

fn now() -> DateTime {
    OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

/// Runs turns until the director has said nothing new.
async fn work(service: Arc<Service>, project: Arc<LoadedProject>) {
    // A turn keeps the service open, as a client does.
    let _guard = service.client();
    loop {
        let next = {
            let mut producer = lock(&project);
            let next = producer.next.take();
            producer.running = next.is_some();
            next
        };
        let Some(mut turn) = next else {
            return;
        };
        if let Err(error) = answer(&service, &project, &mut turn).await {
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
    }
}

/// One turn. When the subscription is at its limit, it waits and asks again.
async fn answer(service: &Service, project: &Arc<LoadedProject>, turn: &mut Turn) -> Result<()> {
    loop {
        let Some(until) = session(service, project, turn).await? else {
            return Ok(());
        };
        turn.recorder.record(Event::State {
            state: StateKind::Paused,
            reason: Some("The subscription limit was reached".to_owned()),
            decision: None,
        })?;
        let wait = until
            .and_then(|until| Duration::try_from(until - OffsetDateTime::now_utc()).ok())
            .unwrap_or(LIMIT_WAIT);
        tokio::time::sleep(wait).await;
        turn.recorder.record(Event::State {
            state: StateKind::Working,
            reason: None,
            decision: None,
        })?;
    }
}

/// Runs one session and records it. `Some` when it stopped at a limit, with the limit's end.
async fn session(
    service: &Service,
    project: &Arc<LoadedProject>,
    turn: &mut Turn,
) -> Result<Option<Option<DateTime>>> {
    let program = service.program(CLAUDE_CODE).context("no agent tool")?;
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
    let brief = tokio::task::spawn_blocking(move || brief(&from.root)).await??;
    let mut denied = service.secret_paths.clone();
    denied.extend([".env", "game/.env"].map(|name| project.root.join(name)));
    let spec = SessionSpec {
        program: program.to_path_buf(),
        role: Role::Producer,
        task: None,
        folder: project.root.clone(),
        instructions: INSTRUCTIONS.join("\n"),
        prompt: format!(
            "{brief}\n# The director says\n\n{}\n",
            turn.said.join("\n\n")
        ),
        model: None,
        effort: None,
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
        },
        temp: folder,
    };
    let mut session = Session::start(&spec).await?;
    let recorded = record(&mut session, &mut turn.recorder).await;
    session.end().await;
    recorded
}

async fn record(
    session: &mut Session,
    recorder: &mut Recorder,
) -> Result<Option<Option<DateTime>>> {
    let mut limit = None;
    while let Some(event) = session.next().await {
        match &event {
            Event::RateLimited { until, .. } => limit = Some(*until),
            // The turn goes on after the limit, so the run has not ended.
            Event::RunEnded {
                outcome: Outcome::Paused,
                ..
            } => {
                recorder.end_turn()?;
                return Ok(Some(limit.flatten()));
            }
            Event::RunEnded {
                outcome: Outcome::Failed,
                reason,
            } => anyhow::bail!(reason.clone().unwrap_or_default()),
            _ => {}
        }
        recorder.record(event)?;
    }
    Ok(None)
}

/// `jamgoblin-mcp` is beside the service.
fn shim() -> Result<PathBuf> {
    let name = format!("jamgoblin-mcp{}", std::env::consts::EXE_SUFFIX);
    let path = std::env::current_exe()?.with_file_name(name);
    if !path.is_file() {
        tracing::warn!(path = %path.display(), "the agent gets no jg tools: the shim is missing");
    }
    Ok(path)
}

/// What the producer must know before it answers (blocking).
fn brief(root: &Path) -> Result<String> {
    let snapshot = jg_store::load_project(root)?;
    let mut text = String::from("# The brief\n\n");
    if let Some(config) = snapshot.config.ok() {
        let _ = writeln!(text, "The game is \"{}\".\n", config.title);
    }
    write_decisions(&mut text, &snapshot);
    write_tasks(&mut text, &snapshot);
    write_runs(&mut text, &snapshot);
    write_chat(&mut text, root, &snapshot)?;
    Ok(text)
}

fn write_decisions(text: &mut String, snapshot: &ProjectSnapshot) {
    text.push_str("## Decisions\n\n");
    for decision in snapshot.decisions.iter().filter_map(Entry::ok) {
        let state = match &decision.choice {
            Some(choice) => format!("decided: {choice}"),
            None if decision.options.is_empty() => "open, with no options yet".to_owned(),
            None => {
                let labels: Vec<_> = decision.options.iter().map(|o| o.label.as_str()).collect();
                format!("waits for the director: {}", labels.join(" / "))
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

fn write_runs(text: &mut String, snapshot: &ProjectSnapshot) {
    let mut runs: Vec<_> = snapshot
        .runs
        .iter()
        .filter(|run| run.role != Role::Producer)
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
            Event::Message { role, text } if role == "director" => {
                Some(format!("Director: {text}"))
            }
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
