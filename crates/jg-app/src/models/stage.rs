//! The game on the stage: its process, the take of the run in play, and the pictures for the bar.
//! The game moves only when [`StageModel::tick`] asks it for a step.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::{Context, RenderImage, Task};
use image::{Frame, RgbaImage};
use jg_protocol::PlayBuild;
use jg_protocol::jg_domain::note::{Point, STEPS};
use jg_stage::{End, Event, Game, Launch, Phase, Picture, Take, Thing};

/// The picture of an upright game, two pixels for each point of a phone. The size never follows the
/// window: a take needs the size it was made with.
const PHONE: (u32, u32) = (780, 1688);
const SMALL_PHONE: (u32, u32) = (750, 1334);
/// The picture of a wide game.
const WIDE: (u32, u32) = (1920, 1080);
/// The most steps between two pictures. A slower computer plays the game slower.
const MAX_STEPS: f64 = 6.;
/// With no frame for this long, nobody sees the window.
const UNSEEN: Duration = Duration::from_millis(500);
/// The bar keeps a small picture of every sixth step. With more than `BAR_MAX` of them, it keeps
/// every second one.
const BAR_GAP: u32 = 6;
const BAR_MAX: usize = 300;
const LONG: u32 = 2 * STEPS;
/// A picture of the bar has one of this many pixels, in each direction.
const BAR_SCALE: u32 = 6;
/// The director points at the nearest thing that is at most this many pixels away.
const NEAR: i32 = 60;

/// The size of the picture of a game.
pub(super) fn screen(wide: bool) -> (u32, u32) {
    if wide { WIDE } else { PHONE }
}

/// A program of the game, from `PlayBuild::Ready`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub program: PathBuf,
    pub denied: Vec<PathBuf>,
    /// The newest version in it. A game with no version of its own yet has none.
    pub version: Option<u32>,
}

impl Program {
    pub fn of(build: Option<&PlayBuild>) -> Option<Self> {
        match build {
            Some(PlayBuild::Ready {
                program,
                denied,
                version,
            }) => Some(Self {
                program: program.clone(),
                denied: denied.clone(),
                version: *version,
            }),
            _ => None,
        }
    }
}

/// When the next steps are due, at `STEPS` in each second.
pub(super) struct Pace {
    from: Instant,
    /// The steps since `from`.
    asked: u32,
}

impl Pace {
    pub(super) fn new(from: Instant) -> Self {
        Self { from, asked: 0 }
    }

    /// The steps that are due now. The caller asks for them.
    pub(super) fn due(&mut self, now: Instant) -> u32 {
        let steps = now.saturating_duration_since(self.from).as_secs_f64() * f64::from(STEPS);
        // Rounded, so a frame that is a little early or late still gets its one step.
        let due = (steps - f64::from(self.asked)).round();
        if due < 1. {
            return 0;
        }
        if due > MAX_STEPS {
            *self = Self::new(now);
            return whole(MAX_STEPS);
        }
        self.asked += whole(due);
        whole(due)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// No game runs.
    Off,
    /// The director pressed Play, and there is no program yet.
    Building,
    /// The first picture comes soon.
    Starting,
    Playing,
    Paused,
    /// With the end of the log, or the service's reason.
    Stopped(Problem, String),
}

/// The game stands still, and the director points at something in the picture.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pointing {
    /// The place, in pixels of the picture. `None` until the director clicks.
    pub at: Option<(u32, u32)>,
    pub thing: Option<Thing>,
}

/// What a note needs from the stage.
pub struct Shot {
    pub point: Point,
    pub picture: Arc<RenderImage>,
    pub take: Option<Take>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    NoBuild,
    NotStarted,
    Crashed,
    Hung,
}

