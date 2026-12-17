//! One open project: the latest snapshot, its runs, the producer chat, and what the views derive.

use std::fmt::Write as _;

use jg_protocol::jg_domain::asset::{AssetEntry, Badge, BlockerReason, export_blockers};
use jg_protocol::jg_domain::check::CheckFailure;
use jg_protocol::jg_domain::common::{DateTime, Entry, ProjectId, RunId, TaskId};
use jg_protocol::jg_domain::decision::{Decision, DecisionStatus};
use jg_protocol::jg_domain::event::{Event, EventLine};
use jg_protocol::jg_domain::review::Verdict;
use jg_protocol::jg_domain::snapshot::{LogRef, ProjectSnapshot, RunState, department};
use jg_protocol::jg_domain::task::{Column, Department, Task, board_column};
use time::UtcOffset;

use crate::models::chat::ChatModel;
use crate::models::run::RunModel;
use crate::words;

pub const DEPARTMENTS: [Department; 6] = [
    Department::Producer,
    Department::Art,
    Department::Audio,
    Department::Story,
    Department::Code,
    Department::Qa,
];

pub const COLUMNS: [Column; 4] = [Column::Ready, Column::Blocked, Column::Active, Column::Done];

/// Which frame loop a character plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CharacterState {
    Idle,
    Working,
    Waiting,
    Done,
}

