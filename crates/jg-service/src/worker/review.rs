//! The second opinion: another agent reads the work of a run and plays the game. It has its own
//! log, and can change nothing. It never stops the work: only the check can.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use jg_domain::common::{Entry, RelPath, TaskId};
use jg_domain::event::{Event, Outcome, Role, StateKind};
use jg_domain::review::{Finding, Review, ReviewPoint, Verdict, Weight, write_review};
use jg_domain::snapshot::{ProjectSnapshot, RunState};
use jg_drivers::Session;
use tokio::sync::mpsc;

use super::{LIMIT_REASON, QUIT_REASON, Stop, Worker, load, open};
use crate::agent_socket::AgentSocket;
use crate::recorder::Recorder;
use crate::runs::{self, Next, REVIEW, REVIEW_CALL};
use crate::tools::{Request, Run};

const LIMIT: Duration = Duration::from_mins(10);

/// How the session of a reviewer ended.
enum End {
    /// The findings, and what it did not look at.
    Said(Vec<Finding>, String),
    /// The reason. The work goes on without an opinion.
    Unfinished(String),
    Stopped(Stop),
    /// The subscription is at its limit.
    Limited,
}

impl Worker<'_> {
    /// One second opinion. False when the run stops here.
    pub(super) async fn review(&mut self) -> Result<bool> {
        self.set_working(None)?;
        self.recorder.record(Event::ToolCall {
            tool: REVIEW.to_owned(),
            summary: "Another goblin looks at the work".to_owned(),
            call_id: REVIEW_CALL.to_owned(),
            detail: None,
        })?;
        let snapshot = load(self.project).await?;
        self.close_cut_off(&snapshot)?;
        let commit = self.blocking(|project| open(project)?.1.commit()).await?;
        let mut recorder = runs::record(self.service, self.project, runs::new_id("r")?, false)?;
        let mut agent = (String::new(), String::new());
        let end = match self.listen(&snapshot, &mut recorder, &mut agent).await {
            Ok(end) => end,
            Err(error) => End::Unfinished(format!("{error:#}")),
        };
        if agent.0.is_empty() {
            recorder.record(self.not_started(Role::Reviewer))?;
        }
        recorder.end_turn()?;
        // The run sandbox of Windows does not protect the folder.
        self.blocking(move |project| open(project)?.1.put_back(&commit))
            .await?;

        let (outcome, reason) = match &end {
            End::Said(..) => (Outcome::Done, None),
            End::Unfinished(reason) => (Outcome::Failed, Some(reason.clone())),
            End::Stopped(Stop::Quit) => (Outcome::Paused, Some(QUIT_REASON.to_owned())),
            End::Stopped(Stop::Director) => (Outcome::Cancelled, None),
            End::Limited => (Outcome::Paused, Some(LIMIT_REASON.to_owned())),
        };
        recorder.record(Event::RunEnded { outcome, reason })?;
        let mut said = "It found nothing that must change".to_owned();
        let (verdict, findings, body) = match end {
            End::Stopped(stop) => return self.pause(stop),
            End::Limited => {
                self.state(StateKind::Paused, Some(LIMIT_REASON))?;
                return self.end(Outcome::Paused, None);
            }
            End::Unfinished(reason) => {
                said = format!("It could not finish, and the work goes on: {reason}");
                let body = format!("## Why it did not finish\n\n{reason}\n");
                (Verdict::Unfinished, Vec::new(), body)
            }
            End::Said(findings, not_checked) => {
                let verdict = if findings.is_empty() {
                    Verdict::Pass
                } else {
                    Verdict::Findings
                };
                (
                    verdict,
                    findings,
                    format!("## Not checked\n\n{not_checked}\n"),
                )
            }
        };
        let repair = repair(&findings);
        let (runtime, model) = agent;
        self.write(Review {
            task: self.task,
            point: ReviewPoint::Task,
            reviewer_role: "second-opinion".to_owned(),
            runtime,
            model,
            verdict,
            findings,
            body,
        })
        .await?;
        self.recorder.record(Event::ToolResult {
            call_id: REVIEW_CALL.to_owned(),
            ok: repair.is_none(),
            summary: repair.clone().unwrap_or(said),
            detail: None,
        })?;
        self.past.reviewed = true;
        self.past.next = repair.map_or(Next::Check, Next::Tell);
        Ok(true)
    }

    /// `agent` gets the runtime and the model when the session begins.
    async fn listen(
        &mut self,
        snapshot: &ProjectSnapshot,
        recorder: &mut Recorder,
        agent: &mut (String, String),
    ) -> Result<End> {
        let temp = tempfile::Builder::new().prefix("jg-").tempdir()?;
        let folder = temp.path().canonicalize()?;
        let (sender, mut requests) = mpsc::unbounded_channel();
        let socket = AgentSocket::open(
            &folder.join("s"),
            Run {
                project: Arc::clone(self.project),
                role: Role::Reviewer,
                task: Some(self.task),
                work_folder: None,
                secrets: Arc::clone(&self.service.secrets),
                requests: sender,
            },
        )?;
        let spec = self.spec(snapshot, &Next::Review, folder, &socket)?;
        let mut session = Session::start(&spec)?;
        let late = tokio::time::sleep(LIMIT);
        tokio::pin!(late);
        let mut is_late = false;
        let mut said = None;
        let mut stopped = None;
        let mut ended = (Outcome::Failed, None);
        loop {
            tokio::select! {
                // The review comes before the end of the turn, so it is read first.
                biased;
                Some(request) = requests.recv() => {
                    if let Request::Review { findings, not_checked } = request {
                        said = Some(End::Said(findings, not_checked));
                    }
                }
                stop = self.stopped(), if stopped.is_none() => {
                    stopped = Some(stop);
                    session.stop(Outcome::Paused);
                }
                () = &mut late, if !is_late => {
                    is_late = true;
                    session.stop(Outcome::Failed);
                }
                event = session.next() => match event {
                    None => break,
                    Some(Event::RunEnded { outcome, reason }) => ended = (outcome, reason),
                    Some(event) => {
                        if let Event::RunStarted { runtime, model, .. } = &event {
                            *agent = (runtime.clone(), model.clone());
                        }
                        let event = self.limited(event);
                        if matches!(event, Event::RateLimited { .. }) {
                            // The scheduler reads in the log of the worker how long to wait.
                            self.recorder.record(event.clone())?;
                        }
                        recorder.record(event)?;
                    }
                },
            }
        }
        session.end().await;
        Ok(match (stopped, said, ended) {
            (Some(stop), ..) => End::Stopped(stop),
            (None, Some(said), _) => said,
            (None, None, (Outcome::Paused, _)) => End::Limited,
            (None, None, _) if is_late => {
                End::Unfinished("it took more than 10 minutes".to_owned())
            }
            (None, None, (Outcome::Done, _)) => End::Unfinished("it gave no review".to_owned()),
            (None, None, (_, reason)) => {
                End::Unfinished(reason.unwrap_or_else(|| "the agent tool failed".to_owned()))
            }
        })
    }

    /// The logs of reviewers that a crash cut off. A new one begins from the start.
    fn close_cut_off(&self, snapshot: &ProjectSnapshot) -> Result<()> {
        let cut_off = snapshot.runs.iter().filter(|run| {
            run.role == Role::Reviewer
                && run.task == Some(self.task)
                && run.state == RunState::Working
        });
        for run in cut_off {
            let (mut recorder, _) = runs::reopen(self.service, self.project, run)?;
            recorder.record(Event::RunEnded {
                outcome: Outcome::Cancelled,
                reason: None,
            })?;
        }
        Ok(())
    }

    async fn write(&self, review: Review) -> Result<()> {
        self.blocking(move |project| {
            project
                .write_item(|snapshot| {
                    let path = path(snapshot, review.task);
                    Ok((path, write_review(&review), String::new()))
                })
                .map_err(anyhow::Error::msg)
                .map(drop)
        })
        .await
    }
}

/// The next free number in the folder of the task.
fn path(snapshot: &ProjectSnapshot, task: TaskId) -> RelPath {
    let folder = format!(".jamgoblin/reviews/{task}");
    let number = |entry: &Entry<Review>| {
        let name = entry.path.file_name();
        entry
            .path
            .is_in(&folder)
            .then(|| name.split('-').next()?.parse::<u32>().ok())?
    };
    let last = snapshot.reviews.iter().filter_map(number).max();
    let next = last.unwrap_or(0) + 1;
    RelPath::new(format!("{folder}/{next:02}-second-opinion.md"))
}

/// What the worker gets, when something must be repaired.
fn repair(findings: &[Finding]) -> Option<String> {
    let must = findings.iter().filter(|f| f.weight == Weight::Must);
    let lines: Vec<String> = must
        .map(|finding| format!("- {}", finding.text.replace('\n', "\n  ")))
        .collect();
    (!lines.is_empty()).then(|| {
        format!(
            "Another goblin looked at your work and played the game. It found this:\n\n{}\n\n\
             Repair each problem. If one is not a problem, change nothing for it, and say why with \
             `update_task`. Nobody looks a second time, so see for yourself that it works.",
            lines.join("\n")
        )
    })
}
