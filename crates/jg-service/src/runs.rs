//! What a run log says about its run. A run can stop at any line, also in a crash, and goes on
//! from what its log says.

use std::path::PathBuf;

use anyhow::{Context as _, Result};
use jg_domain::common::{DateTime, DecisionId, Entry, RelPath, RunId, TaskId};
use jg_domain::event::{AskAnswer, AskKind, Event, EventLine, Outcome, Role};
use jg_domain::snapshot::{LogRef, ProjectSnapshot, RunSummary};
use time::OffsetDateTime;

use crate::projects::LoadedProject;
use crate::recorder::{Recorder, Sinks};
use crate::{Service, tokens};

/// The tool name and the call ids of the service's own check in a run log.
pub const CHECK: &str = "check";
const CHECK_CALL: &str = "check-";
/// The same for the second opinion.
pub const REVIEW: &str = "review";
pub const REVIEW_CALL: &str = "review-1";

pub fn check_call(number: usize) -> String {
    format!("{CHECK_CALL}{number}")
}

pub fn now() -> DateTime {
    OffsetDateTime::now_utc()
        .replace_nanosecond(0)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
}

pub fn new_id(prefix: &str) -> Result<RunId> {
    format!("{prefix}-{}", &tokens::random()?[..12])
        .parse()
        .map_err(anyhow::Error::msg)
}

fn sinks(service: &Service, project: &LoadedProject) -> Sinks {
    Sinks {
        project: project.id.clone(),
        secrets: std::sync::Arc::clone(&service.secrets),
        events: project.events.clone(),
        own_writes: project.own_writes.clone(),
    }
}

/// The recorder of a new run.
pub fn record(
    service: &Service,
    project: &LoadedProject,
    run: RunId,
    chat: bool,
) -> Result<Recorder> {
    let sinks = sinks(service, project);
    Ok(Recorder::new(&project.root, run, chat, now(), sinks)?)
}

/// The recorder of a run that goes on, and its lines so far.
pub fn reopen(
    service: &Service,
    project: &LoadedProject,
    summary: &RunSummary,
) -> Result<(Recorder, Vec<EventLine>)> {
    let log = &summary.cursor.log;
    let path: PathBuf =
        jg_store::log_path(&project.root, log).context("the log of the run is gone")?;
    let mut lines = jg_store::read_lines(&path, 0, u32::MAX)?;
    lines.retain(|line| line.run == summary.run);
    let last = lines.iter().map(|line| line.seq).max().unwrap_or(0);
    let recorder = Recorder::reopen(
        path,
        log.clone(),
        summary.run.clone(),
        last,
        sinks(service, project),
    );
    Ok((recorder, lines))
}

/// The newest worker run of a task.
pub fn latest(snapshot: &ProjectSnapshot, task: TaskId) -> Option<&RunSummary> {
    snapshot
        .runs
        .iter()
        .filter(|run| run.role == Role::Worker && run.task == Some(task))
        .filter(|run| matches!(run.cursor.log, LogRef::Run(_)))
        .max_by_key(|run| run.started)
}

/// What a run does next.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Next {
    /// The agent starts, or goes on with, its task.
    Work,
    /// The agent gets this first.
    Tell(String),
    /// The agent's question was decided.
    Decided(DecisionId),
    /// The agent closed the task: the service checks the work.
    Check,
    /// The check passed: another agent looks at the work.
    Review,
}

/// The state of a run, from its log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Past {
    /// The agent tool that has the session.
    pub runtime: String,
    /// The vendor's session.
    pub session: Option<String>,
    pub next: Next,
    /// How many checks the run has had, and how many of them failed since the director last
    /// looked at it.
    pub checks: usize,
    pub failures: usize,
    /// The work had its second opinion. It gets only one.
    pub reviewed: bool,
    /// The paths outside the work folder that the director allowed.
    pub allowed: Vec<RelPath>,
    /// The answers to the questions of the merge.
    pub answers: Vec<(String, AskAnswer)>,
}

impl Past {
    pub fn new(lines: &[EventLine]) -> Self {
        let mut past = Self {
            runtime: String::new(),
            session: None,
            next: Next::Work,
            checks: 0,
            failures: 0,
            reviewed: false,
            allowed: Vec::new(),
            answers: Vec::new(),
        };
        let mut open = None;
        for line in lines {
            past.apply(&line.event, &mut open);
        }
        past
    }

