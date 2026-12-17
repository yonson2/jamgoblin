//! Audio output on its own thread: one sound at a time, with play, pause and stop. The thread
//! writes the playback state 10 times per second; the asset view reads it.

use std::io::Cursor;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use jg_protocol::jg_domain::common::RelPath;
use rodio::{Decoder, Player, Source as _};

use crate::words;

pub const TICK: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioMode {
    Output,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioStatus {
    Ready,
    NoDevice,
}

impl AudioStatus {
    pub fn text(self) -> &'static str {
        match self {
            AudioStatus::Ready => words::AUDIO_READY,
            AudioStatus::NoDevice => words::NO_AUDIO_DEVICE,
        }
    }
}

/// What plays now.
#[derive(Clone, Debug, PartialEq)]
pub struct Playback {
    pub path: RelPath,
    pub paused: bool,
    pub position: Duration,
    pub total: Option<Duration>,
}

enum Command {
    Play(RelPath, Vec<u8>),
    Pause,
    Resume,
    Stop,
}

#[derive(Clone)]
pub struct Audio {
    status: AudioStatus,
    // Dropping the last sender ends the audio thread.
    commands: Option<mpsc::Sender<Command>>,
    playback: Arc<Mutex<Option<Playback>>>,
}

impl Audio {
    pub fn new(mode: AudioMode) -> Self {
        match mode {
            AudioMode::Disabled => Self::no_device(),
            AudioMode::Output => Self::open_output(),
        }
    }

    pub fn status(&self) -> AudioStatus {
        self.status
    }

    pub fn playback(&self) -> Option<Playback> {
        self.playback.lock().ok()?.clone()
    }

    /// Plays a sound file, in place of the one playing. With no device it does nothing.
    pub fn play(&self, path: RelPath, bytes: Vec<u8>) {
        self.send(Command::Play(path, bytes));
    }

    pub fn pause(&self) {
        self.send(Command::Pause);
    }

    pub fn resume(&self) {
        self.send(Command::Resume);
    }

    pub fn stop(&self) {
        self.send(Command::Stop);
    }

    fn send(&self, command: Command) {
        if let Some(commands) = &self.commands {
            let _ = commands.send(command);
        }
    }

    fn no_device() -> Self {
        Self {
            status: AudioStatus::NoDevice,
            commands: None,
            playback: Arc::default(),
        }
    }

    fn open_output() -> Self {
        let (commands, inbox) = mpsc::channel();
        let (opened, result) = mpsc::channel();
        let playback = Arc::new(Mutex::new(None));
        let shared = Arc::clone(&playback);
        let spawned = thread::Builder::new().name("audio".into()).spawn(move || {
            let Ok(mut sink) = rodio::DeviceSinkBuilder::open_default_sink() else {
                let _ = opened.send(false);
                return;
            };
            sink.log_on_drop(false);
            let _ = opened.send(true);
            let player = Player::connect_new(sink.mixer());
            run(&player, &inbox, &shared);
        });
        if spawned.is_err() || !result.recv().unwrap_or(false) {
            return Self::no_device();
        }
        Self {
            status: AudioStatus::Ready,
            commands: Some(commands),
            playback,
        }
    }
}

fn run(player: &Player, inbox: &mpsc::Receiver<Command>, shared: &Mutex<Option<Playback>>) {
    let mut now: Option<Playback> = None;
    loop {
        match inbox.recv_timeout(TICK) {
            Ok(Command::Play(path, bytes)) => {
                player.stop();
                now = Decoder::try_from(Cursor::new(bytes)).ok().map(|source| {
                    let total = source.total_duration();
                    player.append(source);
                    player.play();
                    Playback {
                        path,
                        paused: false,
                        position: Duration::ZERO,
                        total,
                    }
                });
            }
            Ok(Command::Pause) => player.pause(),
            Ok(Command::Resume) => player.play(),
            Ok(Command::Stop) => {
                player.stop();
                now = None;
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        if player.empty() {
            now = None;
        }
        if let Some(playing) = &mut now {
            playing.position = player.get_pos();
            playing.paused = player.is_paused();
        }
        if let Ok(mut shared) = shared.lock() {
            shared.clone_from(&now);
        }
    }
}
