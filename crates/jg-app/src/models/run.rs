//! One run: its summary, kept current by run events.

use jg_protocol::jg_domain::event::EventLine;
use jg_protocol::jg_domain::snapshot::{LogRef, RunSummary};

#[derive(Clone, Debug, PartialEq)]
pub struct RunModel {
    pub summary: RunSummary,
}

impl RunModel {
    /// For a run event that names a run the snapshot does not hold.
    pub fn from_first_line(log: LogRef, line: &EventLine) -> Self {
        Self {
            summary: RunSummary::start(log, line),
        }
    }

    /// Applies a run event. A line before the cursor is dropped, and a piece of text (no index)
    /// changes nothing. Returns true when the summary changed.
    pub fn apply(&mut self, index: Option<u32>, line: &EventLine) -> bool {
        let Some(index) = index.filter(|index| *index >= self.summary.cursor.lines) else {
            return false;
        };
        let before = self.summary.clone();
        self.summary.apply(line);
        self.summary.cursor.lines = index + 1;
        before.state != self.summary.state
            || before.task != self.summary.task
            || before.role != self.summary.role
    }
}
