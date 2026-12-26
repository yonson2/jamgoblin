//! A running agent CLI.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::fs;
use std::process::Stdio;
use std::time::Duration;

use anyhow::{Context as _, Result};
use jg_domain::event::{Event, Outcome};
use jg_sandbox::{RunChild, SandboxSpec};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader, Lines};
use tokio::process::{ChildStderr, ChildStdin, ChildStdout};
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::{Runtime, SessionSpec, claude, codex};

/// How long the CLI gets to end its turn after a stop.
const STOP_LIMIT: Duration = Duration::from_secs(5);
/// How long the CLI gets to exit after its turn.
const EXIT_LIMIT: Duration = Duration::from_secs(5);
/// The end of the CLI's error output that goes into the reason of a failed run.
const REASON_CHARS: usize = 500;
const SUMMARY_CHARS: usize = 200;

/// How a driver starts its CLI.
pub(crate) struct Start {
    pub args: Vec<OsString>,
    /// The CLI's own variables.
    pub env: Vec<(&'static str, OsString)>,
    /// The run's sandbox, plus what the CLI itself must write.
    pub sandbox: SandboxSpec,
    /// The first lines for the CLI.
    pub lines: Vec<String>,
    pub reader: Box<dyn Reader>,
}

/// Turns the CLI's output lines into events.
pub(crate) trait Reader: Send {
    /// What the CLI must get as an answer goes into `send`.
    fn read(&mut self, line: &str, send: &mut Vec<String>) -> Vec<Event>;

