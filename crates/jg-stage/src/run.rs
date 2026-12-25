//! The process of a game, and the talk with it.

use std::collections::VecDeque;
use std::io;
use std::process::Stdio;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use jg_sandbox::{RunChild, SandboxSpec};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::process::{ChildStdin, ChildStdout};
use tokio::sync::mpsc;

use crate::picture::{Answer, read_answer};
use crate::{Command, End, Event, Launch, Phase, Take};

/// The longest wait for an answer. The first one waits for the start of the renderer.
const FIRST_ANSWER: Duration = Duration::from_mins(1);
const ANSWER: Duration = Duration::from_secs(10);
/// More for each step without a picture.
const SKIPPED_STEP: Duration = Duration::from_millis(50);
/// The lines of the log that a crash shows.
const LOG_LINES: usize = 60;
/// One picture of a large screen, so a step needs few reads.
const PIPE_BUFFER: usize = 1 << 20;

type Log = Arc<Mutex<VecDeque<String>>>;

pub async fn play(
    launch: &Launch,
    mut commands: mpsc::UnboundedReceiver<Command>,
    events: &mpsc::UnboundedSender<Event>,
    take: &Mutex<Option<Take>>,
) -> End {
    let (temp, mut child) = match start(launch) {
        Ok(started) => started,
        Err(error) => {
            return End::NotStarted {
                reason: format!("{}: {error}", launch.program.display()),
            };
        }
    };
    let log = Log::default();
    let logged = child
        .child
        .stderr
        .take()
        .map(|stderr| tokio::spawn(keep_log(BufReader::new(stderr), Arc::clone(&log))));
    let (Some(stdin), Some(stdout)) = (child.child.stdin.take(), child.child.stdout.take()) else {
        return End::NotStarted {
            reason: "the game has no pipes".to_owned(),
        };
    };
    let mut talk = Talk {
        stdin,
        stdout: BufReader::with_capacity(PIPE_BUFFER, stdout),
        launch,
        take,
        run: 0,
        replay: None,
        wait: FIRST_ANSWER,
    };
    let mut end = None;
    while let Some(command) = commands.recv().await {
        match talk.handle(command).await {
            Ok(Some(event)) => {
                if events.send(event).is_err() {
                    break;
                }
            }
            Ok(None) => {}
            Err(error) => {
                end = Some(error);
                break;
            }
        }
    }
    drop(talk);
    // A game that closed its pipe ends on its own, so its exit code says why.
    let exit = match &end {
        Some(error) if is_closed(error) => {
            tokio::time::timeout(Duration::from_secs(1), child.child.wait())
                .await
                .ok()
        }
        _ => None,
    };
    child.end().await;
    if let Some(logged) = logged {
        let _ = logged.await;
    }
    drop(temp);
    let lines = log.lock().unwrap_or_else(PoisonError::into_inner);
    let log = lines.iter().cloned().collect::<Vec<_>>().join("\n");
    match end {
        None => End::Closed,
        Some(_) if matches!(exit, Some(Ok(status)) if status.success()) => End::Closed,
        Some(error) if error.kind() == io::ErrorKind::TimedOut => End::Hung { log },
        Some(error) => End::Crashed {
            log: format!("{log}\n{error}").trim().to_owned(),
        },
    }
}

fn is_closed(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::UnexpectedEof | io::ErrorKind::BrokenPipe
    )
}