#[expect(
    clippy::struct_excessive_bools,
    reason = "each one is a fact of its own"
)]
pub struct StageModel {
    status: Status,
    /// The version that the director wants on the stage. `None`: the game as it is now.
    wanted: Option<u32>,
    /// The way of a question that plays, as `GAME_CHOICE`.
    way: Option<String>,
    program: Option<Program>,
    game: Option<Game>,
    /// Reads what the game sends. A new game replaces it, so an old one is never heard.
    events: Task<()>,
    /// Pauses the game when nobody sees it.
    watch: Task<()>,
    picture: Option<Arc<RenderImage>>,
    /// The things in the last picture.
    things: Vec<Thing>,
    pointing: Option<Pointing>,
    /// What to do with the first picture: play on, or stand still.
    plays_on: bool,
    /// A picture is on its way.
    waits: bool,
    pace: Pace,
    ticked: Instant,
    /// The run in play: its number, its step, and its last step that the bar knows.
    run: u32,
    step: u32,
    length: u32,
    /// The take that plays again after a jump, until the director touches the game.
    replay: Option<Take>,
    bar: Vec<(u32, Arc<RenderImage>)>,
    bar_gap: u32,
    /// The last run of at least `LONG` steps, for a comparison of two versions.
    last_take: Option<Take>,
    /// Where the director holds the bar.
    held: Option<u32>,
    finger: Option<(u32, u32)>,
    /// The finger went down after the last step.
    fresh: bool,
    /// A fast finger went up again before a step. It goes up after the next step, because the game
    /// sees nothing between two steps.
    lifts: Option<(u32, u32)>,
    /// The keys that are down, by their names in the `KeyCode` of Bevy.
    keys: Vec<String>,
    /// Where the mouse went since the last step, with no button down.
    hover: Option<(u32, u32)>,
    small: bool,
    wide: bool,
    sound: bool,
}

