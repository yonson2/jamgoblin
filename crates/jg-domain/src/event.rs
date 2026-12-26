//! The event log: one JSON object per line.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use time::format_description::well_known::Rfc3339;

use crate::SCHEMA_VERSION;
use crate::check::CheckFailure;
use crate::common::{Cost, DateTime, DecisionId, RelPath, RunId, TaskId};
use crate::note::Note;

word_enum!(Role {
    Worker = "worker",
    Reviewer = "reviewer",
    Producer = "producer",
});

word_enum!(StateKind {
    Working = "working",
    Waiting = "waiting",
    Paused = "paused",
    Done = "done",
    Failed = "failed",
});

// `write_access` pauses a run. The other two hold a finished task's merge.
word_enum!(AskKind {
    WriteAccess = "write_access",
    NewDependencies = "new_dependencies",
    DeletedFiles = "deleted_files",
});

word_enum!(AskAnswer {
    AllowOnce = "allow_once",
    Deny = "deny",
});

word_enum!(Outcome {
    Done = "done",
    Failed = "failed",
    Cancelled = "cancelled",
    Paused = "paused",
});

/// The kinds and fields of the table "The event log" in the design, in that order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    RunStarted {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        task: Option<TaskId>,
        role: Role,
        runtime: String,
        runtime_version: String,
        model: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        effort: Option<String>,
        /// The vendor's session or thread id, so a paused run can resume.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<String>,
        /// The version of the process pack: the rules that the agent got.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pack: Option<String>,
    },
    TextDelta {
        text: String,
    },
    Message {
        role: String,
        text: String,
        /// What the director points at in the game.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        note: Option<Note>,
    },
    ToolCall {
        tool: String,
        summary: String,
        call_id: String,
        /// The whole command or change, when it says more than `summary`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
    ToolResult {
        call_id: String,
        ok: bool,
        summary: String,
        /// The whole answer, when it says more than `summary`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
    Usage {
        input_tokens: u64,
        output_tokens: u64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cost: Option<Cost>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        plan_window: Option<String>,
    },
    State {
        state: StateKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        decision: Option<DecisionId>,
    },
    RateLimited {
        #[serde(
            default,
            skip_serializing_if = "Option::is_none",
            with = "time::serde::rfc3339::option"
        )]
        until: Option<DateTime>,
        source: String,
    },
    /// The run pauses until the director answers.
    Ask {
        ask: String,
        ask_kind: AskKind,
        summary: String,
        paths: Vec<RelPath>,
    },
    AskAnswered {
        ask: String,
        answer: AskAnswer,
    },
    RunEnded {
        outcome: Outcome,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reason: Option<String>,
    },
    Unknown {
        raw: String,
    },
}

const KNOWN_KINDS: &[&str] = &[
    "run_started",
    "text_delta",
    "message",
    "tool_call",
    "tool_result",
    "usage",
    "state",
    "rate_limited",
    "ask",
    "ask_answered",
    "run_ended",
    "unknown",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventLine {
    pub v: u32,
    #[serde(with = "time::serde::rfc3339")]
    pub ts: DateTime,
    pub run: RunId,
    pub seq: u64,
    #[serde(flatten)]
    pub event: Event,
}

/// Parses one log line. A newer `v` or an unknown `kind` gives `Event::Unknown` with the whole line.
pub fn parse_line(path: &RelPath, line_no: u32, text: &str) -> Result<EventLine, CheckFailure> {
    let fail = |problem: String| CheckFailure::new(path, Some(line_no), problem);
    let value: Value = serde_json::from_str(text)
        .map_err(|error| fail(format!("the line is not valid JSON: {error}")))?;
    let field = |name: &str| {
        value
            .get(name)
            .ok_or_else(|| fail(format!("the line has no \"{name}\"")))
    };
    let v = field("v")?
        .as_u64()
        .and_then(|v| u32::try_from(v).ok())
        .ok_or_else(|| fail("\"v\" is not a version number".into()))?;
    let ts = field("ts")?
        .as_str()
        .and_then(|ts| DateTime::parse(ts, &Rfc3339).ok())
        .ok_or_else(|| fail("\"ts\" is not a time like 2026-12-16T10:42:07Z".into()))?;
    let run = field("run")?
        .as_str()
        .ok_or_else(|| fail("\"run\" is not text".into()))?
        .parse()
        .map_err(fail)?;
    let seq = field("seq")?
        .as_u64()
        .ok_or_else(|| fail("\"seq\" is not a number".into()))?;
    let known = value
        .get("kind")
        .and_then(Value::as_str)
        .is_some_and(|kind| KNOWN_KINDS.contains(&kind));
    let event = if v > SCHEMA_VERSION || !known {
        Event::Unknown {
            raw: text.to_owned(),
        }
    } else {
        serde_json::from_value(value)
            .map_err(|error| fail(format!("the event is not valid: {error}")))?
    };
    Ok(EventLine {
        v,
        ts,
        run,
        seq,
        event,
    })
}

/// One line of compact JSON, with no final newline.
pub fn write_line(line: &EventLine) -> String {
    serde_json::to_string(line).unwrap_or_default()
}

/// Live-only events are sent over the protocol but never written to a log.
pub fn is_live_only(event: &Event) -> bool {
    matches!(event, Event::TextDelta { .. })
}

/// Splits a message into pieces of at most `piece_chars` characters, for replay.
pub fn split_message(text: &str, piece_chars: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    chars
        .chunks(piece_chars.max(1))
        .map(|piece| piece.iter().collect())
        .collect()
}