impl CharacterState {
    pub const ALL: [Self; 4] = [Self::Idle, Self::Working, Self::Waiting, Self::Done];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Working => "working",
            Self::Waiting => "waiting",
            Self::Done => "done",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DepartmentStatus {
    pub character: CharacterState,
    pub line: String,
}

/// One entry of the needs-you list.
#[derive(Clone, Debug, PartialEq)]
pub enum NeedsYou<'a> {
    Decision(&'a Decision),
    Check(&'a CheckFailure),
    Blocked(&'a AssetEntry),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectModel {
    pub id: ProjectId,
    pub snapshot: ProjectSnapshot,
    pub runs: Vec<RunModel>,
    pub chat: Option<ChatModel>,
}

impl ProjectModel {
    pub fn from_snapshot(id: ProjectId, snapshot: ProjectSnapshot) -> Self {
        let mut model = Self {
            id,
            snapshot: ProjectSnapshot {
                runs: Vec::new(),
                chat: Vec::new(),
                ..snapshot.clone()
            },
            runs: Vec::new(),
            chat: None,
        };
        model.apply_snapshot(snapshot);
        model
    }

    pub fn title(&self) -> &str {
        self.snapshot
            .config
            .ok()
            .map_or(words::APP_NAME, |config| config.title.as_str())
    }

    /// Replaces the snapshot. A run model that is ahead of the new summary keeps its state.
    pub fn apply_snapshot(&mut self, snapshot: ProjectSnapshot) {
        for summary in &snapshot.runs {
            match self
                .runs
                .iter_mut()
                .find(|run| run.summary.run == summary.run)
            {
                Some(run) if run.summary.cursor.lines > summary.cursor.lines => {}
                Some(run) => *run = RunModel::from_summary(summary.clone()),
                None => self.runs.push(RunModel::from_summary(summary.clone())),
            }
        }
        let latest = snapshot.chat.iter().max_by_key(|cursor| match cursor.log {
            LogRef::Chat(day) => Some(day),
            LogRef::Run(_) => None,
        });
        match (&mut self.chat, latest) {
            (Some(chat), Some(cursor)) if chat.cursor.log == cursor.log => {
                if cursor.lines > chat.cursor.lines {
                    *chat = ChatModel::new(cursor.clone());
                }
            }
            (chat, latest) => *chat = latest.cloned().map(ChatModel::new),
        }
        self.snapshot = snapshot;
    }

    /// Replay restarts from time 0, so the run models go.
    pub fn restart(&mut self) {
        self.runs.clear();
    }

    pub fn apply_run_event(&mut self, log: &LogRef, index: Option<u32>, line: &EventLine) {
        if let (LogRef::Chat(_), Some(chat)) = (log, &mut self.chat)
            && chat.cursor.log == *log
        {
            chat.apply(index, line);
        }
        if matches!(line.event, Event::TextDelta { .. })
            && index.is_none()
            && self.run(&line.run).is_none()
        {
            return;
        }
        let position =
            if let Some(position) = self.runs.iter().position(|run| run.summary.run == line.run) {
                position
            } else {
                self.runs.push(RunModel::from_first_line(log.clone(), line));
                self.runs.len() - 1
            };
        let run = &mut self.runs[position];
        if run.apply(index, line) {
            run.summary.department =
                department(run.summary.role, run.summary.task, &self.snapshot.tasks);
        }
    }

    pub fn run(&self, id: &RunId) -> Option<&RunModel> {
        self.runs.iter().find(|run| run.summary.run == *id)
    }

    pub fn run_mut(&mut self, id: &RunId) -> Option<&mut RunModel> {
        self.runs.iter_mut().find(|run| run.summary.run == *id)
    }

    pub fn tasks(&self) -> impl Iterator<Item = &Task> {
        self.snapshot.tasks.iter().filter_map(Entry::ok)
    }

    pub fn decisions(&self) -> impl Iterator<Item = &Decision> {
        self.snapshot.decisions.iter().filter_map(Entry::ok)
    }

    pub fn task_title(&self, run: &RunModel) -> String {
        run.summary
            .task
            .and_then(|id| self.tasks().find(|task| task.id == id))
            .map_or_else(
                || words::CHAT_WITH_YOU.to_owned(),
                |task| task.title.clone(),
            )
    }

    /// Waiting decisions, then check failures, then export blockers.
    pub fn needs_you(&self) -> Vec<NeedsYou<'_>> {
        let decisions = self
            .decisions()
            .filter(|decision| decision.status() == DecisionStatus::Waiting)
            .map(NeedsYou::Decision);
        let checks = self.snapshot.checks.iter().map(NeedsYou::Check);
        let blocked = export_blockers(&self.snapshot.assets)
            .into_iter()
            .map(NeedsYou::Blocked);
        decisions.chain(checks).chain(blocked).collect()
    }

    /// The latest second-opinion verdict on a task.
    pub fn verdict(&self, task: TaskId) -> Option<Verdict> {
        self.snapshot
            .reviews
            .iter()
            .filter_map(Entry::ok)
            .rfind(|review| review.task == task)
            .map(|review| review.verdict)
    }

    /// The media files of the game, which an export would ship.
    pub fn game_files(&self) -> impl Iterator<Item = &AssetEntry> {
        self.snapshot
            .assets
            .iter()
            .filter(|asset| asset.media.is_in("game"))
    }

    /// "Ready to sell", or "Blocked: N files".
    pub fn rights_summary(&self) -> String {
        match export_blockers(&self.snapshot.assets).len() {
            0 => words::READY_TO_SELL.to_owned(),
            1 => format!("{}: 1 {}", words::BLOCKED, words::BLOCKED_FILE),
            count => format!("{}: {count} {}", words::BLOCKED, words::BLOCKED_FILES),
        }
    }

    pub fn task_column(&self, task: &Task) -> Column {
        board_column(task, &self.snapshot.tasks, &self.snapshot.decisions)
    }

    pub fn column(&self, column: Column) -> Vec<&Task> {
        self.tasks()
            .filter(|task| {
                board_column(task, &self.snapshot.tasks, &self.snapshot.decisions) == column
            })
            .collect()
    }

    pub fn department_tasks(&self, department: Department) -> impl Iterator<Item = &Task> {
        self.tasks()
            .filter(move |task| task.department == department)
    }

    /// The files of a department: those whose sidecar names one of its tasks, else images for
    /// Art and sounds for Audio.
    pub fn department_assets(&self, department: Department) -> impl Iterator<Item = &AssetEntry> {
        self.snapshot
            .assets
            .iter()
            .filter(move |asset| self.asset_department(asset) == Some(department))
    }

    fn asset_department(&self, asset: &AssetEntry) -> Option<Department> {
        let task = asset
            .sidecar
            .as_ref()
            .and_then(Entry::ok)
            .and_then(|sidecar| sidecar.task)
            .and_then(|id| self.tasks().find(|task| task.id == id));
        if let Some(task) = task {
            return Some(task.department);
        }
        match media_kind(asset.media.as_str()) {
            Some(MediaKind::Image) => Some(Department::Art),
            Some(MediaKind::Sound) => Some(Department::Audio),
            None => None,
        }
    }

    pub fn department_runs(&self, department: Department) -> impl Iterator<Item = &RunModel> {
        self.runs
            .iter()
            .filter(move |run| run.summary.department == department)
    }

    /// The most urgent run of a department: waiting, paused, working, failed, done, cancelled.
    /// Ties go to the latest start.
    pub fn department_status(&self, department: Department, offset: UtcOffset) -> DepartmentStatus {
        let mut runs: Vec<&RunModel> = self.department_runs(department).collect();
        runs.sort_by_key(|run| {
            (
                urgency(run.summary.state),
                std::cmp::Reverse(run.summary.started),
            )
        });
        let Some(run) = runs.first() else {
            return DepartmentStatus {
                character: CharacterState::Idle,
                line: words::IDLE.to_owned(),
            };
        };
        let summary = &run.summary;
        let reason = || {
            summary
                .reason
                .clone()
                .unwrap_or_else(|| words::NO_REASON.to_owned())
        };
        let (character, mut line) = match summary.state {
            RunState::Working => (
                CharacterState::Working,
                format!("{}: {}", words::WORKING, self.task_title(run)),
            ),
            RunState::Waiting => {
                let decision = summary
                    .decision
                    .and_then(|id| self.decisions().find(|decision| decision.id == id))
                    .map_or_else(|| self.task_title(run), |decision| decision.title.clone());
                (
                    CharacterState::Waiting,
                    format!("{}: {decision}", words::NEEDS_YOU),
                )
            }
            RunState::Paused => {
                let why = summary
                    .reason
                    .clone()
                    .unwrap_or_else(|| words::PLAN_LIMIT.to_owned());
                let line = match summary.until {
                    Some(until) => format!(
                        "{} {}: {why}",
                        words::PAUSED_UNTIL,
                        clock_time(until, offset)
                    ),
                    None => format!("{}: {why}", words::PAUSED),
                };
                (CharacterState::Waiting, line)
            }
            RunState::Failed => (
                CharacterState::Idle,
                format!("{}: {}", words::STOPPED, reason()),
            ),
            RunState::Cancelled => (
                CharacterState::Idle,
                format!("{}: {}", words::CANCELLED, self.task_title(run)),
            ),
            RunState::Done => (
                CharacterState::Done,
                format!("{}: {}", words::DONE, self.task_title(run)),
            ),
        };
        let more = runs[1..]
            .iter()
            .filter(|other| is_open(other.summary.state))
            .count();
        if more > 0 {
            let _ = write!(line, " +{more} {}", words::MORE);
        }
        DepartmentStatus { character, line }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    Image,
    Sound,
}

pub fn media_kind(path: &str) -> Option<MediaKind> {
    let extension = path.rsplit_once('.')?.1.to_ascii_lowercase();
    match extension.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "gif" => Some(MediaKind::Image),
        "wav" | "ogg" | "mp3" | "flac" => Some(MediaKind::Sound),
        _ => None,
    }
}

/// The word for a run state, as on the status lines.
pub fn run_state_word(state: RunState) -> &'static str {
    match state {
        RunState::Working => words::WORKING,
        RunState::Waiting => words::NEEDS_YOU,
        RunState::Paused => words::PAUSED,
        RunState::Done => words::DONE,
        RunState::Failed => words::STOPPED,
        RunState::Cancelled => words::CANCELLED,
    }
}

pub fn column_word(column: Column) -> &'static str {
    match column {
        Column::Ready => words::READY,
        Column::Blocked => words::BLOCKED,
        Column::Active => words::ACTIVE,
        Column::Done => words::DONE,
    }
}

