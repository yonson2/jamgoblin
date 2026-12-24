//! One open project: the latest snapshot, its runs, the producer chat, and what the views derive.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use jg_protocol::jg_domain::asset::{
    AssetEntry, Badge, BlockerReason, artwork_asset, export_blockers,
};
use jg_protocol::jg_domain::card::GameCard;
use jg_protocol::jg_domain::check::CheckFailure;
use jg_protocol::jg_domain::common::{
    ContentHash, DateTime, Entry, ItemRef, ProjectId, RelPath, RunId, TaskId,
};
use jg_protocol::jg_domain::decision::Decision;
use jg_protocol::jg_domain::event::{Event, EventLine, Outcome, Role};
use jg_protocol::jg_domain::review::Verdict;
use jg_protocol::jg_domain::snapshot::{
    GAME_PREVIEW, LogCursor, LogRef, ProjectSnapshot, RunState, RunSummary, department,
};
use jg_protocol::jg_domain::task::{
    Column, Department, Task, TaskStatus, board_column, is_finished,
};
use jg_protocol::jg_domain::version::{self, Version, VersionState};
use jg_protocol::{PlayBuild, WebBuild};
use time::{OffsetDateTime, UtcOffset};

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
    pub flag: StatusFlag,
}

/// What a department status needs from the director, beyond its runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusFlag {
    None,
    NeedsYou,
    Blocked,
}

