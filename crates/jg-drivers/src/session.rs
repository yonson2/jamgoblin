//! A running agent CLI.

use std::collections::VecDeque;
use std::fs;
use std::process::Stdio;
use std::time::Duration;

use anyhow::{Context as _, Result};
use jg_domain::event::{Event, Outcome};
use jg_sandbox::RunChild;
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader, Lines};
use tokio::process::{ChildStderr, ChildStdin, ChildStdout};
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::{SessionSpec, claude};

/// How long the CLI gets to end its turn after a stop.
const STOP_LIMIT: Duration = Duration::from_secs(5);
/// How long the CLI gets to exit after its turn.
const EXIT_LIMIT: Duration = Duration::from_secs(5);
/// The end of the CLI's error output that goes into the reason of a failed run.
const REASON_CHARS: usize = 500;

pub struct Session {
    run: RunChild,
    /// Open until the turn ends: the CLI exits when it closes.
    stdin: Option<ChildStdin>,
    stdout: Lines<BufReader<ChildStdout>>,
    stderr: Option<JoinHandle<String>>,
    reader: claude::Reader,
    events: VecDeque<Event>,
    /// Set by [`Session::stop`]: how the run ends, and when the CLI must have ended its turn.
    stop: Option<(Outcome, Instant)>,
    ended: bool,
}

impl Session {
    /// Starts the CLI and gives it the prompt.
    pub async fn start(spec: &SessionSpec) -> Result<Self> {
        let sandbox = claude::sandbox(spec);
        let args = claude::args(spec)?;
        let args: Vec<_> = args.iter().map(AsRef::as_ref).collect();
        let mut command = jg_sandbox::command(&sandbox, &spec.program, &args);
        command.env_clear();
        for name in jg_sandbox::ENVIRONMENT.iter().chain(claude::ENVIRONMENT) {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        command
            .env("TMPDIR", &spec.temp)
            .env("TEMP", &spec.temp)
            .env("TMP", &spec.temp)
            .env(claude::TEMP, &spec.temp)
            .envs(claude::SETTINGS.iter().copied())
            .envs(spec.env.iter().map(|(name, value)| (name, value)))
            .current_dir(&spec.folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut run = RunChild::spawn(&sandbox, command)
            .with_context(|| format!("cannot start {}", spec.program.display()))?;
        let stdout = run.child.stdout.take().context("no output")?;
        let stderr = run.child.stderr.take().context("no error output")?;
        let mut session = Self {
            stdin: run.child.stdin.take(),
            run,
            stdout: BufReader::new(stdout).lines(),
            stderr: Some(tokio::spawn(read_all(stderr))),
            reader: claude::Reader::new(spec),
            events: VecDeque::new(),
            stop: None,
            ended: false,
        };
        session.send(&claude::prompt(&spec.prompt)).await;
        Ok(session)
    }

    /// The next event. The last one is `RunEnded`, then `None`. Dropping the future loses nothing.
    pub async fn next(&mut self) -> Option<Event> {
        loop {
            if let Some(event) = self.events.pop_front() {
                return Some(event);
            }
            if self.ended {
                return None;
            }
            let line = match self.stop {
                Some((_, limit)) => tokio::time::timeout_at(limit, self.stdout.next_line())
                    .await
                    .unwrap_or(Ok(None)),
                None => self.stdout.next_line().await,
            };
            if let Ok(Some(line)) = line {
                for event in self.reader.line(&line) {
                    self.push(event);
                }
            } else {
                let reason = self.last_words().await;
                self.push(Event::RunEnded {
                    outcome: Outcome::Failed,
                    reason: Some(reason),
                });
            }
        }
    }

    /// Asks the CLI to end its turn now. The run then ends with `outcome`, also when the CLI does
    /// not listen.
    pub async fn stop(&mut self, outcome: Outcome) {
        if self.stop.is_none() && !self.ended {
            self.stop = Some((outcome, Instant::now() + STOP_LIMIT));
            self.send(claude::INTERRUPT).await;
        }
    }

    /// Lets the CLI save its session and exit, then stops every process that is left.
    pub async fn end(mut self) {
        self.stdin = None;
        let _ = tokio::time::timeout(EXIT_LIMIT, self.run.child.wait()).await;
        self.run.end().await;
    }

    fn push(&mut self, event: Event) {
        let event = match (event, self.stop) {
            (Event::RunEnded { .. }, Some((outcome, _))) => Event::RunEnded {
                outcome,
                reason: None,
            },
            (event, _) => event,
        };
        if matches!(event, Event::RunEnded { .. }) {
            self.ended = true;
            self.stdin = None;
        }
        self.events.push_back(event);
    }

    /// A failed write means that the CLI has ended. `next` finds that out, with the reason.
    async fn send(&mut self, line: &str) {
        if let Some(stdin) = &mut self.stdin {
            let _ = stdin.write_all(line.as_bytes()).await;
            let _ = stdin.write_all(b"\n").await;
            let _ = stdin.flush().await;
        }
    }

    /// Why the CLI ended without a result: the end of its error output.
    async fn last_words(&mut self) -> String {
        let said = match self.stderr.take() {
            // A process that the CLI left behind can hold the stream open.
            Some(stderr) => tokio::time::timeout(Duration::from_secs(1), stderr)
                .await
                .ok()
                .and_then(Result::ok)
                .unwrap_or_default(),
            None => String::new(),
        };
        let said = said.trim();
        let skip = said.chars().count().saturating_sub(REASON_CHARS);
        if said.is_empty() {
            "the agent tool stopped without an answer".to_owned()
        } else {
            said.chars().skip(skip).collect()
        }
    }
}

async fn read_all(mut stream: ChildStderr) -> String {
    let mut bytes = Vec::new();
    let _ = stream.read_to_end(&mut bytes).await;
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Writes a file that only this run uses, and returns its path.
pub(crate) fn write_temp(spec: &SessionSpec, name: &str, text: &str) -> Result<std::ffi::OsString> {
    let path = spec.temp.join(name);
    fs::write(&path, text).with_context(|| format!("cannot write {}", path.display()))?;
    Ok(path.into_os_string())
}