impl StageModel {
    pub fn new(sound: bool) -> Self {
        let now = Instant::now();
        Self {
            status: Status::Off,
            wanted: None,
            way: None,
            program: None,
            game: None,
            events: Task::ready(()),
            watch: Task::ready(()),
            picture: None,
            things: Vec::new(),
            pointing: None,
            plays_on: true,
            waits: false,
            pace: Pace::new(now),
            ticked: now,
            run: 0,
            step: 0,
            length: 0,
            replay: None,
            bar: Vec::new(),
            bar_gap: BAR_GAP,
            last_take: None,
            held: None,
            finger: None,
            fresh: false,
            lifts: None,
            keys: Vec::new(),
            hover: None,
            small: false,
            wide: false,
            sound,
        }
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    /// There is a game to play, or it starts now.
    pub fn is_live(&self) -> bool {
        matches!(
            self.status,
            Status::Starting | Status::Playing | Status::Paused
        )
    }

    /// The program on the stage.
    pub fn program(&self) -> Option<&Program> {
        self.program.as_ref()
    }

    /// The version that is on the stage in place of the game as it is now.
    pub fn wanted(&self) -> Option<u32> {
        self.wanted
    }

    /// The way of a question that is on the stage.
    pub fn way(&self) -> Option<&str> {
        self.way.as_deref()
    }

    pub fn set_sound(&mut self, on: bool) {
        if std::mem::replace(&mut self.sound, on) != on
            && let Some(game) = &self.game
        {
            game.sound(on);
        }
    }

    /// The version on the stage is the game now.
    pub fn is_the_game(&mut self, cx: &mut Context<Self>) {
        self.wanted = None;
        cx.notify();
    }

    pub fn last_take(&self) -> Option<&Take> {
        self.last_take.as_ref()
    }

    /// The last picture, or the one where the director holds the bar.
    pub fn picture(&self) -> Option<&Arc<RenderImage>> {
        self.held
            .and_then(|step| self.near(step))
            .or(self.picture.as_ref())
    }

    /// Where the bar stands, in steps of the run. 0 outside a run.
    pub fn step(&self) -> u32 {
        self.held.unwrap_or(self.step)
    }

    pub fn length(&self) -> u32 {
        self.length
    }

    /// The finger on the picture, in its pixels.
    pub fn finger(&self) -> Option<(u32, u32)> {
        self.finger
    }

    pub fn pointing(&self) -> Option<&Pointing> {
        self.pointing.as_ref()
    }

    /// The things in the picture, each name one time, the largest one of each.
    pub fn things(&self) -> Vec<&Thing> {
        let (width, height) = self.size();
        let mut things: Vec<&Thing> = Vec::new();
        for thing in self.things.iter().filter(|thing| {
            thing.x < side(width)
                && thing.y < side(height)
                && thing.x + thing.width > 0
                && thing.y + thing.height > 0
        }) {
            match things.iter_mut().find(|other| other.name == thing.name) {
                Some(other) if area(other) < area(thing) => *other = thing,
                Some(_) => {}
                None => things.push(thing),
            }
        }
        things
    }

    /// Stops the game, so that the director can point at something in it.
    pub fn stop_and_point(&mut self, cx: &mut Context<Self>) {
        self.pause(cx);
        if self.status == Status::Paused && self.held.is_none() && self.pointing.is_none() {
            self.pointing = Some(Pointing::default());
            cx.notify();
        }
    }

    pub fn stop_pointing(&mut self, cx: &mut Context<Self>) {
        self.pointing = None;
        cx.notify();
    }

    /// The director points at a pixel, so at the smallest thing there, or at the nearest one.
    pub fn point_at(&mut self, (x, y): (u32, u32), cx: &mut Context<Self>) {
        if self.pointing.is_none() || self.status != Status::Paused {
            return;
        }
        let far = |thing: &Thing| {
            let out = |at: i32, from: i32, length: i32| (from - at).max(at - from - length).max(0);
            let across = out(side(x), thing.x, thing.width);
            across.max(out(side(y), thing.y, thing.height))
        };
        let nearest = self.things.iter().filter(|thing| far(thing) <= NEAR);
        let nearest = nearest.min_by_key(|thing| (far(thing), area(thing)));
        self.pointing = Some(Pointing {
            at: Some((x, y)),
            thing: nearest.cloned(),
        });
        cx.notify();
    }

    /// The director takes a thing by its name.
    pub fn point_at_name(&mut self, name: &str, cx: &mut Context<Self>) {
        let (width, height) = self.size();
        let found = self.things().into_iter().find(|thing| thing.name == name);
        let Some(thing) = found.cloned() else { return };
        if let Some(pointing) = &mut self.pointing {
            let middle = |from: i32, length: i32, all: u32| {
                u32::try_from(from + length / 2).unwrap_or(0).min(all - 1)
            };
            pointing.at = Some((
                middle(thing.x, thing.width, width),
                middle(thing.y, thing.height, height),
            ));
            pointing.thing = Some(thing);
            cx.notify();
        }
    }

    /// The place that the director points at, with the picture and the way to it.
    pub fn shot(&self) -> Option<Shot> {
        let pointing = self.pointing.as_ref()?;
        let (x, y) = pointing.at?;
        let take = self.game.as_ref().and_then(Game::take);
        Some(Shot {
            point: Point {
                thing: pointing.thing.as_ref().map(|thing| thing.name.clone()),
                x,
                y,
                size: self.size(),
                step: self.step,
                version: self.program.as_ref()?.version,
            },
            picture: self.picture.clone()?,
            // A take does not know the way that it was made with.
            take: take
                .filter(|_| self.way.is_none())
                .map(|take| take.until(self.step)),
        })
    }

    pub fn is_small(&self) -> bool {
        self.small
    }

    /// The game has a wide screen, and gets the keys and the mouse.
    pub fn is_wide(&self) -> bool {
        self.wide
    }

    pub fn set_wide(&mut self, wide: bool) {
        self.wide = wide;
    }

    pub fn size(&self) -> (u32, u32) {
        if self.small && !self.wide {
            SMALL_PHONE
        } else {
            screen(self.wide)
        }
    }

    /// A newer program than the one on the stage.
    pub fn newer(&self, build: Option<&PlayBuild>) -> bool {
        self.game.is_some()
            && self.wanted.is_none()
            && Program::of(build)
                .is_some_and(|new| self.program.as_ref().map(|p| &p.program) != Some(&new.program))
    }

    /// Starts a version from its title: `wanted` is `None` for the game as it is now, and `way` is
    /// the value of `GAME_CHOICE`. Returns false
    /// when there is no program: then the caller asks the service, and [`Self::on_build`] starts it.
    pub fn begin(
        &mut self,
        wanted: Option<u32>,
        way: Option<String>,
        build: Option<&PlayBuild>,
        cx: &mut Context<Self>,
    ) -> bool {
        self.wanted = wanted;
        self.way = way;
        let Some(program) = Program::of(build) else {
            self.stop();
            self.status = Status::Building;
            cx.notify();
            return false;
        };
        self.start(program, None, cx);
        true
    }

    /// The service has news about the program that the director waits for.
    pub fn on_build(&mut self, build: Option<&PlayBuild>, cx: &mut Context<Self>) {
        if self.status != Status::Building {
            return;
        }
        match build {
            Some(PlayBuild::Failed { reason }) => self.no_build(reason.clone(), cx),
            Some(PlayBuild::Ready { .. }) => {
                self.begin(self.wanted, self.way.clone(), build, cx);
            }
            Some(PlayBuild::Building { .. }) | None => {}
        }
    }

    pub fn no_build(&mut self, reason: String, cx: &mut Context<Self>) {
        self.stop();
        self.status = Status::Stopped(Problem::NoBuild, reason);
        cx.notify();
    }

    /// The same program again, from its title.
    pub fn from_the_start(&mut self, cx: &mut Context<Self>) {
        if let Some(program) = self.program.clone() {
            self.start(program, None, cx);
        }
    }

    pub fn set_small(&mut self, small: bool, cx: &mut Context<Self>) {
        self.small = small;
        if self.game.is_some() {
            self.from_the_start(cx);
        }
        cx.notify();
    }

    /// Ends the game.
    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.stop();
        self.status = Status::Off;
        cx.notify();
    }

