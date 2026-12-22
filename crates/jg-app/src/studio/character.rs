//! What a character plays. A character leaves a loop only in a frame that looks like its first one, so no
//! movement is cut, walks between the idle spot and the workstation, and changes between two idle acts.
//! A pinned clock and "Reduce motion" show the loop of the state at once.

use std::sync::Arc;
use std::sync::mpsc::Receiver;

use gpui_kit::{RenderImage, Window};

use super::sprites::{CharacterSpec, LoopSpec, image};
use crate::assets::Studio;
use crate::models::project::CharacterState;

/// A longer time between two frames is a pause of the app, for example a hidden window.
const PAUSE_MS: u64 = 500;
/// Characters start this many frames apart, so they do not breathe together.
const STAGGER: usize = 23;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    Running,
    /// The same picture for the same time.
    Pinned,
    /// "Reduce motion": the first pose.
    Still,
}

/// The frame to show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cue {
    /// The index in `CharacterSpec::loops`.
    pub clip: usize,
    pub frame: usize,
    /// Goes up when a clip starts.
    pub run: u64,
}

#[derive(Debug)]
pub struct Character {
    seed: usize,
    clock: Option<Clock>,
    last_ms: u64,
    /// Milliseconds since the first frame of the playing clip.
    played: u64,
    /// The frame, counted from the start of the clip, where the next clip can start.
    cut: usize,
    /// The state of the last loop, and how many acts it played.
    state: CharacterState,
    acts: usize,
    cue: Cue,
}

impl Character {
    pub fn new(seed: usize) -> Self {
        Self {
            seed,
            clock: None,
            last_ms: 0,
            played: 0,
            cut: 0,
            state: CharacterState::Idle,
            acts: 0,
            cue: Cue::default(),
        }
    }

    pub fn clip<'a>(&self, spec: &'a CharacterSpec) -> &'a LoopSpec {
        &spec.loops[self.cue.clip]
    }

    /// Moves to the time `ms`. A `visit` starts when the character is idle.
    pub fn step(
        &mut self,
        spec: &CharacterSpec,
        state: CharacterState,
        visit: Option<usize>,
        ms: u64,
        clock: Clock,
    ) -> Cue {
        let first = self.clock.replace(clock) != Some(clock);
        let passed = ms.saturating_sub(self.last_ms).min(PAUSE_MS);
        self.last_ms = ms;
        if first || clock != Clock::Running {
            let clip = spec.clip(state.as_str()).unwrap_or(0);
            let animation = &spec.loops[clip];
            let frame = |ms: u64| usize::try_from(ms * animation.fps / 1000).unwrap_or(0);
            let frame = match clock {
                Clock::Still => 0,
                Clock::Pinned => (frame(ms) + self.seed * STAGGER) % animation.frames,
                Clock::Running => self.seed * STAGGER % animation.frames,
            };
            if first || (clip, frame) != (self.cue.clip, self.cue.frame) {
                self.cue = Cue {
                    clip,
                    frame,
                    run: self.cue.run + 1,
                };
            }
            (self.state, self.acts) = (state, 0);
            self.played = (frame as u64 * 1000).div_ceil(animation.fps);
            self.cut = next_cut(animation, frame);
            return self.cue;
        }
        self.played += passed;
        loop {
            let animation = &spec.loops[self.cue.clip];
            let frame = usize::try_from(self.played * animation.fps / 1000).unwrap_or(0);
            if frame < self.cut {
                self.cue.frame = frame % animation.frames;
                return self.cue;
            }
            let ended = self.cut.is_multiple_of(animation.frames);
            let next = self.next(spec, state, visit, ended);
            if next == self.cue.clip {
                self.cut = next_cut(animation, self.cut);
            } else {
                self.played -= self.cut as u64 * 1000 / animation.fps;
                self.cut = next_cut(&spec.loops[next], 0);
                self.cue = Cue {
                    clip: next,
                    frame: 0,
                    run: self.cue.run + 1,
                };
            }
        }
    }

    fn next(
        &mut self,
        spec: &CharacterSpec,
        state: CharacterState,
        visit: Option<usize>,
        ended: bool,
    ) -> usize {
        let now = self.clip(spec).state.as_str();
        let working = state == CharacterState::Working;
        let name = match (now, working) {
            ("go" | "working", true) => "working",
            ("go" | "working", false) => "home",
            (_, true) => "go",
            (_, false) => {
                if let Some(visit) = visit {
                    return visit;
                }
                let resting = matches!(now, "idle" | "mood" | "waiting" | "done");
                if self.state == state && resting && !ended {
                    return self.cue.clip;
                }
                self.acts = if self.state == state && resting {
                    self.acts + 1
                } else {
                    0
                };
                match (state, self.acts % 4) {
                    (CharacterState::Idle | CharacterState::Done, 2) => "mood",
                    (CharacterState::Done, 1 | 3) => "idle",
                    _ => state.as_str(),
                }
            }
        };
        self.state = state;
        spec.clip(name).unwrap_or(self.cue.clip)
    }
}

