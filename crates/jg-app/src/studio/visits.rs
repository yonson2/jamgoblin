//! One ambient visit at a time. Project status always takes priority.
use super::sprites::Manifest;
use crate::models::project::{CharacterState, DEPARTMENTS};

const FIRST_MS: u64 = 8_000;
const PAUSE_MS: u64 = 24_000;

struct Route {
    guest: usize,
    host: usize,
    clip: usize,
    host_x: f32,
}

pub(super) struct VisitFrame {
    pub guest: usize,
    pub clip: usize,
    pub index: usize,
    left: usize,
    right: usize,
    split: f32,
}

impl VisitFrame {
    // Move only the shared edge of the two buttons as the visitor approaches.
    pub fn column(&self, slot: usize, bounds: (f32, f32)) -> (f32, f32) {
        if slot == self.left {
            (bounds.0, self.split)
        } else if slot == self.right {
            (self.split, bounds.1)
        } else {
            bounds
        }
    }
}

#[derive(Default)]
pub(super) struct Visits {
    routes: Vec<Route>,
    started: Option<u64>,
    ready: u64,
}

impl Visits {
    pub fn new(manifest: &Manifest, ms: u64) -> Self {
        let mut routes = Vec::new();
        for (guest, department) in DEPARTMENTS.iter().enumerate() {
            let Some(actor) = manifest.character(department.as_str()) else {
                continue;
            };
            for (clip, animation) in actor.loops.iter().enumerate() {
                if let Some(id) = animation.visit_host()
                    && let Some(host) = DEPARTMENTS.iter().position(|d| d.as_str() == id)
                    && let Some(spec) = manifest.character(id)
                {
                    let anchor = spec
                        .loop_spec(CharacterState::Working)
                        .and_then(|s| s.anchor);
                    routes.push(Route {
                        guest,
                        host,
                        clip,
                        host_x: anchor.unwrap_or(spec.anchor)[0],
                    });
                }
            }
        }
        Self {
            routes,
            started: None,
            ready: ms + FIRST_MS,
        }
    }

    pub fn sample(
        &mut self,
        manifest: &Manifest,
        ms: u64,
        enabled: bool,
        settled: [Option<CharacterState>; DEPARTMENTS.len()],
    ) -> Option<VisitFrame> {
        if !enabled {
            self.started = None;
            self.ready = ms + FIRST_MS;
            return None;
        }
        if ms < self.ready {
            return None;
        }
        let eligible = |route: &Route| {
            settled[route.guest] == Some(CharacterState::Idle)
                && settled[route.host] == Some(CharacterState::Working)
        };
        let start = if let Some(start) = self.started {
            start
        } else {
            let next = self.routes.iter().position(eligible)?;
            self.routes.rotate_left(next);
            self.started = Some(ms);
            ms
        };
        let route = self.routes.first()?;
        let guest = manifest.character(DEPARTMENTS[route.guest].as_str())?;
        let clip = &guest.loops[route.clip];
        let index = usize::try_from(ms.saturating_sub(start) * u64::from(clip.fps) / 1000).ok()?;
        if !eligible(route) || index >= clip.path.len() {
            self.started = None;
            self.ready = ms + PAUSE_MS;
            self.routes.rotate_left(1);
            return None;
        }
        let x = clip.path[index][0];
        let (left, right) = if x < route.host_x {
            (route.guest, route.host)
        } else {
            (route.host, route.guest)
        };
        Some(VisitFrame {
            guest: route.guest,
            clip: route.clip,
            index,
            left,
            right,
            split: f32::midpoint(x, route.host_x),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{FIRST_MS, Manifest, PAUSE_MS, Visits};
    use crate::models::project::CharacterState::{Idle, Working};

    #[test]
    fn one_visit_then_a_pause_then_a_different_neighbor() {
        let manifest = Manifest::load();
        let mut visits = Visits::new(&manifest, 0);
        let mut cast = [Some(Working); 6];
        assert!(visits.sample(&manifest, FIRST_MS, true, cast).is_none());
        cast[0] = Some(Idle);
        let mut sample = |ms| visits.sample(&manifest, ms, true, cast);
        assert!(sample(FIRST_MS - 1).is_none());
        let first = sample(FIRST_MS).unwrap();
        assert_eq!((first.guest, first.index), (0, 0));
        let middle = sample(FIRST_MS + 3000).unwrap();
        assert_eq!(middle.index, 36);
        assert_eq!(
            middle.column(middle.left, (0., 500.)).1,
            middle.column(middle.right, (500., 1024.)).0
        );
        let end = FIRST_MS + 7000;
        assert!(sample(end).is_none());
        assert!(sample(end + PAUSE_MS - 1).is_none());
        assert_ne!(sample(end + PAUSE_MS).unwrap().clip, first.clip);
    }

    #[test]
    fn motion_settings_and_new_work_interrupt_a_visit() {
        let manifest = Manifest::load();
        let mut visits = Visits::new(&manifest, 0);
        let mut cast = [Some(Idle); 6];
        cast[4] = Some(Working);
        assert!(visits.sample(&manifest, FIRST_MS, true, cast).is_some());
        assert!(
            visits
                .sample(&manifest, FIRST_MS + 500, false, cast)
                .is_none()
        );
        assert!(
            visits
                .sample(&manifest, FIRST_MS + 600, true, cast)
                .is_none()
        );
        let restart = FIRST_MS * 2 + 500;
        assert!(visits.sample(&manifest, restart, true, cast).is_some());
        cast[0] = None;
        assert!(
            visits
                .sample(&manifest, restart + 500, true, cast)
                .is_none()
        );
    }
}
