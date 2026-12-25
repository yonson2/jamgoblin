//! A version and the one before it, side by side: two games get the same touches and make their
//! steps together, so what is different is the work of the goblins.

use std::sync::Arc;
use std::time::Instant;

use gpui_kit::{Context, Entity, RenderImage, Task};
use jg_protocol::PlayBuild;
use jg_protocol::jg_domain::note::{STEPS, take_path};
use jg_stage::{End, Event, Game, Launch, Picture, Take, Thing};

use crate::models::project::ProjectModel;
use crate::models::stage::{Pace, Program, image, new_seed, screen};
use crate::models::{AppState, Connection};

/// What it shows of a run: the time before the last step of it, and a little after it.
const BEFORE: u32 = 4 * STEPS;
const AFTER: u32 = STEPS;
/// With no run of the director.
const ALONE: u32 = 5 * STEPS;

/// Where the touches are from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The director's note that the version answers, or the last run on the stage.
    Director,
    /// Nobody touches the game.
    Nobody,
}

/// The part of a run that both games play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub take: Take,
    pub from: u32,
    pub to: u32,
    pub source: Source,
}

impl Part {
    fn of(take: Option<Take>, screen: (u32, u32)) -> Self {
        match take {
            Some(take) => Self {
                from: take.steps.saturating_sub(BEFORE).max(1),
                to: take.steps + AFTER,
                take,
                source: Source::Director,
            },
            None => Self {
                take: Take::new(new_seed(), screen),
                from: 1,
                to: ALONE,
                source: Source::Nobody,
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// The goblins build a program, or the games start.
    Waits,
    Plays,
    Paused,
    /// Both games stand still at the end.
    Done,
    /// With the reason.
    Failed(String),
}

/// One of the two games.
pub struct Side {
    pub version: u32,
    pub picture: Option<Arc<RenderImage>>,
    /// The way of the thing that changed, in pixels of the picture.
    pub trail: Vec<(i32, i32)>,
    /// The run was over before the end of the part.
    pub over: bool,
    game: Option<Game>,
    events: Task<()>,
    waits: bool,
}

impl Side {
    fn new(version: u32) -> Self {
        Self {
            version,
            picture: None,
            trail: Vec::new(),
            over: false,
            game: None,
            events: Task::ready(()),
            waits: false,
        }
    }

    fn step(&mut self, steps: u32) {
        if let Some(game) = &self.game {
            if steps > 1 {
                game.skip(steps - 1);
            }
            game.step();
            self.waits = true;
        }
    }

    fn stop(&mut self) {
        self.game = None;
        self.events = Task::ready(());
        self.waits = false;
    }
}

pub struct CompareModel {
    state: Entity<AppState>,
    status: Status,
    /// The version from before, and the new one.
    sides: [Side; 2],
    thing: Option<String>,
    /// The size of a picture with no take.
    screen: (u32, u32),
    /// `None` until the take of the note is here.
    part: Option<Part>,
    step: u32,
    pace: Pace,
    sound: bool,
}

impl CompareModel {
    /// `last` is the director's last run on the stage, for a version that answers no note.
    pub fn new(
        state: Entity<AppState>,
        (before, number): (u32, u32),
        last: Option<Take>,
        sound: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let app = state.read(cx);
        let project = app.project.as_ref().map(|project| project.read(cx));
        let task = project.and_then(|project| {
            let task = project.version(number)?.task?;
            project.tasks().find(|other| other.id == task)
        });
        let note = task.and_then(|task| task.note.clone());
        let pointed = || {
            let said = project?.chat.as_ref()?.said();
            let mut notes = said.filter_map(|said| said.note.as_ref());
            let found = notes.find(|other| Some(&other.id) == note.as_ref())?;
            found.point.thing.clone()
        };
        let thing = task.and_then(|task| task.thing.clone()).or_else(pointed);
        let screen = screen(project.is_some_and(ProjectModel::is_wide));
        let take = project
            .zip(note.as_ref())
            .map(|(project, note)| app.source.read_blob(&project.id, &take_path(note)));

        cx.observe(&state, |model, _, cx| model.on_state(cx))
            .detach();
        cx.spawn(async move |this, cx| {
            let of_note: Option<Take> = match take {
                Some(take) => take
                    .await
                    .ok()
                    .and_then(|json| serde_json::from_slice(&json).ok())
                    .flatten(),
                None => None,
            };
            let _ = this.update(cx, |model, cx| {
                model.part = Some(Part::of(of_note.or(last), model.screen));
                model.on_state(cx);
            });
        })
        .detach();
        for side in [before, number] {
            Self::ask(&state, side, cx);
        }
        Self {
            state,
            status: Status::Waits,
            sides: [Side::new(before), Side::new(number)],
            thing,
            screen,
            part: None,
            step: 0,
            pace: Pace::new(Instant::now()),
            sound,
        }
    }

    /// Asks the service for a program that is not here.
    fn ask(state: &Entity<AppState>, version: u32, cx: &mut Context<Self>) {
        let project = state.read(cx).project.as_ref();
        if project.is_some_and(|project| project.read(cx).build(Some(version)).is_some()) {
            return;
        }
        let answer = state.update(cx, |state, cx| state.ask_play(Some(version), cx));
        cx.spawn(async move |this, cx| {
            if let Err(reason) = answer.await {
                let _ = this.update(cx, |model, cx| model.fail(reason, cx));
            }
        })
        .detach();
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    pub fn before(&self) -> &Side {
        &self.sides[0]
    }

    pub fn now(&self) -> &Side {
        &self.sides[1]
    }

    pub fn part(&self) -> Option<&Part> {
        self.part.as_ref()
    }

    /// The size of both pictures.
    pub fn size(&self) -> (u32, u32) {
        self.part
            .as_ref()
            .map_or(self.screen, |part| part.take.size)
    }

    fn fail(&mut self, reason: String, cx: &mut Context<Self>) {
        self.sides.iter_mut().for_each(Side::stop);
        self.status = Status::Failed(reason);
        cx.notify();
    }

    /// Starts both games when their programs are here.
    fn on_state(&mut self, cx: &mut Context<Self>) {
        if self.status != Status::Waits || self.sides.iter().any(|side| side.game.is_some()) {
            return;
        }
        let state = self.state.read(cx);
        if state.connection == Connection::Reconnecting {
            // The build ended with its service.
            self.fail(crate::words::RECONNECTING.to_owned(), cx);
            return;
        }
        let Some(project) = state.project.as_ref().filter(|_| self.part.is_some()) else {
            cx.notify();
            return;
        };
        let project = project.read(cx);
        let builds = [0, 1].map(|side| project.build(Some(self.sides[side].version)));
        let failed = builds.iter().find_map(|build| match build {
            Some(PlayBuild::Failed { reason }) => Some(reason.clone()),
            _ => None,
        });
        if let Some(reason) = failed {
            self.fail(reason, cx);
        } else if let [Some(before), Some(now)] = builds.map(Program::of) {
            self.start([before, now], cx);
        }
        cx.notify();
    }

    fn start(&mut self, programs: [Program; 2], cx: &mut Context<Self>) {
        let Some(part) = &self.part else { return };
        self.step = part.from;
        for (index, program) in programs.into_iter().enumerate() {
            let (game, mut events) = Game::start(Launch {
                program: program.program,
                size: part.take.size,
                seed: part.take.seed,
                denied: program.denied,
                env: Vec::new(),
            });
            game.replay(part.take.clone());
            if self.sound && index == 1 {
                game.sound(true);
            }
            let side = &mut self.sides[index];
            *side = Side::new(side.version);
            side.game = Some(game);
            side.step(part.from);
            side.events = cx.spawn(async move |this, cx| {
                while let Some(event) = events.recv().await {
                    let heard = this.update(cx, |model, cx| model.on_event(index, event, cx));
                    if heard.is_err() {
                        break;
                    }
                }
            });
        }
        self.status = Status::Waits;
    }

    fn on_event(&mut self, index: usize, event: Event, cx: &mut Context<Self>) {
        let side = &mut self.sides[index];
        match event {
            // `replay` goes to the first run of the process.
            Event::Picture(picture) if picture.run == 1 && picture.run_step > 0 => {
                side.waits = false;
                if let Some(name) = &self.thing {
                    side.trail.extend(middle(&picture, name));
                }
                let (width, height) = picture.size;
                side.picture = image(width, height, picture.pixels);
            }
            Event::Picture(_) => {
                side.over = true;
                side.stop();
            }
            Event::State(_) => {}
            Event::Ended(end) => {
                side.over = true;
                side.stop();
                if side.picture.is_none() {
                    let (End::Crashed { log: reason }
                    | End::Hung { log: reason }
                    | End::NotStarted { reason }) = end
                    else {
                        return;
                    };
                    self.fail(reason, cx);
                    return;
                }
            }
        }
        if self.sides.iter().all(|side| !side.waits) {
            let end = self.part.as_ref().map_or(0, |part| part.to);
            if self.step >= end || self.sides.iter().all(|side| side.over) {
                self.sides.iter_mut().for_each(Side::stop);
                self.status = Status::Done;
            } else if self.status == Status::Waits {
                self.status = Status::Plays;
                self.pace = Pace::new(Instant::now());
            }
        }
        cx.notify();
    }

    /// The window draws a frame: asks both games for the steps that are due.
    pub fn tick(&mut self, now: Instant) {
        if self.status != Status::Plays || self.sides.iter().any(|side| side.waits) {
            return;
        }
        let left = self.part.as_ref().map_or(0, |part| part.to - self.step);
        let due = self.pace.due(now).min(left);
        if due > 0 {
            self.step += due;
            self.sides.iter_mut().for_each(|side| side.step(due));
        }
    }

    pub fn pause(&mut self, cx: &mut Context<Self>) {
        if self.status == Status::Plays {
            self.status = Status::Paused;
            for game in self.sides.iter().filter_map(|side| side.game.as_ref()) {
                game.pause();
            }
            cx.notify();
        }
    }

    pub fn play(&mut self, cx: &mut Context<Self>) {
        if self.status == Status::Paused {
            self.status = Status::Plays;
            self.pace = Pace::new(Instant::now());
            cx.notify();
        }
    }

    /// Both games from the start of the part, or one more ask after a problem.
    pub fn again(&mut self, cx: &mut Context<Self>) {
        self.sides.iter_mut().for_each(Side::stop);
        self.status = Status::Waits;
        for version in [self.sides[0].version, self.sides[1].version] {
            Self::ask(&self.state, version, cx);
        }
        self.on_state(cx);
    }
}

/// The middle of the largest thing with this name, when it is in the picture.
fn middle(picture: &Picture, name: &str) -> Option<(i32, i32)> {
    let named = picture.things.iter().filter(|thing| thing.name == name);
    let thing: &Thing =
        named.max_by_key(|thing| i64::from(thing.width) * i64::from(thing.height))?;
    let at = (thing.x + thing.width / 2, thing.y + thing.height / 2);
    let inside = |at: i32, side: u32| u32::try_from(at).is_ok_and(|at| at < side);
    (inside(at.0, picture.size.0) && inside(at.1, picture.size.1)).then_some(at)
}
