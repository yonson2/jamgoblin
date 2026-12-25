//! One open project: the latest snapshot, its runs, the producer chat, and what the views derive.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashSet};

use jg_protocol::jg_domain::asset::{AssetEntry, export_blockers};
use jg_protocol::jg_domain::card::GameCard;
use jg_protocol::jg_domain::check::CheckFailure;
use jg_protocol::jg_domain::common::{
    ContentHash, DateTime, Entry, ProjectId, RelPath, RunId, TaskId,
};
use jg_protocol::jg_domain::decision::Decision;
use jg_protocol::jg_domain::event::{Event, EventLine, Role};
use jg_protocol::jg_domain::project::{Shape, Target};
use jg_protocol::jg_domain::review::Verdict;
use jg_protocol::jg_domain::snapshot::{
    GAME_PREVIEW, LogCursor, LogRef, ProjectSnapshot, RunState, RunSummary, department,
};
use jg_protocol::jg_domain::task::{Column, Department, Task, TaskStatus, board_column};
use jg_protocol::jg_domain::version::{self, Version, VersionState};
use jg_protocol::{PlayBuild, WebBuild};
use time::{OffsetDateTime, UtcOffset};

use crate::models::chat::ChatModel;
use crate::models::log::OpenLog;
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
    /// The job that the director looks at, behind the scenes.
    pub open_log: Option<OpenLog>,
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
            open_log: None,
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

    /// Where people play the game, as the director chose it.
    pub fn targets(&self) -> &[Target] {
        let config = self.snapshot.config.ok();
        config.map_or(&[], |config| &config.targets)
    }

    /// The game is for a wide screen, with keys and the mouse.
    pub fn is_wide(&self) -> bool {
        let config = self.snapshot.config.ok();
        config.is_some_and(|config| config.shape == Shape::Wide)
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
                Some(run) => {
                    *run = RunModel {
                        summary: summary.clone(),
                    }
                }
                None => self.runs.push(RunModel {
                    summary: summary.clone(),
                }),
            }
        }
        let latest = snapshot.chat.iter().max_by_key(|cursor| match cursor.log {
            LogRef::Chat(day) => Some(day),
            LogRef::Run(_) => None,
        });
        match (&mut self.chat, latest) {
            (Some(chat), Some(cursor)) if chat.cursor.log == cursor.log => {
                if cursor.lines > chat.cursor.lines {
                    self.chat = Some(ChatModel::next(self.chat.take(), cursor.clone()));
                }
            }
            (_, Some(cursor)) => {
                self.chat = Some(ChatModel::next(self.chat.take(), cursor.clone()));
            }
            (chat, None) => *chat = None,
        }
        self.snapshot = snapshot;
    }

    /// The chat log before the one that the chat shows.
    pub fn chat_before(&self) -> Option<&LogCursor> {
        let LogRef::Chat(shown) = self.chat.as_ref()?.cursor.log else {
            return None;
        };
        let day = |cursor: &&LogCursor| match cursor.log {
            LogRef::Chat(day) if day < shown => Some(day),
            _ => None,
        };
        let logs = self.snapshot.chat.iter().filter(|log| day(log).is_some());
        logs.max_by_key(day)
    }

    /// Replay restarts from time 0, so the run models go.
    pub fn restart(&mut self) {
        self.runs.clear();
        self.open_log = None;
    }

    pub fn apply_run_event(&mut self, log: &LogRef, index: Option<u32>, line: &EventLine) {
        if let LogRef::Chat(day) = log {
            // The first message of a day starts a new log.
            let newer = match self.chat.as_ref().map(|chat| &chat.cursor.log) {
                Some(LogRef::Chat(shown)) => day > shown,
                _ => true,
            };
            if newer {
                let cursor = LogCursor {
                    log: log.clone(),
                    lines: 0,
                };
                self.chat = Some(ChatModel::next(self.chat.take(), cursor));
            }
            if let Some(chat) = self.chat.as_mut().filter(|chat| chat.cursor.log == *log) {
                chat.apply(index, line);
            }
        }
        if let Some(open) = self.open_log.as_mut().filter(|open| open.log == *log) {
            open.apply(index, line);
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

    /// Who works now: the same goblin as on the stage, and Pec only when no goblin works.
    pub fn at_work(&self) -> Option<&RunSummary> {
        let runs = self.runs.iter().map(|run| &run.summary);
        runs.filter(|run| run.state == RunState::Working)
            .min_by_key(|run| match run.role {
                Role::Worker => 0,
                Role::Reviewer => 1,
                Role::Producer => 2,
            })
    }

    /// The newest run of each log, the newest first. A day with Pec is one job.
    pub fn jobs(&self) -> Vec<&RunSummary> {
        let mut jobs: Vec<_> = self.runs.iter().map(|run| &run.summary).collect();
        jobs.sort_by_key(|run| Reverse(run.started));
        let mut seen = HashSet::new();
        jobs.retain(|run| seen.insert(&run.cursor.log));
        jobs
    }

    pub fn job(&self, log: &LogRef) -> Option<&RunSummary> {
        self.jobs().into_iter().find(|run| run.cursor.log == *log)
    }

    /// Looks at a job. `None`: at the goblin that works now, or at the newest job.
    pub fn open_job(&mut self, log: Option<LogRef>) {
        let log = log.or_else(|| {
            let run = self.at_work().or_else(|| self.jobs().first().copied())?;
            Some(run.cursor.log.clone())
        });
        if self.open_log.as_ref().map(|open| &open.log) != log.as_ref() {
            self.open_log = log.map(OpenLog::new);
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

    /// The name of a file that Pec must repair.
    fn check_name(&self, check: &CheckFailure) -> String {
        let path = check.file.as_str();
        let snapshot = &self.snapshot;
        let title = if path.starts_with(".jamgoblin/tasks/") {
            let entry = snapshot.tasks.iter().find(|entry| entry.path == check.file);
            entry.and_then(Entry::ok).map(|task| task.title.clone())
        } else if path.starts_with(".jamgoblin/decisions/") {
            let mut entries = snapshot.decisions.iter();
            let entry = entries.find(|entry| entry.path == check.file);
            entry.and_then(Entry::ok).map(|found| found.title.clone())
        } else if path.starts_with(".jamgoblin/rights/") {
            Some(words::RIGHTS_RECORD_NAME.to_owned())
        } else if path.starts_with(".jamgoblin/") {
            Some(words::WORK_LOG.to_owned())
        } else {
            Some(path.rsplit('/').next().unwrap_or(path).to_owned())
        };
        title.unwrap_or_else(|| slug_title(path))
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

    /// The latest game screenshot from a passed check, and its revision. `None` before the first
    /// one. Read the bytes with `ReadBlob`.
    pub fn game_preview(&self) -> Option<(RelPath, String)> {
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

    /// A needs-you item in a few words, for a status line: its name only, no kind.
    pub fn needs_you_name(&self, item: &NeedsYou<'_>) -> String {
        match item {
            NeedsYou::Decision(decision) => decision.title.clone(),
            NeedsYou::Approval(task) => task.title.clone(),
            NeedsYou::Check(check) => self.check_name(check),
            NeedsYou::Blocked(asset) => asset
                .media
                .as_str()
                .rsplit('/')
                .next()
                .unwrap_or_default()
                .to_owned(),
        }
    }
}

/// The name of a version. A task starts with its department, and a version does not need it.
pub fn version_title(version: &Version) -> String {
    let parts = DEPARTMENTS
        .iter()
        .map(|who| short_title(*who, &version.name));
    parts
        .min_by_key(String::len)
        .unwrap_or_else(|| version.name.clone())
}

/// A task title without its department's own name: "Second opinion on movement" is "Movement".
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

/// `HH:MM` in the shown time zone.
pub fn clock_time(time: DateTime, offset: UtcOffset) -> String {
    let local = time.to_offset(offset);
    format!("{:02}:{:02}", local.hour(), local.minute())
}