fn start(launch: &Launch) -> io::Result<(tempfile::TempDir, RunChild)> {
    let temp = tempfile::Builder::new().prefix("jg-stage-").tempdir()?;
    let folder = temp.path().canonicalize()?;
    let spec = SandboxSpec {
        writable: vec![folder.clone()],
        denied: launch.denied.clone(),
        marker: folder.join("run-marker"),
        allow_gpu: true,
        ..SandboxSpec::default()
    };
    let mut command = jg_sandbox::command(&spec, &launch.program, &[]);
    command.env_clear();
    for name in jg_sandbox::ENVIRONMENT {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    let (width, height) = launch.size;
    command
        .env("GAME_LIVE", format!("{width}x{height}"))
        .env("GAME_SEED", launch.seed.to_string())
        .env("NO_COLOR", "1")
        .env("TMPDIR", &folder)
        .env("TEMP", &folder)
        .env("TMP", &folder)
        .envs(launch.env.iter().map(|(name, value)| (name, value)))
        .current_dir(&folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    Ok((temp, RunChild::spawn(&spec, command)?))
}

async fn keep_log(mut stderr: impl tokio::io::AsyncBufRead + Unpin, log: Log) {
    let mut bytes = Vec::new();
    while stderr
        .read_until(b'\n', &mut bytes)
        .await
        .is_ok_and(|read| read > 0)
    {
        let line = String::from_utf8_lossy(&bytes).trim_end().to_owned();
        tracing::debug!(target: "game", "{line}");
        let mut log = log.lock().unwrap_or_else(PoisonError::into_inner);
        if log.len() == LOG_LINES {
            log.pop_front();
        }
        log.push_back(line);
        bytes.clear();
    }
}

struct Talk<'a> {
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    launch: &'a Launch,
    take: &'a Mutex<Option<Take>>,
    /// The number of the run in `take`.
    run: u32,
    /// The take that plays, its next touch and its next key.
    replay: Option<(Take, usize, usize)>,
    /// How long the next answer can take.
    wait: Duration,
}

impl Talk<'_> {
    async fn handle(&mut self, command: Command) -> io::Result<Option<Event>> {
        match command {
            Command::Step => {
                self.replay_inputs().await?;
                self.write("s\n").await?;
                let picture = self.answer().await?;
                return Ok(Some(picture));
            }
            Command::Skip(steps) => self.skip(steps).await?,
            Command::Touch(Phase::Hover, ..) if self.replay.is_some() => {}
            Command::Touch(phase, x, y) => {
                self.replay = None;
                self.touch(phase, x, y).await?;
            }
            Command::Key(key, down) => {
                self.replay = None;
                self.key(&key, down).await?;
            }
            Command::Replay(take) => {
                self.write("play\n").await?;
                self.run = 1;
                *self.lock() = Some(Take::new(take.seed, take.size));
                self.replay = Some((take, 0, 0));
            }
            Command::Sound(on) => {
                let text = if on { "sound on\n" } else { "sound off\n" };
                self.write(text).await?;
            }
            Command::Pause => self.write("pause\n").await?,
            Command::State => {
                self.write("state\n").await?;
                return self.answer().await.map(Some);
            }
        }
        Ok(None)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Take>> {
        self.take.lock().unwrap_or_else(PoisonError::into_inner)
    }

    async fn write(&mut self, text: &str) -> io::Result<()> {
        self.stdin.write_all(text.as_bytes()).await?;
        self.stdin.flush().await
    }

    async fn touch(&mut self, phase: Phase, x: u32, y: u32) -> io::Result<()> {
        let letter = match phase {
            Phase::Down => 'd',
            Phase::Move => 'm',
            Phase::Up => 'u',
            Phase::Hover => 'h',
        };
        if let Some(take) = &mut *self.lock() {
            take.touch(phase, x, y);
        }
        self.write(&format!("{letter} {x} {y}\n")).await
    }

    async fn key(&mut self, key: &str, down: bool) -> io::Result<()> {
        if let Some(take) = &mut *self.lock() {
            take.key(key, down);
        }
        let command = if down { "kd" } else { "ku" };
        self.write(&format!("{command} {key}\n")).await
    }

    /// Sends the touches and the keys of the replay that come before the next step.
    async fn replay_inputs(&mut self) -> io::Result<()> {
        let now = self.lock().as_ref().map_or(0, |take| take.steps);
        while let Some((take, touch, key)) = &mut self.replay {
            let next = take.touches.get(*touch).copied();
            if let Some(next) = next.filter(|next| next.at <= now) {
                *touch += 1;
                self.touch(next.phase, next.x, next.y).await?;
                continue;
            }
            let press = take.keys.get(*key).cloned();
            if let Some(press) = press.as_ref().filter(|press| press.at <= now) {
                *key += 1;
                self.key(&press.key, press.down).await?;
                continue;
            }
            if next.is_none() && press.is_none() {
                self.replay = None;
            }
            break;
        }
        Ok(())
    }

    /// Goes from one touch or key of the replay to the next.
    async fn skip(&mut self, mut steps: u32) -> io::Result<()> {
        while steps > 0 {
            self.replay_inputs().await?;
            let now = self.lock().as_ref().map_or(0, |take| take.steps);
            let next = self.replay.as_ref().and_then(|(take, touch, key)| {
                let touch = take.touches.get(*touch).map(|touch| touch.at);
                let key = take.keys.get(*key).map(|press| press.at);
                touch.into_iter().chain(key).min()
            });
            let some = next.map_or(steps, |at| steps.min(at - now));
            self.write(&format!("f {some}\n")).await?;
            if let Some(take) = &mut *self.lock() {
                take.steps += some;
            }
            self.wait += SKIPPED_STEP * some;
            steps -= some;
        }
        Ok(())
    }

    async fn answer(&mut self) -> io::Result<Event> {
        let answer = read_answer(&mut self.stdout, self.launch.size);
        let answer = tokio::time::timeout(self.wait, answer)
            .await
            .map_err(|_| io::Error::from(io::ErrorKind::TimedOut))??;
        self.wait = ANSWER;
        Ok(match answer {
            Answer::State(state) => Event::State(state),
            Answer::Picture(picture) => {
                self.record(picture.run, picture.run_step);
                Event::Picture(picture)
            }
        })
    }

    /// Follows the game into a run and out of it. Each run of a game has its own seed.
    fn record(&mut self, run: u32, step: u32) {
        let mut take = self.lock();
        if step == 0 {
            *take = None;
        } else if run == self.run
            && let Some(take) = &mut *take
        {
            take.steps = step;
        } else {
            let seed = self
                .launch
                .seed
                .wrapping_add(u64::from(run.saturating_sub(1)));
            let mut new = Take::new(seed, self.launch.size);
            new.steps = step;
            *take = Some(new);
        }
        drop(take);
        self.run = run;
    }
}
