//! What the service sends to the app. It holds no log lines and no media bytes.

use serde::{Deserialize, Serialize};

use crate::asset::AssetEntry;
use crate::card::GameCard;
use crate::check::CheckFailure;
use crate::common::{
    ContentHash, Cost, Date, DateTime, DecisionId, Entry, ProjectData, RelPath, RunId, TaskId,
};
use crate::decision::Decision;
use crate::event::{AskKind, Event, EventLine, Outcome, Role, StateKind};
use crate::project::ProjectConfig;
use crate::review::Review;
use crate::task::{Department, Task};
use crate::version::Version;

/// The latest game screenshot from a passed check. Only the service writes it.
pub const GAME_PREVIEW: &str = ".jamgoblin/preview.png";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectSnapshot {
    pub config: Entry<ProjectConfig>,
    /// A game from before the card has none.
    pub card: Option<Entry<GameCard>>,
    pub tasks: Vec<Entry<Task>>,
    pub decisions: Vec<Entry<Decision>>,
    pub reviews: Vec<Entry<Review>>,
    pub versions: Vec<Entry<Version>>,
    pub assets: Vec<AssetEntry>,
    pub runs: Vec<RunSummary>,
    pub chat: Vec<LogCursor>,
    pub checks: Vec<CheckFailure>,
    /// The content hash of [`GAME_PREVIEW`], when the file exists.
    pub game_preview: Option<ContentHash>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunState {
    Working,
    Waiting,
    Paused,
    Done,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSummary {
    pub run: RunId,
    pub task: Option<TaskId>,
    pub department: Department,
    pub role: Role,
    pub model: String,
    pub state: RunState,
    pub reason: Option<String>,
    pub decision: Option<DecisionId>,
    #[serde(with = "time::serde::rfc3339::option")]
    pub until: Option<DateTime>,
    pub outcome: Option<Outcome>,
    pub cost: Option<Cost>,
    #[serde(with = "time::serde::rfc3339")]
    pub started: DateTime,
    #[serde(with = "time::serde::rfc3339::option")]
    pub ended: Option<DateTime>,
    /// The ask the run waits on: an `ask` with no `ask_answered` yet.
    pub ask: Option<OpenAsk>,
    pub cursor: LogCursor,
}

/// `.jamgoblin/runs/<start>-<run>.jsonl` or `.jamgoblin/chat/<date>.jsonl`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LogRef {
    Run(RunId),
    Chat(Date),
}

/// `lines` is the number of lines in the log file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogCursor {
    pub log: LogRef,
    pub lines: u32,
}

/// Summarizes the lines of one run. `None` when there are no lines.
pub fn summarize_run(log: LogRef, lines: &[EventLine], data: &ProjectData) -> Option<RunSummary> {
    let mut summary = RunSummary::start(log, lines.first()?);
    for line in lines {
        summary.apply(line);
    }
    summary.cursor.lines = u32::try_from(lines.len()).unwrap_or(u32::MAX);
    summary.department = department(summary.role, summary.task, &data.tasks);
    Some(summary)
}

impl RunSummary {
    /// An empty summary for the run of `first`. `apply` each line, `first` included.
    pub fn start(log: LogRef, first: &EventLine) -> Self {
        Self {
            run: first.run.clone(),
            task: None,
            department: Department::Producer,
            // Only the producer writes in the chat log, and the director's message comes first.
            role: match log {
                LogRef::Chat(_) => Role::Producer,
                LogRef::Run(_) => Role::Worker,
            },
            model: String::new(),
            state: RunState::Working,
            reason: None,
            decision: None,
            until: None,
            outcome: None,
            cost: None,
            started: first.ts,
            ended: None,
            ask: None,
            cursor: LogCursor { log, lines: 0 },
        }
    }

    /// Applies one line. It changes neither `department` nor `cursor`.
    pub fn apply(&mut self, line: &EventLine) {
        match &line.event {
            Event::RunStarted {
                task, role, model, ..
            } => {
                self.task = *task;
                self.role = *role;
                self.model.clone_from(model);
                self.started = line.ts;
            }
            Event::State {
                state,
                reason,
                decision,
            } => {
                self.state = match state {
                    StateKind::Working => RunState::Working,
                    StateKind::Waiting => RunState::Waiting,
                    StateKind::Paused => RunState::Paused,
                    StateKind::Done => RunState::Done,
                    StateKind::Failed => RunState::Failed,
                };
                self.reason.clone_from(reason);
                self.decision = *decision;
                if self.state == RunState::Working {
                    // The run started again after a pause or a failure.
                    self.until = None;
                    self.outcome = None;
                    self.ended = None;
                }
            }
            Event::RateLimited { until, .. } => self.until = *until,
            Event::Usage {
                cost: Some(cost), ..
            } => {
                self.cost = Some(
                    self.cost
                        .as_ref()
                        .map_or_else(|| cost.clone(), |sum| sum.add(cost)),
                );
            }
            Event::Ask {
                ask,
                ask_kind,
                summary,
                paths,
            } => {
                self.ask = Some(OpenAsk {
                    ask: ask.clone(),
                    kind: *ask_kind,
                    summary: summary.clone(),
                    paths: paths.clone(),
                    at: line.ts,
                });
            }
            Event::AskAnswered { ask, .. } => {
                if self.ask.as_ref().is_some_and(|open| open.ask == *ask) {
                    self.ask = None;
                }
            }
            Event::RunEnded { outcome, reason } => {
                if *outcome != Outcome::Paused {
                    self.ask = None;
                }
                self.state = match outcome {
                    Outcome::Done => RunState::Done,
                    Outcome::Failed => RunState::Failed,
                    Outcome::Cancelled => RunState::Cancelled,
                    Outcome::Paused => RunState::Paused,
                };
                self.outcome = Some(*outcome);
                if reason.is_some() {
                    self.reason.clone_from(reason);
                }
                self.ended = Some(line.ts);
            }
            _ => {}
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenAsk {
    pub ask: String,
    pub kind: AskKind,
    pub summary: String,
    pub paths: Vec<RelPath>,
    #[serde(with = "time::serde::rfc3339")]
    pub at: DateTime,
}

/// The department of a run: the producer's, or its task's.
pub fn department(role: Role, task: Option<TaskId>, tasks: &[Entry<Task>]) -> Department {
    match (role, task) {
        (Role::Producer, _) | (_, None) => Department::Producer,
        (Role::Reviewer, _) => Department::Qa,
        (_, Some(id)) => tasks
            .iter()
            .filter_map(Entry::ok)
            .find(|task| task.id == id)
            .map_or(Department::Producer, |task| task.department),
    }
}

/// The snapshot that replay mode starts from: no runs, and every chat cursor at 0.
#[must_use]
pub fn replay_start(snapshot: &ProjectSnapshot) -> ProjectSnapshot {
    let mut start = snapshot.clone();
    start.runs.clear();
    for cursor in &mut start.chat {
        cursor.lines = 0;
    }
    start
}