    fn apply<'a>(&mut self, event: &'a Event, open: &mut Option<(AskKind, &'a [RelPath])>) {
        match event {
            Event::RunStarted {
                session, runtime, ..
            } => {
                self.runtime.clone_from(runtime);
                self.session.clone_from(session);
                self.next = Next::Work;
            }
            Event::ToolCall { call_id, .. } if call_id.starts_with(CHECK_CALL) => {
                self.checks += 1;
                self.next = Next::Check;
            }
            Event::ToolResult {
                call_id,
                ok: false,
                summary,
                ..
            } if call_id.starts_with(CHECK_CALL) => {
                self.failures += 1;
                self.next = Next::Tell(summary.clone());
            }
            Event::ToolCall { call_id, .. } if call_id == REVIEW_CALL => self.next = Next::Review,
            Event::ToolResult {
                call_id,
                ok,
                summary,
                ..
            } if call_id == REVIEW_CALL => {
                self.reviewed = true;
                self.next = if *ok {
                    Next::Check
                } else {
                    Next::Tell(summary.clone())
                };
            }
            Event::Message { .. } | Event::ToolCall { .. } => self.next = Next::Work,
            Event::State {
                decision: Some(decision),
                ..
            } => self.next = Next::Decided(*decision),
            Event::Ask {
                ask_kind, paths, ..
            } => *open = Some((*ask_kind, paths)),
            Event::AskAnswered { ask, answer } => {
                let Some((kind, paths)) = open.take() else {
                    return;
                };
                self.next = self.answered(kind, *answer, paths);
                if kind != AskKind::WriteAccess {
                    self.answers.push((ask.clone(), *answer));
                }
            }
            Event::RunEnded {
                outcome: Outcome::Failed,
                ..
            } => self.failures = 0,
            _ => {}
        }
    }

    fn answered(&mut self, kind: AskKind, answer: AskAnswer, paths: &[RelPath]) -> Next {
        let list = list(paths);
        match (kind, answer) {
            (AskKind::WriteAccess, AskAnswer::AllowOnce) => {
                self.allowed.extend_from_slice(paths);
                Next::Tell(format!(
                    "The director allowed it. You can now write to:\n{list}\nGo on with your task."
                ))
            }
            (AskKind::WriteAccess, AskAnswer::Deny) => Next::Tell(format!(
                "The director did not allow you to write to:\n{list}\nGo on without it. If the \
                 task cannot be done without it, say so in the task and stop."
            )),
            (_, AskAnswer::AllowOnce) => Next::Check,
            (AskKind::NewDependencies, AskAnswer::Deny) => Next::Tell(format!(
                "The director did not allow your changes to:\n{list}\nUndo them, do the task \
                 without them, and call `close_task` again."
            )),
            (AskKind::DeletedFiles, AskAnswer::Deny) => Next::Tell(format!(
                "The director wants to keep these files:\n{list}\nPut them back, and call \
                 `close_task` again. `git show main:<path>` shows what they had."
            )),
        }
    }
}

pub fn list(paths: &[RelPath]) -> String {
    let lines: Vec<String> = paths.iter().map(|path| format!("- {path}")).collect();
    lines.join("\n")
}

