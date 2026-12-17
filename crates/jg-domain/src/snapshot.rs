//! What the service sends to the app. It holds no log lines and no media bytes.

use serde::{Deserialize, Serialize};

use crate::asset::AssetEntry;
use crate::check::CheckFailure;
use crate::common::{Cost, Date, DateTime, DecisionId, Entry, ProjectData, RunId, TaskId};
use crate::decision::Decision;
use crate::event::{Event, EventLine, Outcome, Role, StateKind};
use crate::project::ProjectConfig;
use crate::review::Review;
use crate::task::{Department, Task};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProjectSnapshot {
    pub config: Entry<ProjectConfig>,
    pub tasks: Vec<Entry<Task>>,
    pub decisions: Vec<Entry<Decision>>,
    pub reviews: Vec<Entry<Review>>,
    pub assets: Vec<AssetEntry>,
    pub runs: Vec<RunSummary>,
    pub chat: Vec<LogCursor>,
    pub checks: Vec<CheckFailure>,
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
    let first = lines.first()?;
    let mut summary = RunSummary {
        run: first.run.clone(),
        task: None,
        department: Department::Producer,
        role: Role::Worker,
        model: String::new(),
        state: RunState::Working,
        reason: None,
        decision: None,
        until: None,
        outcome: None,
        cost: None,
        started: first.ts,
        ended: None,
        cursor: LogCursor {
            log,
            lines: u32::try_from(lines.len()).unwrap_or(u32::MAX),
        },
    };
    for line in lines {
        match &line.event {
            Event::RunStarted {
                task, role, model, ..
            } => {
                summary.task = *task;
                summary.role = *role;
                summary.model.clone_from(model);
                summary.started = line.ts;
            }
            Event::State {
                state,
                reason,
                decision,
            } => {
                summary.state = match state {
                    StateKind::Working => RunState::Working,
                    StateKind::Waiting => RunState::Waiting,
                    StateKind::Paused => RunState::Paused,
                    StateKind::Done => RunState::Done,
                    StateKind::Failed => RunState::Failed,
                };
                summary.reason.clone_from(reason);
                summary.decision = *decision;
            }
            Event::RateLimited { until, .. } => summary.until = *until,
            Event::Usage {
                cost: Some(cost), ..
            } => {
                summary.cost = Some(
                    summary
                        .cost
                        .as_ref()
                        .map_or_else(|| cost.clone(), |sum| sum.add(cost)),
                );
            }
            Event::RunEnded { outcome, reason } => {
                summary.state = match outcome {
                    Outcome::Done => RunState::Done,
                    Outcome::Failed => RunState::Failed,
                    Outcome::Cancelled => RunState::Cancelled,
                    Outcome::Paused => RunState::Paused,
                };
                summary.outcome = Some(*outcome);
                if reason.is_some() {
                    summary.reason.clone_from(reason);
                }
                summary.ended = Some(line.ts);
            }
            _ => {}
        }
    }
    summary.department = match (summary.role, summary.task) {
        (Role::Producer, _) | (_, None) => Department::Producer,
        (_, Some(id)) => data
            .tasks
            .iter()
            .filter_map(Entry::ok)
            .find(|task| task.id == id)
            .map_or(Department::Producer, |task| task.department),
    };
    Some(summary)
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
