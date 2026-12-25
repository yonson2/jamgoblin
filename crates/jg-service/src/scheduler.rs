//! The scheduler of one game: one worker at a time. It keeps no list of its own. Each time it
//! looks, it reads the tasks and the run logs, so a crash, a quit and a limit all go on the same
//! way.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, Once, PoisonError};
use std::time::Duration;

use anyhow::Result;
use jg_domain::common::{DateTime, Entry, ProjectId, RunId, TaskId};
use jg_domain::event::{AskAnswer, Event, Outcome, Role, StateKind};
use jg_domain::snapshot::{ProjectSnapshot, RunState, RunSummary};
use jg_domain::task::{Column, TaskStatus, board_column};
use jg_protocol::{PushEvent, ReplyBody, ReplyResult};
use tokio::sync::{Notify, watch};

use crate::projects::{LoadedProject, rejected};
use crate::{Service, awake, plays, producer, runs, tools, worker};

/// The work on one open game.
pub struct Work {
    /// The work folder. Its path never changes (cargo issue 12516).
    pub folder: PathBuf,
    /// The build folder.
    pub build: PathBuf,
    /// Held while a task's work goes into `main`, so no other commit comes between.
    pub main: tokio::sync::Mutex<()>,
    /// Held while something moves or commits to `main` (`head`), only for a moment. The director
    /// can go to another version during a check, and the check then begins again.
    head: Mutex<()>,
    /// Exists when the director did something in this game on this computer. To open a downloaded
    /// game must not start an agent.
    mark: PathBuf,
    changed: Notify,
    live: Mutex<Option<Live>>,
    started: Once,
    /// The director waits for these programs. `None` is the one of `main`.
    plays: Mutex<BTreeSet<Option<u32>>>,
}

struct Live {
    task: TaskId,
    run: RunId,
    stop: watch::Sender<bool>,
}

impl Work {
    pub fn new(data: &Path, project: &ProjectId) -> Self {
        let id = project.as_str();
        Self {
            folder: data.join("worktrees").join(id).join("worker"),
            build: data.join("builds").join(id).join("worker"),
            main: tokio::sync::Mutex::default(),
            mark: data.join("games").join(id),
            changed: Notify::new(),
            live: Mutex::default(),
            started: Once::new(),
            plays: Mutex::default(),
            head: Mutex::default(),
        }
    }

    pub fn ask_play(&self, version: Option<u32>) {
        self.plays().insert(version);
        self.wake();
    }

    fn plays(&self) -> MutexGuard<'_, BTreeSet<Option<u32>>> {
        self.plays.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn head(&self) -> MutexGuard<'_, ()> {
        self.head.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Something changed that can give the scheduler work.
    pub fn wake(&self) {
        self.changed.notify_one();
    }

    /// The director works on this game here, so agents can work on it too.
    pub fn allow(&self) {
        if !self.is_allowed()
            && let Some(folder) = self.mark.parent()
            && let Err(error) = fs::create_dir_all(folder).and_then(|()| fs::write(&self.mark, ""))
        {
            tracing::warn!(%error, "cannot allow work on the game");
        }
        self.wake();
    }

    pub fn is_allowed(&self) -> bool {
        self.mark.is_file()
    }

    /// What must go when the game goes.
    pub fn forget(&self) {
        let _ = fs::remove_file(&self.mark);
    }

    pub fn is_live(&self) -> bool {
        self.live().is_some()
    }

