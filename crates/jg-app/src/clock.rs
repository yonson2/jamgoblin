//! The animation clock. Every animated view takes its frame from here, never from its own timer.

use std::time::Instant;

use time::UtcOffset;

#[derive(Clone, Copy, Debug)]
pub struct AnimationClock {
    start: Instant,
    pinned: Option<u64>,
    /// Where times are shown: UTC while pinned, else the local offset found at start.
    offset: UtcOffset,
}

impl AnimationClock {
    pub fn running(local: UtcOffset) -> Self {
        Self {
            start: Instant::now(),
            pinned: None,
            offset: local,
        }
    }

    pub fn pinned(ms: u64) -> Self {
        Self {
            start: Instant::now(),
            pinned: Some(ms),
            offset: UtcOffset::UTC,
        }
    }

    pub fn ms(&self) -> u64 {
        self.pinned
            .unwrap_or_else(|| u64::try_from(self.start.elapsed().as_millis()).unwrap_or(u64::MAX))
    }

    pub fn is_pinned(&self) -> bool {
        self.pinned.is_some()
    }

    pub fn offset(&self) -> UtcOffset {
        self.offset
    }
}
