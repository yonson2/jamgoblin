//! Which loop and frame a character shows. A state change waits for the current loop to end,
//! so no loop is cut in the middle, except with a pinned clock or "Reduce motion".
//! Some loops are blink cycles: about one loop in 4, at varied gaps of 3 to 5 loops, offset by
//! the character's seed so the characters do not blink together.

use super::sprites::{CharacterSpec, LoopSpec};
use crate::models::project::CharacterState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Character {
    pub shown: CharacterState,
    last_tick: Option<u64>,
    // Last sample time and progress towards the station in thousandths of a frame.
    walk: Option<(u64, u64)>,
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
            walk: None,
            seed,
        }
    }

    pub(super) fn settled(&self, state: CharacterState) -> bool {
        self.shown == state && self.walk.is_none()
    }

    /// Follow the baked foot positions in either direction. A change mid-step
    /// reverses the route at the current foot position.
    pub fn sample<'a>(
        &mut self,
        spec: &'a CharacterSpec,
        desired: CharacterState,
        ms: u64,
        pinned: bool,
        still: bool,
    ) -> Option<(&'a LoopSpec, usize, [f32; 2])> {
        let first = self.last_tick.is_none();
        let working = CharacterState::Working;
        let was_working = self.shown == working;
        let shown = self.step(
            desired,
            ms,
            |state| spec.loop_spec(state).map_or((1, 1), |s| (s.frames, s.fps)),
            pinned || self.walk.is_some(),
            still,
        );
        if !first
            && !pinned
            && !still
            && let Some(walk) = spec.loops.iter().find(|s| s.state == "walk")
            && (self.walk.is_some() || was_working != (shown.state == working))
        {
            let end = u64::from(walk.frames) * 1000;
            let (last, progress) = self.walk.unwrap_or((ms, if was_working { end } else { 0 }));
            let delta = ms.saturating_sub(last) * u64::from(walk.fps);
            let progress = if shown.state == working {
                progress.saturating_add(delta)
            } else {
                progress.saturating_sub(delta)
            };
            if (shown.state == working && progress < end)
                || (shown.state != working && progress > 0)
            {
                self.walk = Some((ms, progress));
                let index = usize::try_from((progress.min(end - 1)) / 1000).ok()?;
                return Some((walk, index, *walk.path.get(index)?));
            }
        }
        self.walk = None;
        let animation = spec.loop_spec(shown.state)?;
        Some((
            animation,
            animation.index(shown.frame, shown.blink),
            animation.anchor.unwrap_or(spec.anchor),
        ))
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

#[cfg(test)]
mod tests {
    use super::Character;
    use crate::models::project::CharacterState::{Idle, Waiting, Working};
    use crate::studio::sprites::Manifest;

    #[test]
    fn walk_reverses_in_place_and_stops_for_reduced_motion() {
        let manifest = Manifest::load();
        let art = manifest.character("art").unwrap();
        let mut actor = Character::new(Idle, 0);
        let mut frame = |state, ms, still| {
            let (clip, index, _) = actor.sample(art, state, ms, false, still).unwrap();
            (clip.state.as_str(), index)
        };
        assert_eq!(frame(Idle, 0, false).0, "idle");
        assert_eq!(frame(Working, 500, false).0, "idle");
        assert_eq!(frame(Working, 1000, false), ("walk", 0));
        assert_eq!(frame(Working, 1500, false), ("walk", 6));
        assert_eq!(frame(Waiting, 1500, false), ("walk", 6));
        assert_eq!(frame(Waiting, 1750, false), ("walk", 3));
        assert_eq!(frame(Waiting, 2000, false).0, "waiting");
        assert_eq!(frame(Working, 3000, false), ("walk", 0));
        assert_eq!(frame(Working, 3300, true), ("working", 0));
        assert_eq!(frame(Working, 3400, false).0, "working");
    }

    #[test]
    fn opening_and_pinned_shots_skip_the_walk() {
        let manifest = Manifest::load();
        let qa = manifest.character("qa").unwrap();
        let mut actor = Character::new(Idle, 0);
        let mut sample = |state, ms, pin| {
            actor
                .sample(qa, state, ms, pin, false)
                .unwrap()
                .0
                .state
                .as_str()
        };
        assert_eq!(sample(Working, 0, false), "working");
        assert_eq!(sample(Idle, 1000, false), "walk");
        assert_eq!(sample(Idle, 2300, false), "idle");
        assert_eq!(sample(Working, 3000, false), "walk");
        assert_eq!(sample(Working, 4300, false), "working");
        assert_eq!(sample(Idle, 4320, true), "idle");
    }
}
