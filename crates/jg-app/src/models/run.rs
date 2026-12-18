//! One run: its summary, kept current by run events, and its text.

use std::fmt::Write as _;

use jg_protocol::jg_domain::event::{Event, EventLine};
use jg_protocol::jg_domain::snapshot::{LogRef, RunSummary};

use crate::words;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Message { role: String, text: String },
    Tool { tool: String, summary: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunModel {
    pub summary: RunSummary,
    /// The lines before this index are history, read with `ReadLog`.
    pub history_end: u32,
    /// The lines before the snapshot's cursor, once loaded with `ReadLog`.
    pub history: Option<Vec<Said>>,
    /// What arrived as run events.
    pub live: Vec<Said>,
    /// The `text_delta`s since the last message.
    pub streaming: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
}

impl RunModel {
    pub fn from_summary(summary: RunSummary) -> Self {
        Self {
            history_end: summary.cursor.lines,
            history: (summary.cursor.lines == 0).then(Vec::new),
            summary,
            live: Vec::new(),
            streaming: String::new(),
            input_tokens: 0,
            output_tokens: 0,
        }
    }

    /// For a run event that names a run the snapshot does not hold.
    pub fn from_first_line(log: LogRef, line: &EventLine) -> Self {
        Self::from_summary(RunSummary::start(log, line))
    }

    /// Applies a run event. A line before the cursor is dropped; a `text_delta` (no index) never is.
    /// Returns true when the summary changed.
    pub fn apply(&mut self, index: Option<u32>, line: &EventLine) -> bool {
        let Some(index) = index else {
            if let Event::TextDelta { text } = &line.event {
                self.streaming.push_str(text);
            }
            return false;
        };
        if index < self.summary.cursor.lines {
            return false;
        }
        let before = self.summary.clone();
        self.summary.apply(line);
        self.summary.cursor.lines = index + 1;
        self.live.extend(said(line));
        match &line.event {
            Event::Message { .. } => self.streaming.clear(),
            Event::Usage {
                input_tokens,
                output_tokens,
                ..
            } => {
                self.input_tokens += input_tokens;
                self.output_tokens += output_tokens;
            }
            _ => {}
        }
        before.state != self.summary.state
            || before.task != self.summary.task
            || before.role != self.summary.role
    }

    /// Sets the lines loaded with `ReadLog` (only this run's lines, before the cursor).
    pub fn set_history(&mut self, lines: &[EventLine]) {
        self.history = Some(
            lines
                .iter()
                .filter(|line| line.run == self.summary.run)
                .filter_map(said)
                .collect(),
        );
    }

    /// Everything said, in order: history, live events, then the text still streaming.
    pub fn transcript(&self) -> impl Iterator<Item = &Said> {
        self.history.iter().flatten().chain(&self.live)
    }

    /// The run's text as Markdown, the streaming text last.
    pub fn markdown(&self) -> String {
        self.markdown_as(None)
    }

    /// As `markdown`, with the agent's messages after "**{agent}:**".
    pub fn markdown_as(&self, agent: Option<&str>) -> String {
        let mut text = String::new();
        let mut tools = false;
        for said in self.transcript() {
            match said {
                Said::Message {
                    role,
                    text: message,
                } => {
                    if tools {
                        text.push_str("\n\n");
                        tools = false;
                    }
                    if role == "director" {
                        let _ = write!(text, "**{}:** ", words::YOU);
                    } else if let Some(agent) = agent {
                        let _ = write!(text, "**{agent}:** ");
                    }
                    text.push_str(message);
                    text.push_str("\n\n");
                }
                Said::Tool { tool, summary } => {
                    // Tool lines stack without a blank line between them.
                    if tools {
                        text.push_str("  \n");
                    }
                    let _ = write!(text, "_{}_", tool_line(tool, summary));
                    tools = true;
                }
            }
        }
        if tools {
            text.push_str("\n\n");
        }
        text.push_str(&self.streaming);
        text
    }
}

/// A tool call in plain words: "Looked at idle-03.png", "Ran godot --headless test".
pub fn tool_line(tool: &str, summary: &str) -> String {
    // A path shows as its file name.
    let name = if summary.contains('/') && !summary.contains(' ') {
        summary.rsplit('/').next().unwrap_or(summary)
    } else {
        summary
    };
    match tool {
        "Read" => format!("{} {name}", words::LOOKED_AT),
        "Write" | "Edit" | "MultiEdit" => format!("{} {name}", words::CHANGED),
        "Bash" => format!("{} {name}", words::RAN),
        _ => format!("{tool}: {name}"),
    }
}

fn said(line: &EventLine) -> Option<Said> {
    match &line.event {
        Event::Message { role, text } => Some(Said::Message {
            role: role.clone(),
            text: text.clone(),
        }),
        Event::ToolCall { tool, summary, .. } => Some(Said::Tool {
            tool: tool.clone(),
            summary: summary.clone(),
        }),
        _ => None,
    }
}
