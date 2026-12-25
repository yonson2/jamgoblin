//! The stage: a game runs in its own process with no window, and the app plays it in steps
//! (`GAME_LIVE`, `templates/bevy-2d/game/src/live.rs`). The game does nothing between two steps, so
//! the same touches always give the same run. Those touches are a [`Take`].
//!
//! The process runs in the run sandbox with no network: a game is code that an agent wrote.

mod picture;
mod run;
mod take;

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::mpsc;

pub use picture::{Picture, Thing};
pub use take::{Phase, Press, Take, Touch};

/// What the stage starts.
#[derive(Clone, Debug, Default)]
pub struct Launch {
    /// The game's program. Its `assets` folder is next to it.
    pub program: PathBuf,
    /// The size of the picture, in pixels.
    pub size: (u32, u32),
    pub seed: u64,
    /// The secret paths, which the game cannot read.
    pub denied: Vec<PathBuf>,
    /// More variables for the game.
    pub env: Vec<(String, String)>,
}

/// What comes from the game.
#[derive(Debug)]
pub enum Event {
    /// The answer to each [`Game::step`].
    Picture(Picture),
    /// The answer to [`Game::state`].
    State(String),
    /// Always the last one.
    Ended(End),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// The app stopped it, or the game's own exit.
    Closed,
    /// `log` is the end of the game's log.
    Crashed { log: String },
    /// It gave no answer for too long.
    Hung { log: String },
    /// This computer cannot start it.
    NotStarted { reason: String },
}

enum Command {
    Step,
    Skip(u32),
    Touch(Phase, u32, u32),
    Key(String, bool),
    Replay(Take),
    Sound(bool),
    Pause,
    State,
}

/// A running game. It stops when this value goes away.
pub struct Game {
    commands: mpsc::UnboundedSender<Command>,
    take: Arc<Mutex<Option<Take>>>,
}

impl Game {
    /// Starts the game on its own thread. A problem comes as [`Event::Ended`].
    pub fn start(launch: Launch) -> (Self, mpsc::UnboundedReceiver<Event>) {
        let (commands, receiver) = mpsc::unbounded_channel();
        let (events, pictures) = mpsc::unbounded_channel();
        let take = Arc::default();
        let recorded = Arc::clone(&take);
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let end = match runtime {
                Ok(runtime) => runtime.block_on(run::play(&launch, receiver, &events, &recorded)),
                Err(error) => End::NotStarted {
                    reason: error.to_string(),
                },
            };
            let _ = events.send(Event::Ended(end));
        });
        (Self { commands, take }, pictures)
    }

    /// One step, 1/60 of a second. The answer is its picture.
    pub fn step(&self) {
        self.send(Command::Step);
    }

    /// Steps with no picture, much faster than [`Self::step`].
    pub fn skip(&self, steps: u32) {
        self.send(Command::Skip(steps));
    }

    /// The finger, in pixels of the picture. It counts in the next step. It ends a replay: from
    /// here the director plays. [`Phase::Hover`] does nothing during a replay.
    pub fn touch(&self, phase: Phase, x: u32, y: u32) {
        self.send(Command::Touch(phase, x, y));
    }

    /// A key goes down or up, by its name in the `KeyCode` of Bevy. As a touch, it ends a replay.
    pub fn key(&self, key: &str, down: bool) {
        self.send(Command::Key(key.to_owned(), down));
    }

    /// Goes to the start of a run. The next steps get the touches of the take. The game must have
    /// the take's seed and size, and must be new.
    pub fn replay(&self, take: Take) {
        self.send(Command::Replay(take));
    }

    pub fn sound(&self, on: bool) {
        self.send(Command::Sound(on));
    }

    /// The sounds wait for the next step.
    pub fn pause(&self) {
        self.send(Command::Pause);
    }

    /// Asks for a hash of the game's state, to compare two runs.
    pub fn state(&self) {
        self.send(Command::State);
    }

    /// The run in play up to the last picture. `None` outside a run, for example on the title.
    pub fn take(&self) -> Option<Take> {
        self.take
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// After the end, a command goes nowhere: [`Event::Ended`] says why.
    fn send(&self, command: Command) {
        let _ = self.commands.send(command);
    }
}