/// Why a file cannot be sold, and the one suggested action.
pub fn blocker_words(reason: &BlockerReason) -> (String, &'static str) {
    match reason {
        BlockerReason::NoRecord => (words::NO_RECORD.to_owned(), words::NO_RECORD_ACTION),
        BlockerReason::StaleRecord => (words::STALE_RECORD.to_owned(), words::STALE_RECORD_ACTION),
        BlockerReason::NotCommercial => (
            words::NOT_COMMERCIAL.to_owned(),
            words::NOT_COMMERCIAL_ACTION,
        ),
        BlockerReason::RightsUnknown => (
            words::RIGHTS_UNKNOWN.to_owned(),
            words::RIGHTS_UNKNOWN_ACTION,
        ),
        BlockerReason::SourceBlocked(source) => (
            format!("{}: {source}", words::SOURCE_BLOCKED),
            words::SOURCE_BLOCKED_ACTION,
        ),
    }
}

pub fn verdict_word(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Pass => words::NO_FINDINGS,
        Verdict::Findings => words::HAS_FINDINGS,
        Verdict::Blocked => words::REVIEW_BLOCKED,
    }
}

pub fn badge_word(badge: Badge) -> &'static str {
    match badge {
        Badge::Sellable => words::SELLABLE,
        Badge::Unknown => words::RIGHTS_NOT_CONFIRMED,
        Badge::Placeholder => words::PLACEHOLDER,
    }
}

/// A run that still works or waits for something.
fn is_open(state: RunState) -> bool {
    matches!(
        state,
        RunState::Working | RunState::Waiting | RunState::Paused
    )
}

fn urgency(state: RunState) -> u8 {
    match state {
        RunState::Waiting => 0,
        RunState::Paused => 1,
        RunState::Working => 2,
        RunState::Failed => 3,
        RunState::Done => 4,
        RunState::Cancelled => 5,
    }
}

/// `HH:MM UTC` in UTC, else `HH:MM` local time.
pub fn clock_time(time: DateTime, offset: UtcOffset) -> String {
    let local = time.to_offset(offset);
    let text = format!("{:02}:{:02}", local.hour(), local.minute());
    if offset == UtcOffset::UTC {
        format!("{text} {}", words::UTC)
    } else {
        text
    }
}