/// The next frame after `frame`, counted without end, where a clip can end.
fn next_cut(clip: &LoopSpec, frame: usize) -> usize {
    let start = frame - frame % clip.frames;
    let exit = clip.exits.iter().find(|&&exit| start + exit > frame);
    start + exit.copied().unwrap_or(clip.frames)
}

/// The picture on the screen, with its clip and frame.
#[derive(Clone)]
pub struct Shot {
    pub clip: usize,
    pub frame: usize,
    pub image: Arc<RenderImage>,
}

struct Reel {
    run: u64,
    light: [u16; 3],
    next: usize,
    frames: Receiver<jg_clip::Frame>,
}

/// Decodes the clips of a character.
#[derive(Default)]
pub struct Projector {
    reel: Option<Reel>,
    pub shot: Option<Shot>,
}

impl Projector {
    /// Starts to decode when the clip or the light changed.
    pub fn load(&mut self, spec: &CharacterSpec, cue: Cue, light: [u16; 3]) {
        if self
            .reel
            .as_ref()
            .is_some_and(|reel| (reel.run, reel.light) == (cue.run, light))
        {
            return;
        }
        let clip = &spec.loops[cue.clip];
        self.reel = Studio::get(&clip.file(&spec.id)).map(|file| Reel {
            run: cue.run,
            light,
            next: cue.frame,
            frames: jg_clip::play(
                file.data,
                jg_clip::Play {
                    from: cue.frame,
                    repeat: clip.path.is_empty(),
                    light,
                },
            ),
        });
    }

    /// Takes the frames up to the cue. The last picture stays until the next one is ready.
    pub fn show(&mut self, spec: &CharacterSpec, cue: Cue, wait: bool, window: &mut Window) {
        let Some(reel) = &mut self.reel else { return };
        let frames = spec.loops[cue.clip].frames;
        let mut last = None;
        while reel.next != (cue.frame + 1) % frames {
            let frame = if wait {
                reel.frames.recv().ok()
            } else {
                reel.frames.try_recv().ok()
            };
            let Some(frame) = frame else { break };
            last = Some((reel.next, frame));
            reel.next = (reel.next + 1) % frames;
        }
        if let Some((frame, picture)) = last
            && let Some(image) = image(picture)
        {
            let shot = Shot {
                clip: cue.clip,
                frame,
                image,
            };
            self.clear(window);
            self.shot = Some(shot);
        }
    }

