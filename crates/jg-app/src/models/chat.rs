//! The producer chat: the day before, then the newest chat log: the lines loaded with `ReadLog`,
//! then the live chat runs.

use jg_protocol::jg_domain::common::DateTime;
use jg_protocol::jg_domain::event::{Event, EventLine};
use jg_protocol::jg_domain::note::Note;
use jg_protocol::jg_domain::snapshot::LogCursor;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatMessage {
    /// `director` (the person) or `agent` (the producer).
    pub role: String,
    pub text: String,
    pub at: DateTime,
    /// What the director points at.
    pub note: Option<Note>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChatModel {
    pub cursor: LogCursor,
    /// The lines before this index are history, read with `ReadLog`.
    pub history_end: u32,
    pub loaded: bool,
    /// What was said on the days before this log.
    pub before: Vec<ChatMessage>,
    pub messages: Vec<ChatMessage>,
    /// The producer's reply as it streams.
    pub streaming: String,
}

impl ChatModel {
    pub fn new(cursor: LogCursor) -> Self {
        Self {
            history_end: cursor.lines,
            loaded: cursor.lines == 0,
            cursor,
            before: Vec::new(),
            messages: Vec::new(),
            streaming: String::new(),
        }
    }

    /// A new day starts a new log. The talk goes on.
    pub fn next(before: Option<Self>, cursor: LogCursor) -> Self {
        let mut chat = Self::new(cursor);
        if let Some(mut old) = before {
            if old.cursor.log != chat.cursor.log {
                old.before.append(&mut old.messages);
            }
            chat.before = old.before;
        }
        chat
    }

    /// Everything that was said, the oldest first.
    pub fn said(&self) -> impl DoubleEndedIterator<Item = &ChatMessage> + Clone {
        self.before.iter().chain(&self.messages)
    }

    /// The messages of an earlier log, from `ReadLog`.
    pub fn set_before(&mut self, lines: &[EventLine]) {
        self.before = lines.iter().filter_map(message).collect();
    }

    /// The lines before the cursor, from `ReadLog`. Live messages that came first stay after them.
    pub fn set_history(&mut self, lines: &[EventLine]) {
        let mut messages: Vec<ChatMessage> = lines.iter().filter_map(message).collect();
        messages.append(&mut self.messages);
        self.messages = messages;
        self.loaded = true;
    }

    pub fn apply(&mut self, index: Option<u32>, line: &EventLine) {
        let Some(index) = index else {
            if let Event::TextDelta { text } = &line.event {
                self.streaming.push_str(text);
            }
            return;
        };
        if index < self.cursor.lines {
            return;
        }
        self.cursor.lines = index + 1;
        if let Some(message) = message(line) {
            self.streaming.clear();
            self.messages.push(message);
        }
    }
}

fn message(line: &EventLine) -> Option<ChatMessage> {
    match &line.event {
        Event::Message { role, text, note } => Some(ChatMessage {
            role: role.clone(),
            text: text.clone(),
            at: line.ts,
            note: note.clone(),
        }),
        _ => None,
    }
}