/// The decided choice, in the words that a worker gets.
pub fn decided(snapshot: &ProjectSnapshot, id: DecisionId) -> String {
    let decision = snapshot
        .decisions
        .iter()
        .filter_map(Entry::ok)
        .find(|decision| decision.id == id);
    match decision.and_then(|decision| Some((decision, decision.choice.as_ref()?))) {
        Some((decision, choice)) => {
            let what = decision
                .options
                .iter()
                .find(|option| option.label == *choice)
                .map_or("", |option| option.description.as_str());
            format!(
                "The director decided \"{}\": {choice}. {what}\nGo on with your task.",
                decision.title
            )
        }
        None => "Go on with your task.".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use jg_domain::event::StateKind;
    use time::macros::datetime;

    use super::*;

    fn past(events: &[Event]) -> Past {
        let lines: Vec<EventLine> = events
            .iter()
            .map(|event| EventLine {
                v: 0,
                ts: datetime!(2026-12-22 10:00 UTC),
                run: "r-1".parse().unwrap(),
                seq: 1,
                event: event.clone(),
            })
            .collect();
        Past::new(&lines)
    }

    fn started() -> Event {
        Event::RunStarted {
            task: Some(TaskId(1)),
            role: Role::Worker,
            runtime: "claude-code".into(),
            runtime_version: "2".into(),
            model: "m".into(),
            effort: None,
            session: Some("s-1".into()),
            pack: None,
        }
    }

    fn check() -> Event {
        Event::ToolCall {
            tool: CHECK.into(),
            summary: String::new(),
            call_id: check_call(1),
            detail: None,
        }
    }

    fn failed() -> Event {
        Event::ToolResult {
            call_id: check_call(1),
            ok: false,
            summary: "it broke".into(),
            detail: None,
        }
    }

    fn message() -> Event {
        Event::Message {
            role: "agent".into(),
            text: "Fixed".into(),
            note: None,
        }
    }

    fn ask(kind: AskKind, answer: AskAnswer) -> [Event; 2] {
        [
            Event::Ask {
                ask: "a1".into(),
                ask_kind: kind,
                summary: String::new(),
                paths: vec![RelPath::new("/art")],
            },
            Event::AskAnswered {
                ask: "a1".into(),
                answer,
            },
        ]
    }

    #[test]
    fn a_run_goes_on_from_its_log() {
        assert_eq!(past(&[]).next, Next::Work);
        let run = past(&[started(), message()]);
        assert_eq!(run.session.as_deref(), Some("s-1"));
        assert_eq!(run.next, Next::Work);
        // Cut off during the check, before and after the result.
        assert_eq!(past(&[started(), message(), check()]).next, Next::Check);
        let run = past(&[started(), check(), failed()]);
        assert_eq!(run.next, Next::Tell("it broke".into()));
        assert_eq!((run.checks, run.failures), (1, 1));
        // The agent has seen the output.
        let run = past(&[started(), check(), failed(), message()]);
        assert_eq!((run.next, run.failures), (Next::Work, 1));
        // After "Needs you", the run has two tries again.
        let ended = Event::RunEnded {
            outcome: Outcome::Failed,
            reason: None,
        };
        assert_eq!(past(&[started(), check(), failed(), ended]).failures, 0);
        let waiting = Event::State {
            state: StateKind::Waiting,
            reason: None,
            decision: Some(DecisionId(4)),
        };
        let run = past(&[started(), message(), waiting]);
        assert_eq!(run.next, Next::Decided(DecisionId(4)));
    }

    #[test]
    fn a_run_goes_on_from_its_second_opinion() {
        let begun = Event::ToolCall {
            tool: REVIEW.into(),
            summary: String::new(),
            call_id: REVIEW_CALL.into(),
            detail: None,
        };
        let said = |ok, summary: &str| Event::ToolResult {
            call_id: REVIEW_CALL.into(),
            ok,
            summary: summary.into(),
            detail: None,
        };
        let run = past(&[started(), check(), said(true, "Passed")]);
        assert_eq!((run.next, run.reviewed), (Next::Check, true));
        let run = past(&[started(), check(), begun.clone()]);
        assert_eq!((run.next, run.reviewed), (Next::Review, false));
        let run = past(&[started(), begun, said(false, "It falls")]);
        assert_eq!(
            (run.next, run.reviewed),
            (Next::Tell("It falls".into()), true)
        );
        assert_eq!(run.failures, 0);
    }

    #[test]
    fn an_answer_reaches_the_run() {
        let [write, allow] = ask(AskKind::WriteAccess, AskAnswer::AllowOnce);
        assert_eq!(past(&[started(), write.clone()]).allowed, []);
        let run = past(&[started(), write, allow]);
        assert_eq!(run.allowed, [RelPath::new("/art")]);
        assert!(matches!(&run.next, Next::Tell(text) if text.contains("- /art")));

        let [write, deny] = ask(AskKind::WriteAccess, AskAnswer::Deny);
        let run = past(&[started(), write, deny]);
        assert_eq!(run.allowed, []);
        assert!(matches!(&run.next, Next::Tell(text) if text.contains("did not allow")));

        let [new, allow] = ask(AskKind::NewDependencies, AskAnswer::AllowOnce);
        let run = past(&[started(), check(), new, allow]);
        assert_eq!(run.next, Next::Check);
        assert_eq!(run.answers, [("a1".to_owned(), AskAnswer::AllowOnce)]);
    }
}