/// One entry of the needs-you list.
#[derive(Clone, Debug, PartialEq)]
pub enum NeedsYou<'a> {
    Decision(&'a Decision),
    Check(&'a CheckFailure),
    Blocked(&'a AssetEntry),
    Approval(&'a Task),
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectModel {
    pub id: ProjectId,
    pub snapshot: ProjectSnapshot,
    pub runs: Vec<RunModel>,
    pub chat: Option<ChatModel>,
    /// `None`: there is no build of the current `main`. `AppState::build_web` makes one.
    pub web_build: Option<WebBuild>,
    /// The program of `main`.
    pub play_build: Option<PlayBuild>,
    /// The programs of the versions that the director asked for.
    pub old_builds: BTreeMap<u32, PlayBuild>,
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
            web_build: None,
            play_build: None,
            old_builds: BTreeMap::new(),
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

    pub fn card(&self) -> Option<&GameCard> {
        self.snapshot.card.as_ref()?.ok()
    }

    /// Every version of the game, the oldest first.
    pub fn versions(&self) -> Vec<&Version> {
        version::sorted(&self.snapshot.versions)
    }

    pub fn version(&self, number: u32) -> Option<&Version> {
        let mut versions = self.snapshot.versions.iter().filter_map(Entry::ok);
        versions.find(|version| version.number == number)
    }

    /// The version that is in the game now.
    pub fn current_version(&self) -> Option<&Version> {
        version::current(&self.snapshot.versions)
    }

    /// What the goblins changed and the director did not decide about, the oldest first.
    pub fn new_versions(&self) -> Vec<&Version> {
        let mut new = self.versions();
        new.retain(|version| version.state == VersionState::New && version.before.is_some());
        new
    }

    /// The other versions that also leave the game when it goes to `number`.
    pub fn also_leave(&self, number: u32, from: u32) -> Vec<&Version> {
        // The time is not in the answer.
        version::go_to(&self.snapshot.versions, number, OffsetDateTime::UNIX_EPOCH)
            .iter()
            .filter(|version| version.state == VersionState::Left && version.number != from)
            .filter_map(|version| self.version(version.number))
            .collect()
    }

    /// How many versions the goblins made.
    pub fn versions_made(&self) -> u32 {
        let made = self.versions().iter().filter(|v| v.run.is_some()).count();
        u32::try_from(made).unwrap_or(u32::MAX)
    }

    /// The program of a version, or of `main` when `version` is `None`.
    pub fn build(&self, version: Option<u32>) -> Option<&PlayBuild> {
        let Some(number) = version else {
            return self.play_build.as_ref();
        };
        // A program that was not in use for a long time is gone from the disk.
        let here = |build: &&PlayBuild| match build {
            PlayBuild::Ready {
                program, version, ..
            } => *version == Some(number) && program.is_file(),
            _ => false,
        };
        let main = self.play_build.as_ref().filter(here);
        main.or_else(|| {
            let old = self.old_builds.get(&number);
            old.filter(|build| !matches!(build, PlayBuild::Ready { .. }) || here(build))
        })
    }

    /// The game has no version of its own yet: `main` still has the demo of the template.
    pub fn is_first(&self) -> bool {
        self.card().is_some() && self.snapshot.versions.is_empty()
    }

    /// The tasks of the first version, when the producer has made them.
    pub fn first_tasks(&self) -> Vec<&Task> {
        let mut tasks: Vec<_> = self.tasks().collect();
        tasks.sort_by_key(|task| task.id);
        let first = tasks.first().map(|task| task.milestone.clone());
        tasks.retain(|task| Some(&task.milestone) == first.as_ref());
        tasks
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
        if let LogRef::Chat(day) = log {
            // The first message of a day starts a new log.
            let newer = match self.chat.as_ref().map(|chat| &chat.cursor.log) {
                Some(LogRef::Chat(shown)) => day > shown,
                _ => true,
            };
            if newer {
                self.chat = Some(ChatModel::new(LogCursor {
                    log: log.clone(),
                    lines: 0,
                }));
            }
            if let Some(chat) = self.chat.as_mut().filter(|chat| chat.cursor.log == *log) {
                chat.apply(index, line);
            }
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

    /// The runs that wait on an ask, oldest ask first. Each has `summary.ask`.
    pub fn open_asks(&self) -> Vec<&RunModel> {
        let mut runs: Vec<&RunModel> = self
            .runs
            .iter()
            .filter(|run| run.summary.ask.is_some())
            .collect();
        runs.sort_by_key(|run| run.summary.ask.as_ref().map(|ask| ask.at));
        runs
    }

    /// The newest run of each active task that failed, and why. The task waits until the director
    /// resumes the run.
    pub fn failed_runs(&self) -> Vec<(RunId, String)> {
        self.tasks()
            .filter(|task| task.status == TaskStatus::Active)
            .filter_map(|task| {
                self.runs
                    .iter()
                    .map(|run| &run.summary)
                    .filter(|run| run.task == Some(task.id) && run.role == Role::Worker)
                    .max_by_key(|run| run.started)
            })
            .filter(|run| run.state == RunState::Failed)
            .map(|run| (run.run.clone(), run.reason.clone().unwrap_or_default()))
            .collect()
    }

    /// The oldest question of Pec that the director can answer now.
    pub fn question(&self) -> Option<&Decision> {
        self.needs_you().into_iter().find_map(|item| match item {
            NeedsYou::Decision(decision) => Some(decision),
            _ => None,
        })
    }

    /// The newest run that stands still with no question: the agent tool has a limit, or the
    /// director stopped it.
    pub fn asleep(&self) -> Option<&RunSummary> {
        let runs = || self.runs.iter().map(|run| &run.summary);
        let is_newest = |run: &&RunSummary| {
            let same = |other: &&RunSummary| (other.role, other.task) == (run.role, run.task);
            !runs().filter(same).any(|other| other.started > run.started)
        };
        runs()
            .filter(|run| run.state == RunState::Paused && run.ask.is_none())
            .filter(is_newest)
            // The director can start only a goblin again, not Pec.
            .max_by_key(|run| (run.role == Role::Worker, run.started))
    }

    /// Each thing that waits for the director in the notes, by its name.
    pub fn waits(&self) -> Vec<String> {
        let items = self.needs_you().into_iter();
        let items = items.filter(|item| !matches!(item, NeedsYou::Blocked(_)));
        let mut waits: Vec<String> = items.map(|item| self.needs_you_name(&item)).collect();
        waits.extend(self.open_asks().into_iter().map(|run| self.task_title(run)));
        let failed = self.failed_runs();
        let failed = failed.iter().filter_map(|(run, _)| self.run(run));
        waits.extend(failed.map(|run| self.task_title(run)));
        waits
    }

    /// The producer has a message to answer. The text of the answer can come late, all at once.
    pub fn producer_is_working(&self) -> bool {
        self.runs
            .iter()
            .any(|run| run.summary.role == Role::Producer && run.summary.state == RunState::Working)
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

    /// Waiting decisions, then tasks to approve, then check failures, then export blockers. The
    /// template's demo files are not in the list: only Usage rights shows them.
    pub fn needs_you(&self) -> Vec<NeedsYou<'_>> {
        let decisions = self
            .decisions()
            .filter(|decision| decision.is_asked(&self.snapshot.tasks))
            .map(NeedsYou::Decision);
        let approvals = self
            .tasks()
            .filter(|task| {
                self.verdict(task.id).is_some() && self.task_column(task) != Column::Done
            })
            .map(NeedsYou::Approval);
        let checks = self.snapshot.checks.iter().map(NeedsYou::Check);
        let blocked = export_blockers(&self.snapshot.assets)
            .into_iter()
            .filter(|asset| !asset.is_demo())
            .map(NeedsYou::Blocked);
        decisions
            .chain(approvals)
            .chain(checks)
            .chain(blocked)
            .collect()
    }

    /// One item in a few words: "Decision: Art style".
    pub fn needs_you_title(&self, item: &NeedsYou<'_>) -> String {
        format!("{}: {}", kind_label(item), self.needs_you_name(item))
    }

    /// A failed check in plain words: what broke, and what it means for the game.
    pub fn check_words(&self, check: &CheckFailure) -> (String, &'static str) {
        let path = check.file.as_str();
        let titled = |kind: &str, title: Option<&str>| {
            format!(
                "{kind}: {}",
                title.map_or_else(|| slug_title(path), str::to_owned)
            )
        };
        if path.starts_with(".jamgoblin/tasks/") {
            let title = self
                .snapshot
                .tasks
                .iter()
                .find(|entry| entry.path == check.file)
                .and_then(Entry::ok)
                .map(|task| task.title.as_str());
            let effect = if title.is_none() {
                words::TASK_UNREADABLE_SENTENCE
            } else if check.problem.ends_with("which does not exist") {
                words::TASK_WAITS_MISSING
            } else {
                words::TASK_BROKEN
            };
            (titled(words::TASK, title), effect)
        } else if path.starts_with(".jamgoblin/decisions/") {
            let title = self
                .snapshot
                .decisions
                .iter()
                .find(|entry| entry.path == check.file)
                .and_then(Entry::ok)
                .map(|decision| decision.title.as_str());
            (titled(words::DECISION, title), words::DECISION_BROKEN)
        } else if path.starts_with(".jamgoblin/rights/") {
            (words::RIGHTS_RECORD.to_owned(), words::RIGHTS_RECORD_BROKEN)
        } else if path.starts_with(".jamgoblin/") {
            (words::WORK_LOG.to_owned(), words::WORK_LOG_BROKEN)
        } else {
            let name = path.rsplit('/').next().unwrap_or(path);
            (name.to_owned(), words::NO_RECORD_SENTENCE)
        }
    }

    /// The latest run of a task in its own department.
    pub fn task_run(&self, task: &Task) -> Option<&RunModel> {
        self.runs
            .iter()
            .filter(|run| {
                run.summary.task == Some(task.id) && run.summary.department == task.department
            })
            .max_by_key(|run| run.summary.started)
    }

    /// The problems listed under "## Findings" in the latest second opinion on a task.
    pub fn findings(&self, task: TaskId) -> Vec<String> {
        let Some(review) = self
            .snapshot
            .reviews
            .iter()
            .filter_map(Entry::ok)
            .rfind(|review| review.task == task)
        else {
            return Vec::new();
        };
        review
            .body
            .lines()
            .skip_while(|line| line.trim() != "## Findings")
            .skip(1)
            .take_while(|line| !line.starts_with("## "))
            .filter_map(|line| {
                let line = line.trim();
                let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
                if rest.len() < line.len() {
                    rest.strip_prefix(". ")
                } else {
                    line.strip_prefix("- ").or_else(|| line.strip_prefix("* "))
                }
            })
            .map(str::to_owned)
            .collect()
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

    /// The PNG the director selected for the studio easel, and its revision. `None` when no
    /// image is selected or the file is missing. Read the bytes with `ReadBlob`.
    pub fn studio_artwork(&self) -> Option<(RelPath, String)> {
        let path = self.snapshot.config.ok()?.artwork.as_ref()?;
        let asset = artwork_asset(&self.snapshot.assets, path)?;
        Some((path.clone(), self.revision(&asset.content_hash)))
    }

    /// The files the director can select as the studio artwork, with `AppState::set_artwork`.
    pub fn artwork_choices(&self) -> impl Iterator<Item = &RelPath> {
        self.snapshot
            .assets
            .iter()
            .map(|asset| &asset.media)
            .filter(|path| artwork_asset(&self.snapshot.assets, path).is_some())
    }

    /// The latest game screenshot from a passed check, and its revision. `None` before the first
    /// one. Read the bytes with `ReadBlob`.
    pub fn studio_game_preview(&self) -> Option<(RelPath, String)> {
        let hash = self.snapshot.game_preview.as_ref()?;
        Some((RelPath::new(GAME_PREVIEW), self.revision(hash)))
    }

    /// Changes when the project or the file's bytes change.
    fn revision(&self, hash: &ContentHash) -> String {
        format!("{}:{hash}", self.id.as_str())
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

    /// The titles of task files the studio cannot read.
    pub fn broken_tasks(&self) -> Vec<String> {
        self.snapshot
            .checks
            .iter()
            .filter(|check| {
                check.file.as_str().starts_with(".jamgoblin/tasks/")
                    && !self
                        .snapshot
                        .tasks
                        .iter()
                        .any(|entry| entry.path == check.file && entry.ok().is_some())
            })
            .map(|check| slug_title(check.file.as_str()))
            .collect()
    }

    /// What a blocked task waits for: its unfinished dependencies, in words.
    pub fn waits_for(&self, task: &Task) -> Vec<String> {
        task.depends_on
            .iter()
            .filter(|&&item| !is_finished(item, &self.snapshot.tasks, &self.snapshot.decisions))
            .map(|&item| match item {
                ItemRef::Task(id) => self
                    .tasks()
                    .find(|task| task.id == id)
                    .map_or_else(|| words::MISSING_TASK.to_owned(), |task| task.title.clone()),
                ItemRef::Decision(id) => self
                    .decisions()
                    .find(|decision| decision.id == id)
                    .map_or_else(
                        || words::MISSING_DECISION.to_owned(),
                        |decision| format!("{}: {}", words::YOUR_DECISION, decision.title),
                    ),
            })
            .collect()
    }

    /// The needs-you items that belong to a department. A decision belongs to the departments
    /// whose tasks wait for it, or to the producer.
    pub fn department_needs_you(&self, department: Department) -> Vec<NeedsYou<'_>> {
        self.needs_you()
            .into_iter()
            .filter(|item| match item {
                NeedsYou::Decision(decision) => {
                    let mut waiting = self
                        .tasks()
                        .filter(|task| task.depends_on.contains(&ItemRef::Decision(decision.id)));
                    match waiting.next() {
                        Some(first) => {
                            first.department == department
                                || waiting.any(|task| task.department == department)
                        }
                        None => department == Department::Producer,
                    }
                }
                NeedsYou::Approval(task) => task.department == department,
                NeedsYou::Check(check) => {
                    let path = check.file.as_str();
                    if path.starts_with(".jamgoblin/tasks/") {
                        self.snapshot
                            .tasks
                            .iter()
                            .find(|entry| entry.path == check.file)
                            .and_then(Entry::ok)
                            .map_or(department == Department::Producer, |task| {
                                task.department == department
                            })
                    } else if path.starts_with(".jamgoblin/") {
                        department == Department::Producer
                    } else {
                        self.snapshot
                            .assets
                            .iter()
                            .find(|asset| asset.media == check.file)
                            .and_then(|asset| self.asset_department(asset))
                            == Some(department)
                    }
                }
                NeedsYou::Blocked(asset) => self.asset_department(asset) == Some(department),
            })
            .collect()
    }

    /// A needs-you item in a few words, for a status line: its name only, no kind.
    pub fn needs_you_name(&self, item: &NeedsYou<'_>) -> String {
        match item {
            NeedsYou::Decision(decision) => decision.title.clone(),
            NeedsYou::Approval(task) => task.title.clone(),
            NeedsYou::Check(check) => {
                let path = check.file.as_str();
                if path.starts_with(".jamgoblin/rights/") {
                    words::RIGHTS_RECORD_NAME.to_owned()
                } else if path.starts_with(".jamgoblin/tasks/")
                    || path.starts_with(".jamgoblin/decisions/")
                {
                    let (title, _) = self.check_words(check);
                    title
                        .split_once(": ")
                        .map_or(title.clone(), |(_, name)| name.to_owned())
                } else {
                    self.check_words(check).0
                }
            }
            NeedsYou::Blocked(asset) => asset
                .media
                .as_str()
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_owned(),
        }
    }

    /// The line on a department's label: one short name, else a count by kind.
    fn needs_you_line(&self, items: &[NeedsYou<'_>]) -> String {
        match items {
            [one] => {
                let name = self.needs_you_name(one);
                if name.chars().count() > MAX_LABEL_NAME {
                    kind_count(items, false)
                } else {
                    name
                }
            }
            _ => kind_count(items, false),
        }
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
        self.runs.iter().filter(move |run| {
            run.summary.department == department
                || (department == Department::Qa && run.summary.role == Role::Reviewer)
        })
    }

    /// A department's runs, most urgent first: waiting, paused, working, failed, done,
    /// cancelled. Ties go to the latest start.
    fn urgent_runs(&self, department: Department) -> Vec<&RunModel> {
        let mut runs: Vec<&RunModel> = self.department_runs(department).collect();
        runs.sort_by_key(|run| {
            (
                urgency(run.summary.state),
                std::cmp::Reverse(run.summary.started),
            )
        });
        runs
    }

    /// The state of a department's most urgent run.
    pub fn department_state(&self, department: Department) -> Option<RunState> {
        self.urgent_runs(department)
            .first()
            .map(|run| run.summary.state)
    }

    pub fn department_status(&self, department: Department, offset: UtcOffset) -> DepartmentStatus {
        let needs = self.department_needs_you(department);
        if !needs.is_empty() {
            let what = self.needs_you_line(&needs);
            return DepartmentStatus {
                character: CharacterState::Waiting,
                line: format!("{}: {what}", words::NEEDS_YOU),
                flag: StatusFlag::NeedsYou,
            };
        }
        let runs = self.urgent_runs(department);
        let idle = || {
            let blocked = self
                .department_tasks(department)
                .find(|task| self.task_column(task) == Column::Blocked);
            match blocked.map(|task| self.waits_for(task)) {
                Some(waits) if !waits.is_empty() => DepartmentStatus {
                    character: CharacterState::Idle,
                    line: format!("{} {}", words::WAITS_FOR, waits.join(", ")),
                    flag: StatusFlag::Blocked,
                },
                _ => DepartmentStatus {
                    character: CharacterState::Idle,
                    line: words::IDLE.to_owned(),
                    flag: StatusFlag::None,
                },
            }
        };
        let Some(run) = runs.first() else {
            return idle();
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
                format!(
                    "{}: {}",
                    words::WORKING,
                    short_title(department, &self.task_title(run))
                ),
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
                let line = match summary.until {
                    Some(until) => format!("{} {}", words::PAUSED_UNTIL, clock_time(until, offset)),
                    None => words::PAUSED.to_owned(),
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
            // A finished chat is no finished work: the producer is free.
            RunState::Done if summary.task.is_none() => return idle(),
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
        DepartmentStatus {
            character,
            line,
            flag: StatusFlag::None,
        }
    }

    /// Which departments are paused, until when, and why, in one sentence.
    /// "Paused until 14:00", and which departments, why, and that they go on by themselves.
    pub fn paused_summary(&self, offset: UtcOffset) -> Option<(String, String)> {
        let paused: Vec<&RunModel> = DEPARTMENTS
            .iter()
            .filter_map(|&department| self.urgent_runs(department).first().copied())
            .filter(|run| run.summary.state == RunState::Paused)
            // An ask, and a run that the director stopped, do not start again by themselves.
            .filter(|run| {
                run.summary.ask.is_none() && run.summary.outcome != Some(Outcome::Cancelled)
            })
            .collect();
        let first = paused.first()?;
        let names: Vec<&str> = paused
            .iter()
            .map(|run| crate::views::department_name(run.summary.department))
            .collect();
        let names = match names.split_last() {
            Some((last, [])) => (*last).to_owned(),
            Some((last, rest)) => format!("{} {} {last}", rest.join(", "), words::AND),
            None => String::new(),
        };
        let title = match paused.iter().filter_map(|run| run.summary.until).min() {
            Some(until) => format!("{} {}", words::PAUSED_UNTIL, clock_time(until, offset)),
            None => words::PAUSED.to_owned(),
        };
        let mut body = format!(
            "{names} {}.",
            if paused.len() == 1 {
                words::IS_PAUSED
            } else {
                words::ARE_PAUSED
            }
        );
        if let Some(reason) = &first.summary.reason {
            let _ = write!(body, " {}.", reason.trim_end_matches('.'));
        }
        let _ = write!(body, " {}", words::START_AGAIN);
        Some((title, body))
    }
}

/// `.jamgoblin/tasks/0002-broken-header.md` reads as "Broken header".
/// The longest name a department label shows; a longer one becomes "1 file".
const MAX_LABEL_NAME: usize = 20;

/// One needs-you item's kind, as `[one, many]`.
/// The kind of a thing that waits, in the words of the Needs you sections.
/// "b63eb418": a usage-rights record by the start of its file name.
pub fn record_id(path: &str) -> &str {
    let stem = path
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .trim_end_matches(".toml");
    stem.get(..8).unwrap_or(stem)
}

pub fn kind_label(item: &NeedsYou<'_>) -> &'static str {
    match item {
        NeedsYou::Decision(_) => words::DECISION,
        NeedsYou::Approval(_) => words::APPROVALS,
        NeedsYou::Check(check) if check.file.as_str().starts_with(".jamgoblin/tasks/") => {
            words::TASK_TO_FIX
        }
        NeedsYou::Check(_) => words::FILE_TO_FIX,
        NeedsYou::Blocked(_) => words::BLOCKED_FROM_SALE,
    }
}

pub fn kind(item: &NeedsYou<'_>) -> [&'static str; 2] {
    match item {
        NeedsYou::Decision(_) => words::KIND_DECISION,
        NeedsYou::Approval(_) => words::KIND_APPROVAL,
        NeedsYou::Check(check) if check.file.as_str().starts_with(".jamgoblin/tasks/") => {
            words::KIND_TASK
        }
        NeedsYou::Check(check) if check.file.as_str().starts_with(".jamgoblin/decisions/") => {
            words::KIND_DECISION
        }
        NeedsYou::Check(_) | NeedsYou::Blocked(_) => words::KIND_FILE,
    }
}

/// "1 decision and 3 files": what waits, counted by kind.
pub fn kind_count(items: &[NeedsYou<'_>], tool_missing: bool) -> String {
    let mut counts: Vec<([&str; 2], usize)> = Vec::new();
    if tool_missing {
        counts.push((words::KIND_TOOL, 1));
    }
    for item in items {
        let kind = kind(item);
        match counts.iter_mut().find(|(seen, _)| *seen == kind) {
            Some((_, count)) => *count += 1,
            None => counts.push((kind, 1)),
        }
    }
    let parts: Vec<String> = counts
        .iter()
        .map(|([one, many], count)| format!("{count} {}", if *count == 1 { one } else { many }))
        .collect();
    match parts.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} {} {last}", rest.join(", "), words::AND),
        None => String::new(),
    }
}

/// A task title without its department's own name: "Second opinion on movement" is "Movement"
/// under the Second opinion figure.
/// The name of a version. A task starts with its department, and a version does not need it.
pub fn version_title(version: &Version) -> String {
    let parts = DEPARTMENTS
        .iter()
        .map(|who| short_title(*who, &version.name));
    parts
        .min_by_key(String::len)
        .unwrap_or_else(|| version.name.clone())
}

pub fn short_title(department: Department, title: &str) -> String {
    let name = crate::views::department_name(department);
    let rest = title
        .get(..name.len())
        .filter(|head| head.eq_ignore_ascii_case(name))
        .and_then(|_| title.get(name.len()..))
        .map(|rest| {
            let rest = rest.trim_start();
            ["on ", "of ", "for ", ": "]
                .iter()
                .find_map(|word| rest.strip_prefix(word))
                .unwrap_or(rest)
                .trim_start()
        })
        .filter(|rest| !rest.is_empty());
    rest.map_or_else(
        || title.to_owned(),
        |rest| {
            let mut chars = rest.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_uppercase().chain(chars).collect()
            })
        },
    )
}

fn slug_title(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let stem = name.split('.').next().unwrap_or(name);
    let slug = stem.trim_start_matches(|c: char| c.is_ascii_digit() || c == '-');
    let text = slug.replace('-', " ");
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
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

/// "Second opinion found 3 problems", or the plain verdict word.
pub fn verdict_line(verdict: Verdict, problems: usize) -> String {
    match verdict {
        Verdict::Findings if problems > 0 => format!(
            "{} {problems} {}",
            words::FOUND,
            if problems == 1 {
                words::PROBLEM
            } else {
                words::PROBLEMS
            }
        ),
        _ => verdict_word(verdict).to_owned(),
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

/// `HH:MM` in the shown time zone.
pub fn clock_time(time: DateTime, offset: UtcOffset) -> String {
    let local = time.to_offset(offset);
    format!("{:02}:{:02}", local.hour(), local.minute())
}