    fn live(&self) -> MutexGuard<'_, Option<Live>> {
        self.live.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits a short time for a run that the director stopped. Its log says so before it ends.
    async fn stopped(&self) {
        let stops = || self.live().as_ref().is_some_and(|live| *live.stop.borrow());
        for _ in 0..100 {
            if !stops() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

/// The next job of a game.
#[derive(Debug, PartialEq, Eq)]
enum Job {
    Start(TaskId),
    Resume(TaskId, RunId),
    /// The subscription is at its limit.
    Wait(DateTime),
    Nothing,
}

/// What a run waits for.
#[derive(Debug, PartialEq, Eq)]
enum Waits {
    ForNothing,
    ForDirector,
    Until(DateTime),
}

fn waits(run: &RunSummary, now: DateTime) -> Waits {
    match run.state {
        // A working run was cut off: only one service works on a game, and it asks this between
        // its runs. The question of a waiting run was decided: its task is ready again.
        RunState::Working | RunState::Done | RunState::Waiting => Waits::ForNothing,
        RunState::Failed | RunState::Cancelled => Waits::ForDirector,
        // The director stopped it: the run ended as cancelled, and then paused.
        RunState::Paused if run.ask.is_some() || run.outcome == Some(Outcome::Cancelled) => {
            Waits::ForDirector
        }
        RunState::Paused => match run.until {
            Some(until) if until > now => Waits::Until(until),
            _ => Waits::ForNothing,
        },
    }
}

/// First the tasks that have begun, then the oldest ready one.
fn next(snapshot: &ProjectSnapshot, now: DateTime) -> Job {
    let mut ready = Job::Nothing;
    let mut tasks: Vec<_> = snapshot.tasks.iter().filter_map(Entry::ok).collect();
    tasks.sort_by_key(|task| task.id);
    for task in tasks {
        let run = runs::latest(snapshot, task.id);
        match (task.status, run) {
            (TaskStatus::Active, None) => return Job::Start(task.id),
            (TaskStatus::Active, Some(run)) => match waits(run, now) {
                Waits::ForNothing => return Job::Resume(task.id, run.run.clone()),
                Waits::Until(until) => return Job::Wait(until),
                Waits::ForDirector => {}
            },
            (TaskStatus::Open, run)
                if ready == Job::Nothing
                    && board_column(task, &snapshot.tasks, &snapshot.decisions)
                        == Column::Ready =>
            {
                ready = match run {
                    Some(run) if matches!(run.state, RunState::Waiting | RunState::Working) => {
                        Job::Resume(task.id, run.run.clone())
                    }
                    _ => Job::Start(task.id),
                };
            }
            _ => {}
        }
    }
    ready
}

/// Starts the scheduler of an open game, once.
pub fn start(service: &Arc<Service>, project: &Arc<LoadedProject>) {
    if project.is_replayed() || project.draft {
        return;
    }
    project.work.started.call_once(|| {
        tokio::spawn(run(Arc::clone(service), Arc::clone(project)));
    });
    project.work.wake();
}

fn can_work(service: &Service, project: &LoadedProject) -> bool {
    service.takes_work()
        && !service.agents.rests()
        && project.work.is_allowed()
        && service.agents.current().is_some()
        && service.toolchain.can_build()
}

async fn run(service: Arc<Service>, project: Arc<LoadedProject>) {
    let mut presence = service.presence.subscribe();
    let mut pushes = service.pushes.subscribe();
    let mut failed = false;
    loop {
        presence.mark_unchanged();
        // Between two runs, because it needs their work folder.
        while service.takes_work() && service.toolchain.can_build() {
            let asked = project.work.plays().pop_first();
            let Some(version) = asked else { break };
            plays::make(&service, &project, version).await;
        }
        let job = if failed || !can_work(&service, &project) {
            Job::Nothing
        } else if let Some(until) = service.limited_until() {
            Job::Wait(until)
        } else {
            look(&service, &project).await
        };
        let until = match job {
            Job::Start(task) => {
                failed = !work(&service, &project, task, None).await;
                continue;
            }
            Job::Resume(task, run) => {
                failed = !work(&service, &project, task, Some(run)).await;
                continue;
            }
            Job::Wait(until) => Some(until),
            Job::Nothing => None,
        };
        let sleep = until.map(|until| {
            Duration::try_from(until - time::OffsetDateTime::now_utc()).unwrap_or_default()
        });
        tokio::select! {
            () = project.work.changed.notified() => {}
            () = tokio::time::sleep(sleep.unwrap_or_default()), if sleep.is_some() => {}
            Ok(()) = presence.changed() => {}
            // An install that ends gives the game its tools, and a login gives it an agent.
            push = pushes.recv() => if !matches!(
                push,
                Ok(PushEvent::Toolchain(_) | PushEvent::AgentTools { .. })
            ) {
                continue;
            }
        }
        failed = false;
    }
}

async fn look(service: &Service, project: &Arc<LoadedProject>) -> Job {
    let root = project.root.clone();
    let loaded = tokio::task::spawn_blocking(move || jg_store::load_project(&root)).await;
    match loaded {
        Ok(Ok(mut snapshot)) => {
            let chosen = service.agents.chosen_at();
            for run in &mut snapshot.runs {
                if run.ended < chosen {
                    run.until = None;
                }
            }
            next(&snapshot, time::OffsetDateTime::now_utc())
        }
        other => {
            tracing::warn!(
                project = project.id.as_str(),
                ?other,
                "cannot look for work"
            );
            Job::Nothing
        }
    }
}

/// Runs one worker. False when it could not even record why it failed: then a new try would fail
/// too, until something changes.
async fn work(
    service: &Arc<Service>,
    project: &Arc<LoadedProject>,
    task: TaskId,
    run: Option<RunId>,
) -> bool {
    let _guard = service.work();
    let _awake = awake::hold();
    let (stop, stopped) = watch::channel(false);
    let set_live = |run: &RunId| {
        *project.work.live() = Some(Live {
            task,
            run: run.clone(),
            stop,
        });
    };
    let result = worker::run(service, project, task, run, stopped, set_live).await;
    *project.work.live() = None;
    if let Err(error) = &result {
        tracing::warn!(project = project.id.as_str(), %task, ?error, "a worker could not run");
        let _ = project.events.send(PushEvent::ServiceNotice {
            text: format!("{error:#}"),
        });
    }
    result.is_ok()
}

/// The director stops the run. It waits until they resume it.
pub fn stop_run(project: &LoadedProject, run: &RunId) -> ReplyResult {
    match project.work.live().as_ref().filter(|live| live.run == *run) {
        Some(live) => {
            let _ = live.stop.send(true);
            ReplyResult::Ok(ReplyBody::Done)
        }
        None => rejected("this run is not working now"),
    }
}

/// The run goes on as soon as the worker is free.
pub async fn resume_run(
    service: &Arc<Service>,
    project: &Arc<LoadedProject>,
    run: RunId,
) -> ReplyResult {
    let working = Event::State {
        state: StateKind::Working,
        reason: None,
        decision: None,
    };
    let reply = change(service, project, run, working, |run| {
        match (&run.ask, run.state) {
            (Some(_), _) => Err("this run waits for your answer".to_owned()),
            (None, RunState::Paused | RunState::Failed | RunState::Cancelled) => Ok(()),
            _ => Err("this run is not stopped".to_owned()),
        }
    })
    .await;
    if matches!(reply, ReplyResult::Ok(_)) {
        // The director can know more than the last answer of the vendor.
        service.set_limit(None);
        project.work.allow();
    }
    reply
}

/// The director does not want what a task makes. The producer hears it.
pub async fn leave_out(
    service: &Arc<Service>,
    project: &Arc<LoadedProject>,
    task: TaskId,
) -> ReplyResult {
    if project.is_replayed() {
        return rejected("a replayed project is read-only");
    }
    project.work.stopped().await;
    let left = Arc::clone(project);
    let left = tokio::task::spawn_blocking(move || {
        let live = left.work.live();
        if live.as_ref().is_some_and(|live| live.task == task) {
            return Err("a goblin works on this now".to_owned());
        }
        tools::leave_out(&left, task)
    });
    match left.await {
        Ok(Ok(title)) => {
            producer::tell(service, project, &format!("Leave it out: {title}"));
            project.work.wake();
            ReplyResult::Ok(ReplyBody::Done)
        }
        Ok(Err(reason)) => rejected(reason),
        Err(error) => ReplyResult::Error {
            message: error.to_string(),
        },
    }
}

pub async fn answer_ask(
    service: &Arc<Service>,
    project: &Arc<LoadedProject>,
    run: RunId,
    ask: String,
    answer: AskAnswer,
) -> ReplyResult {
    let answered = Event::AskAnswered {
        ask: ask.clone(),
        answer,
    };
    let reply = change(service, project, run, answered, move |run| {
        if run.ask.as_ref().is_some_and(|open| open.ask == ask) {
            Ok(())
        } else {
            Err("this question is not open".to_owned())
        }
    })
    .await;
    if matches!(reply, ReplyResult::Ok(_)) {
        project.work.allow();
    }
    reply
}

/// Adds one event to a stopped worker run, when `allowed` says so.
async fn change(
    service: &Arc<Service>,
    project: &Arc<LoadedProject>,
    run: RunId,
    event: Event,
    allowed: impl FnOnce(&RunSummary) -> Result<(), String> + Send + 'static,
) -> ReplyResult {
    if project.is_replayed() {
        return rejected("a replayed project is read-only");
    }
    project.work.stopped().await;
    let (service, project) = (Arc::clone(service), Arc::clone(project));
    let changed = tokio::task::spawn_blocking(move || -> Result<Result<(), String>> {
        // Held to the end, so two clicks give one event.
        let live = project.work.live();
        if live.as_ref().is_some_and(|live| live.run == run) {
            return Ok(Err("this run is working now".to_owned()));
        }
        let snapshot = jg_store::load_project(&project.root)?;
        let found = snapshot
            .runs
            .iter()
            .find(|found| found.run == run && found.role == Role::Worker);
        let Some(found) = found else {
            return Ok(Err("there is no such run".to_owned()));
        };
        let newest = found.task.and_then(|task| runs::latest(&snapshot, task));
        if newest.is_none_or(|newest| newest.run != run) {
            return Ok(Err("a newer run works on this task".to_owned()));
        }
        if let Err(reason) = allowed(found) {
            return Ok(Err(reason));
        }
        runs::reopen(&service, &project, found)?.0.record(event)?;
        Ok(Ok(()))
    });
    match changed.await {
        Ok(Ok(Ok(()))) => ReplyResult::Ok(ReplyBody::Done),
        Ok(Ok(Err(reason))) => rejected(reason),
        Ok(Err(error)) => ReplyResult::Error {
            message: format!("{error:#}"),
        },
        Err(error) => ReplyResult::Error {
            message: error.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use jg_domain::common::{DecisionId, ItemRef};
    use jg_domain::event::AskKind;
    use jg_domain::snapshot::{LogCursor, LogRef, OpenAsk};
    use jg_domain::task::{Department, Task};
    use time::macros::{date, datetime};

    use super::*;

    const NOW: DateTime = datetime!(2026-12-22 10:00 UTC);

    fn task(id: u32, status: TaskStatus, depends_on: &[ItemRef]) -> Entry<Task> {
        Entry {
            path: jg_domain::common::RelPath::new(format!(".jamgoblin/tasks/{id:04}-t.md")),
            parsed: Ok(Task {
                id: TaskId(id),
                title: "T".into(),
                status,
                department: Department::Code,
                milestone: "M".into(),
                depends_on: depends_on.to_vec(),
                reviews: Vec::new(),
                thing: None,
                note: None,
                created: date!(2026 - 12 - 22),
                updated: date!(2026 - 12 - 22),
                body: String::new(),
            }),
        }
    }

    fn worker(run: &str, task: u32, state: RunState) -> RunSummary {
        let run: RunId = run.parse().unwrap();
        RunSummary {
            run: run.clone(),
            task: Some(TaskId(task)),
            department: Department::Code,
            role: Role::Worker,
            model: String::new(),
            state,
            reason: None,
            decision: None,
            until: None,
            outcome: None,
            cost: None,
            started: NOW,
            ended: None,
            ask: None,
            cursor: LogCursor {
                log: LogRef::Run(run),
                lines: 1,
            },
        }
    }

    fn game(tasks: Vec<Entry<Task>>, runs: Vec<RunSummary>) -> ProjectSnapshot {
        let home = tempfile::tempdir().unwrap();
        let root = crate::new_game::tests::moss_knight(home.path());
        ProjectSnapshot {
            tasks,
            runs,
            ..jg_store::load_project(&root).unwrap()
        }
    }

    fn resume(task: u32, run: &str) -> Job {
        Job::Resume(TaskId(task), run.parse().unwrap())
    }

    #[test]
    fn the_oldest_ready_task_starts() {
        use TaskStatus::{Done, Open};
        let open_question = ItemRef::Decision(DecisionId(1));
        let mut game = game(
            vec![
                task(4, Open, &[]),
                task(1, Done, &[]),
                task(2, Open, &[open_question]),
                task(3, Open, &[ItemRef::Task(TaskId(1))]),
            ],
            Vec::new(),
        );
        assert_eq!(next(&game, NOW), Job::Start(TaskId(3)));
        game.tasks.truncate(3);
        assert_eq!(next(&game, NOW), Job::Start(TaskId(4)));
        game.tasks.remove(0);
        assert_eq!(next(&game, NOW), Job::Nothing);
    }

    #[test]
    fn a_task_that_began_goes_first() {
        use TaskStatus::{Active, Open};
        let tasks = || vec![task(1, Open, &[]), task(2, Active, &[])];
        let with = |run: RunSummary| game(tasks(), vec![run]);
        assert_eq!(next(&game(tasks(), Vec::new()), NOW), Job::Start(TaskId(2)));
        // Cut off by a crash, or paused when the director quit.
        for state in [RunState::Working, RunState::Paused] {
            let game = with(worker("r-1", 2, state));
            assert_eq!(next(&game, NOW), resume(2, "r-1"));
        }
        // It waits for the director, so the next task starts.
        let mut stopped = worker("r-1", 2, RunState::Paused);
        stopped.outcome = Some(Outcome::Cancelled);
        let mut asks = worker("r-1", 2, RunState::Paused);
        asks.ask = Some(OpenAsk {
            ask: "a1".into(),
            kind: AskKind::WriteAccess,
            summary: String::new(),
            paths: Vec::new(),
            at: NOW,
        });
        for run in [stopped, asks, worker("r-1", 2, RunState::Failed)] {
            assert_eq!(next(&with(run), NOW), Job::Start(TaskId(1)));
        }
        // A limit holds for every task.
        let mut limited = worker("r-1", 2, RunState::Paused);
        limited.until = Some(datetime!(2026-12-22 12:00 UTC));
        let game = with(limited);
        assert_eq!(next(&game, NOW), Job::Wait(datetime!(2026-12-22 12:00 UTC)));
        assert_eq!(
            next(&game, datetime!(2026-12-22 12:01 UTC)),
            resume(2, "r-1")
        );
    }

    #[test]
    fn a_decided_question_resumes_the_run_that_asked() {
        let tasks = vec![task(1, TaskStatus::Open, &[])];
        let game = game(tasks, vec![worker("r-1", 1, RunState::Waiting)]);
        assert_eq!(next(&game, NOW), resume(1, "r-1"));
    }
}