    /// The line that ends the turn. With `None`, the reader sends it when the turn has begun.
    fn interrupt(&mut self) -> Option<String>;
}

pub struct Session {
    run: RunChild,
    /// Open until the turn ends: the CLI exits when it closes.
    stdin: Option<mpsc::UnboundedSender<String>>,
    stdout: Lines<BufReader<ChildStdout>>,
    stderr: Option<JoinHandle<String>>,
    reader: Box<dyn Reader>,
    events: VecDeque<Event>,
    /// Set by [`Session::stop`]: how the run ends, and when the CLI must have ended its turn.
    stop: Option<(Outcome, Instant)>,
    ended: bool,
}

impl Session {
    /// Starts the CLI and gives it the prompt.
    pub fn start(spec: &SessionSpec) -> Result<Self> {
        let start = match &spec.runtime {
            Runtime::ClaudeCode => claude::start(spec)?,
            Runtime::Codex { home } => codex::start(spec, home)?,
        };
        let args: Vec<_> = start.args.iter().map(AsRef::as_ref).collect();
        let mut command = jg_sandbox::command(&start.sandbox, &spec.program, &args);
        command.env_clear();
        for name in jg_sandbox::ENVIRONMENT {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        command
            .env("TMPDIR", &spec.temp)
            // zsh writes here-documents to `/tmp/zsh*`, which the sandbox closes.
            .env("TMPPREFIX", spec.temp.join("zsh"))
            .env("TEMP", &spec.temp)
            .env("TMP", &spec.temp)
            .envs(start.env)
            .envs(spec.env.iter().map(|(name, value)| (name, value)))
            .current_dir(&spec.folder)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut run = RunChild::spawn(&start.sandbox, command)
            .with_context(|| format!("cannot start {}", spec.program.display()))?;
        let stdout = run.child.stdout.take().context("no output")?;
        let stderr = run.child.stderr.take().context("no error output")?;
        let stdin = run.child.stdin.take().context("no input")?;
        let (lines, written) = mpsc::unbounded_channel();
        tokio::spawn(write_all(stdin, written));
        let session = Self {
            stdin: Some(lines),
            run,
            stdout: BufReader::new(stdout).lines(),
            stderr: Some(tokio::spawn(read_all(stderr))),
            reader: start.reader,
            events: VecDeque::new(),
            stop: None,
            ended: false,
        };
        session.send(start.lines);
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
                let mut answers = Vec::new();
                let events = self.reader.read(&line, &mut answers);
                self.send(answers);
                for event in events {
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
    pub fn stop(&mut self, outcome: Outcome) {
        if self.stop.is_none() && !self.ended {
            self.stop = Some((outcome, Instant::now() + STOP_LIMIT));
            let interrupt = self.reader.interrupt();
            self.send(interrupt);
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

    fn send(&self, lines: impl IntoIterator<Item = String>) {
        if let Some(stdin) = &self.stdin {
            for line in lines {
                let _ = stdin.send(line);
            }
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

/// Its own task, so a session that nobody reads at the moment still gets every line whole. A failed
/// write means that the CLI has ended: `next` finds that out, with the reason.
async fn write_all(mut stdin: ChildStdin, mut lines: mpsc::UnboundedReceiver<String>) {
    while let Some(line) = lines.recv().await {
        let line = format!("{line}\n");
        if stdin.write_all(line.as_bytes()).await.is_err() || stdin.flush().await.is_err() {
            return;
        }
    }
}

async fn read_all(mut stream: ChildStderr) -> String {
    let mut bytes = Vec::new();
    let _ = stream.read_to_end(&mut bytes).await;
    String::from_utf8_lossy(&bytes).into_owned()
}

/// Writes a file that only this run uses, and returns its path.
pub(crate) fn write_temp(spec: &SessionSpec, name: &str, text: &str) -> Result<OsString> {
    let path = spec.temp.join(name);
    fs::write(&path, text).with_context(|| format!("cannot write {}", path.display()))?;
    Ok(path.into_os_string())
}

pub(crate) fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

/// What a tool call is about: the first field that says it.
pub(crate) fn about(input: &Value) -> String {
    let fields = [
        "file_path",
        "command",
        "pattern",
        "url",
        "query",
        "title",
        "summary",
        "message",
        "check",
        "note",
        "reason",
        "task",
        "path",
    ];
    let about = fields.iter().find_map(|field| input[*field].as_str());
    about.map_or_else(|| found(input).unwrap_or_default(), str::to_owned)
}

/// The findings of a review, one in a line.
fn found(input: &Value) -> Option<String> {
    let findings = input["findings"].as_array()?;
    let lines = findings.iter().map(|finding| {
        let [weight, what] = ["weight", "text"].map(|field| text(&finding[field]));
        format!("{weight}: {what}")
    });
    let lines = lines.collect::<Vec<_>>().join("\n");
    Some(if lines.is_empty() {
        "Found no problem".to_owned()
    } else {
        lines
    })
}

/// All that a tool call does: a command, a change of a file, or the text fields of another tool.
pub(crate) fn whole(input: &Value) -> String {
    if let Some(command) = input["command"].as_str() {
        return command.to_owned();
    }
    if let (Some(old), Some(new)) = (input["old_string"].as_str(), input["new_string"].as_str()) {
        let old = old.lines().map(|line| format!("- {line}"));
        let new = new.lines().map(|line| format!("+ {line}"));
        return old.chain(new).collect::<Vec<_>>().join("\n");
    }
    if let Some(found) = found(input) {
        return format!("{found}\n\nNot checked: {}", text(&input["not_checked"]));
    }
    let fields: Vec<_> = input
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, value)| Some((name, value.as_str()?)))
        .collect();
    match fields.as_slice() {
        [(_, only)] => (*only).to_owned(),
        fields => {
            let lines = fields.iter().map(|(name, text)| format!("{name}: {text}"));
            lines.collect::<Vec<_>>().join("\n")
        }
    }
}

/// `text`, when it says more than its `summary`.
pub(crate) fn more(text: &str, summary: &str) -> Option<String> {
    let text = text.trim();
    (!text.is_empty() && text != summary).then(|| text.to_owned())
}

/// Shows paths from `folder`. On Windows a shell command can have either separator.
pub(crate) fn inside(text: &str, folder: &str) -> String {
    ['/', '\\'].iter().fold(text.to_owned(), |text, separator| {
        text.replace(&format!("{folder}{separator}"), "")
    })
}

/// The first line, cut to a length that fits the run log.
pub(crate) fn short(text: &str) -> String {
    let line = text.trim().lines().next().unwrap_or_default();
    if line.chars().count() <= SUMMARY_CHARS {
        return line.to_owned();
    }
    let mut line: String = line.chars().take(SUMMARY_CHARS).collect();
    line.push('…');
    line
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_review_says_what_it_found() {
        let finding = json!({ "weight": "must", "text": "It falls" });
        let review = json!({ "findings": [finding], "not_checked": "The boss" });
        assert_eq!(about(&review), "must: It falls");
        assert_eq!(whole(&review), "must: It falls\n\nNot checked: The boss");
        let review = json!({ "findings": [], "not_checked": "The boss" });
        assert_eq!(about(&review), "Found no problem");
    }
}