    fn stop(&mut self) {
        self.game = None;
        self.events = Task::ready(());
        self.watch = Task::ready(());
        self.waits = false;
        self.finger = None;
        self.fresh = false;
        self.lifts = None;
        self.keys.clear();
        self.hover = None;
        self.held = None;
        self.pointing = None;
        self.things.clear();
    }

    /// Starts a program, at its title or at a step of a take.
    fn start(&mut self, program: Program, place: Option<(Take, u32)>, cx: &mut Context<Self>) {
        self.stop();
        let (size, seed) = match &place {
            Some((take, _)) => (take.size, take.seed),
            None => (self.size(), new_seed()),
        };
        let (game, mut events) = Game::start(Launch {
            program: program.program.clone(),
            size,
            seed,
            denied: program.denied.clone(),
            env: self
                .way
                .iter()
                .map(|way| ("GAME_CHOICE".to_owned(), way.clone()))
                .collect(),
        });
        self.plays_on = place.is_none();
        self.replay = None;
        if let Some((take, step)) = place {
            // `replay` goes to the first run of the new process.
            self.run = 1;
            self.step = step;
            game.replay(take.clone());
            game.skip(step - 1);
            self.replay = Some(take);
        } else {
            self.run = 0;
            self.clear_bar();
        }
        if self.sound {
            game.sound(true);
        }
        game.step();
        self.waits = true;
        self.events = cx.spawn(async move |this, cx| {
            while let Some(event) = events.recv().await {
                if this
                    .update(cx, |this, cx| this.on_event(event, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        self.game = Some(game);
        self.program = Some(program);
        self.status = Status::Starting;
        cx.notify();
    }

    fn clear_bar(&mut self) {
        self.step = 0;
        self.length = 0;
        self.bar.clear();
        self.bar_gap = BAR_GAP;
    }

    fn on_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::Picture(picture) => {
                self.waits = false;
                self.show(picture);
                if self.status == Status::Starting {
                    self.status = Status::Paused;
                    if self.plays_on {
                        self.play(cx);
                    } else if let Some(game) = &self.game {
                        game.pause();
                    }
                }
            }
            Event::State(_) => {}
            Event::Ended(end) => {
                self.stop();
                self.status = match end {
                    End::Closed => Status::Off,
                    End::NotStarted { reason } => Status::Stopped(Problem::NotStarted, reason),
                    End::Crashed { log } => Status::Stopped(Problem::Crashed, log),
                    End::Hung { log } => Status::Stopped(Problem::Hung, log),
                };
            }
        }
        cx.notify();
    }

    fn show(&mut self, picture: Picture) {
        if picture.run_step == 0 {
            self.clear_bar();
        } else {
            if picture.run != self.run {
                self.run = picture.run;
                self.clear_bar();
                self.replay = None;
            }
            self.step = picture.run_step;
            self.length = self.length.max(self.step);
            let due = self
                .bar
                .last()
                .is_none_or(|(last, _)| self.step >= last + self.bar_gap);
            if due {
                self.bar
                    .extend(small(&picture).map(|small| (self.step, small)));
                if self.step >= LONG && self.way.is_none() {
                    self.last_take = self.game.as_ref().and_then(Game::take);
                }
            }
            if self.bar.len() > BAR_MAX {
                self.bar_gap *= 2;
                let mut index = 0;
                self.bar.retain(|_| {
                    index += 1;
                    index % 2 == 1
                });
            }
        }
        let (width, height) = picture.size;
        if let Some(image) = image(width, height, picture.pixels) {
            self.things = picture.things;
            self.picture = Some(image);
        }
    }

    /// The bar's picture at or before a step.
    fn near(&self, step: u32) -> Option<&Arc<RenderImage>> {
        let after = self.bar.partition_point(|(at, _)| *at <= step);
        self.bar
            .get(after.saturating_sub(1))
            .map(|(_, image)| image)
    }

    pub fn pause(&mut self, cx: &mut Context<Self>) {
        if self.status == Status::Playing {
            self.touch(Phase::Up, None);
            self.release_keys();
            if let Some(game) = &self.game {
                game.pause();
            }
            self.status = Status::Paused;
            cx.notify();
        }
    }

    /// Plays on after a pause.
    pub fn play(&mut self, cx: &mut Context<Self>) {
        if self.status != Status::Paused {
            return;
        }
        self.status = Status::Playing;
        self.held = None;
        self.pointing = None;
        self.ticked = Instant::now();
        self.pace = Pace::new(self.ticked);
        self.watch = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(UNSEEN).await;
                let plays = this.update(cx, |this, cx| {
                    if this.ticked.elapsed() > UNSEEN {
                        this.pause(cx);
                    }
                    this.status == Status::Playing
                });
                if !plays.unwrap_or(false) {
                    break;
                }
            }
        });
        cx.notify();
    }

