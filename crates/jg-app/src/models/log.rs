//! One conversation behind the scenes: the whole log of a goblin's work, or of a day with Pec.

use std::collections::HashSet;

use jg_protocol::jg_domain::common::{DateTime, RunId};
use jg_protocol::jg_domain::event::{AskAnswer, Event, EventLine, Outcome, StateKind};
use jg_protocol::jg_domain::snapshot::LogRef;
use time::UtcOffset;

use super::project::clock_time;
use crate::words;

#[derive(Clone, Debug, PartialEq)]
pub struct OpenLog {
    pub log: LogRef,
    lines: Vec<EventLine>,
    /// False until `ReadLog` gave the lines, and after the connection was lost.
    pub loaded: bool,
    /// What the goblin says now, as it comes.
    pub streaming: String,
}

/// One thing in the conversation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Said {
        by_director: bool,
        text: String,
        at: DateTime,
    },
    Did(Did),
    /// Something about the work itself: it stopped, it goes on, it is done.
    Mark {
        text: String,
        at: DateTime,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Did {
    pub call: String,
    pub tool: String,
    pub summary: String,
    pub detail: Option<String>,
    pub at: DateTime,
    /// If it worked, and what came back.
    pub answer: Option<(bool, String)>,
}

impl OpenLog {
    pub fn new(log: LogRef) -> Self {
        Self {
            log,
            lines: Vec::new(),
            loaded: false,
            streaming: String::new(),
        }
    }

    /// The lines of the file. Live lines that came first stay after them.
    pub fn set_lines(&mut self, mut lines: Vec<EventLine>) {
        let known: HashSet<(RunId, u64)> = lines.iter().map(key).collect();
        let live = self.lines.drain(..);
        lines.extend(live.filter(|line| !known.contains(&key(line))));
        self.lines = lines;
        self.loaded = true;
    }

    /// A live line. A piece of text has no index.
    pub fn apply(&mut self, index: Option<u32>, line: &EventLine) {
        if index.is_none() {
            if let Event::TextDelta { text } = &line.event {
                self.streaming.push_str(text);
            }
            return;
        }
        if matches!(line.event, Event::Message { .. } | Event::RunEnded { .. }) {
            self.streaming.clear();
        }
        if !self.lines.iter().rev().any(|known| key(known) == key(line)) {
            self.lines.push(line.clone());
        }
    }

    pub fn steps(&self, offset: UtcOffset) -> Vec<Step> {
        let is_chat = matches!(self.log, LogRef::Chat(_));
        let mut steps: Vec<Step> = Vec::new();
        for line in &self.lines {
            let at = line.ts;
            let mark = |text: String| Some(Step::Mark { text, at });
            let step = match &line.event {
                Event::Message { role, text, .. } => Some(Step::Said {
                    by_director: role == "director",
                    text: text.clone(),
                    at,
                }),
                Event::ToolCall {
                    tool,
                    summary,
                    call_id,
                    detail,
                } => Some(Step::Did(Did {
                    call: call_id.clone(),
                    tool: tool.clone(),
                    summary: summary.clone(),
                    detail: detail.clone(),
                    at,
                    answer: None,
                })),
                Event::ToolResult {
                    call_id,
                    ok,
                    summary,
                    detail,
                } => {
                    let did = steps.iter_mut().rev().find_map(|step| match step {
                        Step::Did(did) if did.call == *call_id => Some(did),
                        _ => None,
                    });
                    if let Some(did) = did {
                        did.answer = Some((*ok, detail.as_ref().unwrap_or(summary).clone()));
                    }
                    None
                }
                Event::RunStarted { .. } if !is_chat && !steps.is_empty() => {
                    mark(words::GOES_ON.to_owned())
                }
                Event::State {
                    state: StateKind::Waiting | StateKind::Paused | StateKind::Failed,
                    reason: Some(reason),
                    ..
                } => mark(reason.clone()),
                Event::RateLimited { until, .. } => mark(until.map_or_else(
                    || words::TOOL_LIMIT.to_owned(),
                    |until| {
                        let until = clock_time(until, offset);
                        format!("{} {} {until}.", words::TOOL_LIMIT, words::START_AGAIN_AT)
                    },
                )),
                Event::Ask { summary, .. } => mark(summary.clone()),
                Event::AskAnswered { answer, .. } => mark(
                    match answer {
                        AskAnswer::AllowOnce => words::YOU_ALLOWED,
                        AskAnswer::Deny => words::YOU_DENIED,
                    }
                    .to_owned(),
                ),
                Event::RunEnded { outcome, reason } => match (outcome, reason) {
                    (_, Some(reason)) => mark(reason.clone()),
                    (Outcome::Done, None) if is_chat => None,
                    (Outcome::Done, None) => mark(words::IS_DONE.to_owned()),
                    (Outcome::Cancelled, None) => mark(words::YOU_STOPPED_IT.to_owned()),
                    (Outcome::Failed, None) => mark(words::DID_NOT_WORK.to_owned()),
                    (Outcome::Paused, None) => None,
                },
                _ => None,
            };
            steps.extend(step);
        }
        steps
    }
}

fn key(line: &EventLine) -> (RunId, u64) {
    (line.run.clone(), line.seq)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(seq: u64, event: Event) -> EventLine {
        EventLine {
            v: 0,
            ts: time::macros::datetime!(2026-12-25 10:00 UTC),
            run: "r-1".parse().unwrap(),
            seq,
            event,
        }
    }

    fn call(seq: u64) -> EventLine {
        let event = Event::ToolCall {
            tool: "Bash".into(),
            summary: "Run the tests".into(),
            call_id: "c1".into(),
            detail: Some("cargo test".into()),
        };
        line(seq, event)
    }

    fn result(seq: u64) -> EventLine {
        let event = Event::ToolResult {
            call_id: "c1".into(),
            ok: false,
            summary: "it broke".into(),
            detail: None,
        };
        line(seq, event)
    }

    #[test]
    fn live_lines_and_the_file_make_one_conversation() {
        let mut open = OpenLog::new(LogRef::Run("r-1".parse().unwrap()));
        open.apply(Some(1), &call(2));
        open.apply(Some(2), &result(3));
        open.set_lines(vec![call(2)]);
        // The connection can send a line again.
        open.apply(Some(2), &result(3));
        let steps = open.steps(UtcOffset::UTC);
        let [Step::Did(did)] = steps.as_slice() else {
            panic!("{steps:?}");
        };
        assert_eq!(did.detail.as_deref(), Some("cargo test"));
        assert_eq!(did.answer, Some((false, "it broke".to_owned())));
    }

    #[test]
    fn words_come_as_the_goblin_says_them() {
        let mut open = OpenLog::new(LogRef::Run("r-1".parse().unwrap()));
        for text in ["Now ", "I test."] {
            open.apply(None, &line(4, Event::TextDelta { text: text.into() }));
        }
        assert_eq!(open.streaming, "Now I test.");
        let said = Event::Message {
            role: "agent".into(),
            text: "Now I test.".into(),
            note: None,
        };
        open.apply(Some(3), &line(4, said));
        assert_eq!(open.streaming, "");
        assert_eq!(open.steps(UtcOffset::UTC).len(), 1);

        // The director stops the goblin in the middle of a sentence.
        open.apply(None, &line(5, Event::TextDelta { text: "And".into() }));
        let stopped = Event::RunEnded {
            outcome: Outcome::Cancelled,
            reason: None,
        };
        open.apply(Some(4), &line(5, stopped));
        assert_eq!(open.streaming, "");
    }
}
