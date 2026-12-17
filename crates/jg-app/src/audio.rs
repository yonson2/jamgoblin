//! Audio output on its own thread. Playback arrives in step 4g; step 1 opens the device and reports status.

use std::sync::mpsc;
use std::thread;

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
            AudioStatus::Ready => "Audio ready",
            AudioStatus::NoDevice => "No audio device",
        }
    }
}

pub struct Audio {
    status: AudioStatus,
    // Dropping the sender ends the audio thread.
    _commands: Option<mpsc::Sender<()>>,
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

    fn no_device() -> Self {
        Self {
            status: AudioStatus::NoDevice,
            _commands: None,
        }
    }

    fn open_output() -> Self {
        let (commands, inbox) = mpsc::channel::<()>();
        let (opened, result) = mpsc::channel();
        let spawned = thread::Builder::new().name("audio".into()).spawn(move || {
            let Ok(mut sink) = rodio::DeviceSinkBuilder::open_default_sink() else {
                let _ = opened.send(false);
                return;
            };
            sink.log_on_drop(false);
            let _ = opened.send(true);
            while inbox.recv().is_ok() {}
        });
        if spawned.is_err() || !result.recv().unwrap_or(false) {
            return Self::no_device();
        }
        Self {
            status: AudioStatus::Ready,
            _commands: Some(commands),
        }
    }
}