    /// The window draws a frame: asks for the steps that are due.
    pub fn tick(&mut self, now: Instant) {
        let Some(game) = self
            .game
            .as_ref()
            .filter(|_| self.status == Status::Playing)
        else {
            return;
        };
        self.ticked = now;
        if self.waits {
            return;
        }
        let due = self.pace.due(now);
        if due == 0 {
            return;
        }
        if let Some((x, y)) = self.hover.take() {
            game.touch(Phase::Hover, x, y);
        }
        if due > 1 {
            game.skip(due - 1);
        }
        game.step();
        self.waits = true;
        self.fresh = false;
        if let Some((x, y)) = self.lifts.take() {
            game.touch(Phase::Up, x, y);
        }
    }

    /// The finger goes down or moves, `at` pixels of the picture, or goes up.
    pub fn touch(&mut self, phase: Phase, at: Option<(u32, u32)>) {
        let Some(game) = self
            .game
            .as_ref()
            .filter(|_| self.status == Status::Playing)
        else {
            return;
        };
        if phase != Phase::Down && self.finger.is_none() {
            return;
        }
        let Some((x, y)) = at.or(self.finger) else {
            return;
        };
        if phase == Phase::Down {
            if let Some((x, y)) = self.lifts.take() {
                game.touch(Phase::Up, x, y);
            }
            self.fresh = true;
        }
        if phase == Phase::Up && self.fresh {
            self.lifts = Some((x, y));
        } else {
            game.touch(phase, x, y);
        }
        self.finger = (phase != Phase::Up).then_some((x, y));
        self.take_over();
    }

    /// From here the director plays, and what came after in the bar is gone.
    fn take_over(&mut self) {
        if self.replay.take().is_some() {
            self.length = self.step;
            self.bar.retain(|(at, _)| *at <= self.step);
        }
    }

    /// A key of the keyboard goes down or up, by its name in GPUI. False: the game takes no such key.
    pub fn key(&mut self, key: &str, down: bool) -> bool {
        let Some(name) = key_name(key) else {
            return false;
        };
        let Some(game) = self
            .game
            .as_ref()
            .filter(|_| self.status == Status::Playing)
        else {
            return false;
        };
        let is_down = self.keys.iter().position(|other| *other == name);
        match is_down {
            None if down => {
                game.key(&name, true);
                self.keys.push(name);
                self.take_over();
            }
            Some(index) if !down => {
                game.key(&name, false);
                self.keys.remove(index);
            }
            _ => {}
        }
        true
    }

