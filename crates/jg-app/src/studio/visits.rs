//! One ambient visit at a time. Project status always takes priority.
use super::sprites::Manifest;
use crate::models::project::{CharacterState, DEPARTMENTS};

const FIRST_MS: u64 = 8_000;
const PAUSE_MS: u64 = 24_000;

/// Who visits whom, as positions in `DEPARTMENTS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Route {
    pub guest: usize,
    pub host: usize,
    /// The index in `CharacterSpec::loops`.
    pub clip: usize,
}

#[derive(Default)]
pub(super) struct Visits {
    routes: Vec<Route>,
    /// The first route was asked for, and maybe the guest is on the way.
    asked: bool,
    on_the_way: bool,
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
                {
                    routes.push(Route { guest, host, clip });
                }
            }
        }
        Self {
            routes,
            asked: false,
            on_the_way: false,
            ready: ms + FIRST_MS,
        }
    }

    /// The visit to start: the guest leaves at the end of a movement.
    pub fn asked(&self) -> Option<Route> {
        (self.asked && !self.on_the_way).then(|| self.routes[0])
    }

    /// The visit that the room shows. The host waits for its end.
    pub fn current(&self) -> Option<Route> {
        self.on_the_way.then(|| self.routes[0])
    }

    /// `settled` is the state of each character that plays a loop, and `away` the characters that are on a visit.
    pub fn update(
        &mut self,
        ms: u64,
        enabled: bool,
        settled: [Option<CharacterState>; DEPARTMENTS.len()],
        away: [bool; DEPARTMENTS.len()],
    ) {
        let eligible = |route: &Route| {
            settled[route.guest] == Some(CharacterState::Idle)
                && settled[route.host] == Some(CharacterState::Working)
        };
        if self.asked {
            let there = away[self.routes[0].guest];
            if there {
                self.on_the_way = true;
            } else if self.on_the_way || !enabled || !eligible(&self.routes[0]) {
                (self.asked, self.on_the_way) = (false, false);
                self.ready = ms + if enabled { PAUSE_MS } else { FIRST_MS };
                self.routes.rotate_left(1);
            }
        } else if !enabled {
            self.ready = ms + FIRST_MS;
        } else if ms >= self.ready
            && let Some(next) = self.routes.iter().position(eligible)
        {
            self.routes.rotate_left(next);
            self.asked = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FIRST_MS, Manifest, PAUSE_MS, Visits};
    use crate::models::project::CharacterState::{Idle, Working};

    #[test]
    fn one_visit_then_a_pause_then_a_different_neighbor() {
        let mut visits = Visits::new(&Manifest::load(), 0);
        let mut cast = [Some(Working); 6];
        visits.update(FIRST_MS, true, cast, [false; 6]);
        assert_eq!(visits.asked(), None);
        cast[0] = Some(Idle);
        visits.update(FIRST_MS, true, cast, [false; 6]);
        let first = visits.asked().unwrap();
        assert_eq!((first.guest, visits.current()), (0, None));

        let away = [true, false, false, false, false, false];
        cast[0] = None;
        visits.update(FIRST_MS + 3000, true, cast, away);
        assert_eq!((visits.asked(), visits.current()), (None, Some(first)));

        let end = FIRST_MS + 9000;
        cast[0] = Some(Idle);
        visits.update(end, true, cast, [false; 6]);
        assert_eq!((visits.asked(), visits.current()), (None, None));
        visits.update(end + PAUSE_MS - 1, true, cast, [false; 6]);
        assert_eq!(visits.asked(), None);
        visits.update(end + PAUSE_MS, true, cast, [false; 6]);
        assert_ne!(visits.asked().unwrap().clip, first.clip);
    }

    #[test]
    fn motion_settings_and_new_work_stop_a_visit_that_did_not_start() {
        let mut visits = Visits::new(&Manifest::load(), 0);
        let mut cast = [Some(Idle); 6];
        cast[4] = Some(Working);
        visits.update(FIRST_MS, true, cast, [false; 6]);
        assert!(visits.asked().is_some());
        visits.update(FIRST_MS + 500, false, cast, [false; 6]);
        assert_eq!(visits.asked(), None);
        visits.update(FIRST_MS + 600, true, cast, [false; 6]);
        assert_eq!(visits.asked(), None);

        let restart = FIRST_MS * 2 + 500;
        visits.update(restart, true, cast, [false; 6]);
        assert_eq!(visits.asked().unwrap().guest, 0);
        cast[0] = None;
        visits.update(restart + 500, true, cast, [false; 6]);
        assert_eq!(visits.asked(), None);
    }
}
