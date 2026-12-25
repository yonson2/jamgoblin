//! A take: one run of a game that can be played again.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    Down,
    Move,
    Up,
    /// The mouse moves with no button down.
    Hover,
}

/// A touch comes before the step after `at`: with `at = 0`, before the first step of the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Touch {
    pub at: u32,
    pub phase: Phase,
    pub x: u32,
    pub y: u32,
}

/// A key goes down or up, by its name in the `KeyCode` of Bevy. `at` is as for a touch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Press {
    pub at: u32,
    pub key: String,
    pub down: bool,
}

/// A seed, plus every touch and every key with its step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Take {
    pub seed: u64,
    pub size: (u32, u32),
    pub steps: u32,
    pub touches: Vec<Touch>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keys: Vec<Press>,
}

impl Take {
    pub fn new(seed: u64, size: (u32, u32)) -> Self {
        Self {
            seed,
            size,
            steps: 0,
            touches: Vec::new(),
            keys: Vec::new(),
        }
    }

    /// The finger is on the picture after the last touch.
    fn is_down(&self) -> bool {
        let mut touches = self.touches.iter().rev();
        touches
            .find(|touch| touch.phase != Phase::Hover)
            .is_some_and(|last| last.phase != Phase::Up)
    }

    /// Adds a touch before the next step. A finger that was down before the run began does not
    /// count: a replay does not have it.
    pub fn touch(&mut self, phase: Phase, x: u32, y: u32) {
        if matches!(phase, Phase::Down | Phase::Hover) || self.is_down() {
            self.touches.push(Touch {
                at: self.steps,
                phase,
                x,
                y,
            });
        }
    }

    /// Adds a key before the next step. As for a finger, a key that was down before the run began
    /// does not count.
    pub fn key(&mut self, key: &str, down: bool) {
        let is_down = self.keys.iter().rev().find(|press| press.key == key);
        if is_down.is_some_and(|press| press.down) != down {
            self.keys.push(Press {
                at: self.steps,
                key: key.to_owned(),
                down,
            });
        }
    }

    /// The take up to one of its steps.
    #[must_use]
    pub fn until(mut self, steps: u32) -> Self {
        self.steps = self.steps.min(steps);
        self.touches.retain(|touch| touch.at < steps);
        self.keys.retain(|press| press.at < steps);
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
        take.touch(Phase::Hover, 3, 3);
        take.touch(Phase::Up, 3, 3);
        take.touch(Phase::Up, 3, 3);
        let at: Vec<u32> = take.touches.iter().map(|touch| touch.at).collect();
        assert_eq!(at, [5, 6, 6]);
        take.steps = 10;
        let start = take.clone().until(6);
        assert_eq!((start.steps, start.touches.len()), (6, 1));
        assert_eq!(take.clone().until(99), take);
    }

    #[test]
    fn a_take_keeps_its_keys_and_an_old_one_has_none() {
        let mut take = Take::new(1, (1920, 1080));
        take.key("Space", false);
        take.key("ArrowLeft", true);
        take.steps = 4;
        take.key("ArrowLeft", true);
        take.key("ArrowLeft", false);
        let at: Vec<_> = take.keys.iter().map(|k| (k.at, k.down)).collect();
        assert_eq!(at, [(0, true), (4, false)]);
        take.steps = 9;
        assert_eq!(take.clone().until(4).keys.len(), 1);
        let json = serde_json::to_string(&take).unwrap();
        assert_eq!(serde_json::from_str::<Take>(&json).unwrap(), take);
        let old = r#"{"seed":1,"size":[780,1688],"steps":2,"touches":[]}"#;
        assert_eq!(serde_json::from_str::<Take>(old).unwrap().keys, []);
    }
}