    /// The keys go up where the game does not see it.
    pub fn release_keys(&mut self) {
        if let Some(game) = &self.game {
            for key in self.keys.drain(..) {
                game.key(&key, false);
            }
        }
    }

    /// The mouse is over the picture with no button down. A replay has its own mouse.
    pub fn hover(&mut self, at: (u32, u32)) {
        if self.status == Status::Playing && self.replay.is_none() {
            self.hover = Some(at);
        }
    }

    /// The director takes the bar to a step of the run. The game waits.
    pub fn hold(&mut self, step: u32, cx: &mut Context<Self>) {
        if self.length == 0 || !matches!(self.status, Status::Playing | Status::Paused) {
            return;
        }
        self.pause(cx);
        if let Some(pointing) = &mut self.pointing {
            // The thing is somewhere else at another step.
            *pointing = Pointing::default();
        }
        self.held = Some(step.clamp(1, self.length));
        cx.notify();
    }

    /// The director lets the bar go. A new process plays the touches again up to that step, with no
    /// pictures, and waits there.
    pub fn let_go(&mut self, cx: &mut Context<Self>) {
        let Some(step) = self.held.take() else {
            return;
        };
        let take = self
            .replay
            .clone()
            .or_else(|| self.game.as_ref().and_then(Game::take));
        let (Some(take), Some(program)) = (take, self.program.clone()) else {
            return;
        };
        if step == self.step {
            cx.notify();
            return;
        }
        if let Some(near) = self.near(step).cloned() {
            self.picture = Some(near);
        }
        let pointing = self.pointing.take();
        self.start(program, Some((take, step)), cx);
        self.pointing = pointing;
    }
}

/// The name that Bevy has for a key. The game gets the keys that rule code-13 names, and never N:
/// that one stops the game.
fn key_name(key: &str) -> Option<String> {
    let name = match key {
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        "space" => "Space",
        "enter" => "Enter",
        "escape" => "Escape",
        "n" => return None,
        _ => {
            let mut signs = key.chars();
            return match (signs.next()?, signs.next()) {
                (letter @ 'a'..='z', None) => Some(format!("Key{}", letter.to_ascii_uppercase())),
                (digit @ '0'..='9', None) => Some(format!("Digit{digit}")),
                _ => None,
            };
        }
    };
    Some(name.to_owned())
}

/// A pixel, for the boxes of the things: they can start outside the picture.
fn side(pixels: u32) -> i32 {
    i32::try_from(pixels).unwrap_or(i32::MAX)
}

fn area(thing: &Thing) -> i64 {
    i64::from(thing.width) * i64::from(thing.height)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "from 1 to MAX_STEPS"
)]
fn whole(steps: f64) -> u32 {
    steps as u32
}

/// Each start is another game. The take keeps the seed.
pub(super) fn new_seed() -> u64 {
    let mut bytes = [0; 4];
    // With no random numbers, every start is the same game.
    let _ = getrandom::fill(&mut bytes);
    u64::from(u32::from_le_bytes(bytes))
}

/// GPUI's pictures are BGRA too.
pub fn image(width: u32, height: u32, bgra: Vec<u8>) -> Option<Arc<RenderImage>> {
    let pixels = RgbaImage::from_raw(width, height, bgra)?;
    Some(Arc::new(RenderImage::new(vec![Frame::new(pixels)])))
}

fn small(picture: &Picture) -> Option<Arc<RenderImage>> {
    let (width, height) = (picture.size.0 / BAR_SCALE, picture.size.1 / BAR_SCALE);
    let row = picture.size.0 as usize * 4;
    let mut pixels = Vec::with_capacity(width as usize * height as usize * 4);
    for y in 0..height as usize {
        let line = picture.pixels.get(y * BAR_SCALE as usize * row..)?;
        for x in 0..width as usize {
            let at = x * BAR_SCALE as usize * 4;
            pixels.extend_from_slice(line.get(at..at + 4)?);
        }
    }
    image(width, height, pixels)
}
