//! A take: one run of a game that can be played again.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Down,
    Move,
    Up,
}

/// A touch comes before the step after `at`: with `at = 0`, before the first step of the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Touch {
    pub at: u32,
    pub phase: Phase,
    pub x: u32,
    pub y: u32,
}

/// A seed, plus every touch with its step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Take {
    pub seed: u64,
    pub size: (u32, u32),
    pub steps: u32,
    pub touches: Vec<Touch>,
}

impl Take {
    pub fn new(seed: u64, size: (u32, u32)) -> Self {
        Self {
            seed,
            size,
            steps: 0,
            touches: Vec::new(),
        }
    }

    /// The finger is on the picture after the last touch.
    fn is_down(&self) -> bool {
        self.touches
            .last()
            .is_some_and(|last| last.phase != Phase::Up)
    }

    /// Adds a touch before the next step. A finger that was down before the run began does not
    /// count: a replay does not have it.
    pub fn touch(&mut self, phase: Phase, x: u32, y: u32) {
        if phase == Phase::Down || self.is_down() {
            self.touches.push(Touch {
                at: self.steps,
                phase,
                x,
                y,
            });
        }
    }

    /// The take up to one of its steps.
    #[must_use]
    pub fn until(mut self, steps: u32) -> Self {
        self.steps = self.steps.min(steps);
        self.touches.retain(|touch| touch.at < steps);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_take_leaves_out_a_finger_from_before_the_run() {
        let mut take = Take::new(1, (390, 844));
        take.touch(Phase::Move, 1, 1);
        take.touch(Phase::Up, 1, 1);
        assert_eq!(take.touches, []);
        take.steps = 5;
        take.touch(Phase::Down, 2, 2);
        take.steps = 6;
        take.touch(Phase::Up, 3, 3);
        take.touch(Phase::Up, 3, 3);
        let at: Vec<u32> = take.touches.iter().map(|touch| touch.at).collect();
        assert_eq!(at, [5, 6]);
        take.steps = 10;
        let start = take.clone().until(6);
        assert_eq!((start.steps, start.touches.len()), (6, 1));
        assert_eq!(take.clone().until(99), take);
    }
}