    /// Frees the picture on the screen.
    pub fn clear(&mut self, window: &mut Window) {
        if let Some(old) = self.shot.take() {
            let _ = window.drop_image(old.image);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Character, Clock, Cue};
    use crate::models::project::CharacterState::{self, Done, Idle, Working};
    use crate::studio::sprites::{CharacterSpec, Manifest};

    const FRAME_MS: u64 = 1000 / 60;

    /// The clips that a character plays from now on, for this many seconds.
    fn play(
        actor: &mut Character,
        spec: &CharacterSpec,
        ms: &mut u64,
        seconds: u64,
        state: CharacterState,
        visit: Option<usize>,
    ) -> Vec<String> {
        let mut names = Vec::<String>::new();
        let end = *ms + seconds * 1000;
        let mut run = 0;
        while *ms < end {
            let cue = actor.step(spec, state, visit, *ms, Clock::Running);
            let clip = &spec.loops[cue.clip];
            assert!(cue.frame < clip.frames);
            if cue.run != run {
                run = cue.run;
                names.push(clip.state.clone());
            }
            *ms += FRAME_MS;
        }
        names
    }

    #[test]
    fn new_work_waits_for_the_pose_and_walks_to_the_station_and_back() {
        let manifest = Manifest::load();
        for spec in &manifest.character {
            let (mut actor, mut ms) = (Character::new(1), 0);
            assert_eq!(play(&mut actor, spec, &mut ms, 1, Idle, None), ["idle"]);
            let start = play(&mut actor, spec, &mut ms, 30, Working, None);
            assert_eq!(start, ["idle", "go", "working"], "{}", spec.id);
            let mut back = play(&mut actor, spec, &mut ms, 14, Done, None);
            back.retain(|clip| clip != "working");
            assert_eq!(back[..2], ["home", "done"], "{}", spec.id);
        }
    }

    #[test]
    fn idle_and_done_change_their_acts() {
        let manifest = Manifest::load();
        let spec = manifest.character("audio").unwrap();
        let (mut actor, mut ms) = (Character::new(0), 0);
        let idle = play(&mut actor, spec, &mut ms, 40, Idle, None);
        assert_eq!(idle, ["idle", "mood", "idle"]);
        let done = play(&mut actor, spec, &mut ms, 40, Done, None);
        assert_eq!(done[..6], ["idle", "done", "idle", "mood", "idle", "done"]);
    }

    #[test]
    fn a_visit_plays_once_and_ends_in_the_idle_spot() {
        let manifest = Manifest::load();
        let spec = manifest.character("qa").unwrap();
        let visit = spec.clip("visit-art");
        let (mut actor, mut ms) = (Character::new(0), 0);
        actor.step(spec, Idle, None, ms, Clock::Running);
        while !actor.clip(spec).state.starts_with("visit") {
            ms += FRAME_MS;
            actor.step(spec, Idle, visit, ms, Clock::Running);
        }
        let after = play(&mut actor, spec, &mut ms, 25, Working, None);
        assert_eq!(after, ["visit-art", "go", "working"]);
    }

    #[test]
    fn pinned_and_still_pictures_change_at_once() {
        let manifest = Manifest::load();
        let spec = manifest.character("qa").unwrap();
        let mut actor = Character::new(2);
        let mut step = |state, ms, clock| {
            let Cue { clip, frame, run } = actor.step(spec, state, None, ms, clock);
            (spec.loops[clip].state.as_str(), frame, run)
        };
        assert_eq!(step(Working, 0, Clock::Running).0, "working");
        let pinned = step(Working, 500, Clock::Pinned);
        assert_eq!((pinned.0, pinned.1), ("working", 30 + 46));
        assert_eq!(step(Working, 500, Clock::Pinned), pinned);
        assert_eq!(step(Idle, 500, Clock::Pinned).0, "idle");
        let still = step(Done, 900, Clock::Still);
        assert_eq!((still.0, still.1), ("done", 0));
        assert_eq!(step(Done, 1900, Clock::Still), still);
    }

    #[test]
    fn a_hidden_window_is_a_pause() {
        let manifest = Manifest::load();
        let spec = manifest.character("art").unwrap();
        let mut actor = Character::new(0);
        actor.step(spec, Idle, None, 0, Clock::Running);
        let cue = actor.step(spec, Idle, None, 3_600_000, Clock::Running);
        assert_eq!((cue.frame, cue.run), (30, 1));
    }
}
