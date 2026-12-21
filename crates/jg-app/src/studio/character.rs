//! Which loop and frame a character shows. A state change waits for the current loop to end,
//! so no loop is cut in the middle, except with a pinned clock or "Reduce motion".
//! Some loops are blink cycles: about one loop in 4, at varied gaps of 3 to 5 loops, offset by
//! the character's seed so the characters do not blink together.

use crate::models::project::CharacterState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Character {
    pub shown: CharacterState,
    last_tick: Option<u64>,
    seed: u64,
}

/// Blink cycles in each run of 12 loops: gaps of 4, 5 and 3.
const BLINKS: [u64; 3] = [0, 4, 9];

/// One frame to draw: the loop's state and the frame index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shown {
    pub state: CharacterState,
    pub frame: u32,
    /// This loop is a blink cycle: frames with a blink version show it.
    pub blink: bool,
}

impl Character {
    pub fn new(state: CharacterState, seed: u64) -> Self {
        Self {
            shown: state,
            last_tick: None,
            seed,
        }
    }

    /// Moves to `desired` when allowed, and returns the frame to draw at `ms`.
    /// `frames_of` gives the frame count and fps of a state's loop. `immediate` is true with a
    /// pinned clock; `still` is "Reduce motion", which shows frame 0 and switches at once.
    pub fn step(
        &mut self,
        desired: CharacterState,
        ms: u64,
        frames_of: impl Fn(CharacterState) -> (u32, u32),
        immediate: bool,
        still: bool,
    ) -> Shown {
        let (frames, fps) = frames_of(self.shown);
        let tick = ms * u64::from(fps) / 1000 + self.seed;
        if desired != self.shown {
            let frames = u64::from(frames.max(1));
            // A new loop started since the last frame drawn.
            let loop_ended = self
                .last_tick
                .is_some_and(|last| tick / frames != last / frames);
            if immediate || still || loop_ended || self.last_tick.is_none() {
                self.shown = desired;
            }
        }
        self.last_tick = Some(tick);
        if still {
            return Shown {
                state: self.shown,
                frame: 0,
                blink: false,
            };
        }
        let (frames, fps) = frames_of(self.shown);
        let tick = ms * u64::from(fps) / 1000 + self.seed;
        let frames = u64::from(frames.max(1));
        Shown {
            state: self.shown,
            frame: u32::try_from(tick % frames).unwrap_or(0),
            blink: BLINKS.contains(&((tick / frames + self.seed) % 12)),
        }
    }
}
