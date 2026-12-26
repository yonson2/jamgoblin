//! The run recorder: numbers a run's events, joins its text pieces into one message per turn,
//! removes secrets, appends each line to the run's log, and pushes it to the subscribed apps.

use std::borrow::Cow;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};

use jg_domain::SCHEMA_VERSION;
use jg_domain::common::{ContentHash, DateTime, ProjectId, RunId, format_date};
use jg_domain::event::{Event, EventLine};
use jg_domain::snapshot::LogRef;
use jg_protocol::PushEvent;
use jg_store::StoreError;
use regex::Regex;
use serde_json::Value;
use time::OffsetDateTime;
use time::macros::format_description;
use tokio::sync::broadcast;

use crate::new_game::PACK_VERSION;

const REMOVED: &str = "[removed]";
/// The role of a message joined from an agent's text pieces.
const AGENT: &str = "agent";
/// How much of a command or an answer a log keeps.
const DETAIL_CHARS: usize = 6000;

/// Known key formats, in order: private key blocks, `sk-` (Anthropic, `OpenAI`, `OpenRouter`),
/// GitHub, AWS access key ids, Google, `ElevenLabs` and fal. Keys with no known format
/// (`PixelLab`, Suno) are removed by value, from the environment.
static KEY_FORMATS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?s)-----BEGIN [A-Z ]*PRIVATE KEY-----.*?-----END [A-Z ]*PRIVATE KEY-----",
        r"|\bsk-[A-Za-z0-9_-]{20,}",
        r"|\bgh[pousr]_[A-Za-z0-9]{36,}",
        r"|\bgithub_pat_[A-Za-z0-9_]{22,}",
        r"|\b(?:AKIA|ASIA)[0-9A-Z]{16}\b",
        r"|\bAIza[0-9A-Za-z_-]{35}",
        r"|\bsk_[0-9a-f]{48}\b",
        r"|\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}:[0-9a-f]{32}\b",
    ))
    .expect("the key formats are a valid regex")
});

/// What the recorder removes before it writes a line.
pub struct Secrets {
    /// Longest first, so a value that holds another is removed whole.
    values: Vec<String>,
}

impl Secrets {
    /// The values of the service's environment variables whose names say they hold a key.
    pub fn from_env() -> Self {
        Self::new(
            std::env::vars()
                .filter(|(name, _)| holds_key(name))
                .map(|(_, value)| value),
        )
    }

    /// Values shorter than 8 characters are too common to remove.
    pub fn new(values: impl IntoIterator<Item = String>) -> Self {
        let mut values: Vec<String> = values
            .into_iter()
            .filter(|value| value.chars().count() >= 8)
            .collect();
        values.sort();
        values.dedup();
        values.sort_by_key(|value| std::cmp::Reverse(value.len()));
        Self { values }
    }

    pub fn scrub_text<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let mut text = KEY_FORMATS.replace_all(text, REMOVED);
        for value in &self.values {
            if text.contains(value.as_str()) {
                text = Cow::Owned(text.replace(value.as_str(), REMOVED));
            }
        }
        text
    }

    /// Scrubs every text field of the event.
    pub fn scrub(&self, event: Event) -> Event {
        let Ok(mut value) = serde_json::to_value(&event) else {
            return event;
        };
        self.scrub_value(&mut value);
        serde_json::from_value(value).unwrap_or(Event::Unknown {
            raw: REMOVED.to_owned(),
        })
    }

    pub fn scrub_value(&self, value: &mut Value) {
        match value {
            Value::String(text) => {
                if let Cow::Owned(scrubbed) = self.scrub_text(text) {
                    *text = scrubbed;
                }
            }
            Value::Array(items) => items.iter_mut().for_each(|item| self.scrub_value(item)),
            Value::Object(fields) => fields.values_mut().for_each(|item| self.scrub_value(item)),
            _ => {}
        }
    }
}

/// The start and the end of a long text: an error is often at the end.
fn cut(text: &str) -> String {
    let count = text.chars().count();
    if count <= DETAIL_CHARS {
        return text.to_owned();
    }
    let start: String = text.chars().take(DETAIL_CHARS / 3).collect();
    let end: String = text.chars().skip(count - DETAIL_CHARS * 2 / 3).collect();
    format!("{start}\n[…]\n{end}")
}

fn holds_key(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    ["KEY", "TOKEN", "SECRET", "PASSWORD"]
        .iter()
        .any(|word| name.contains(word))
}

/// The content hash of each file the service wrote last. The watcher ignores a change to such a
/// file while the file still has that hash.
#[derive(Clone, Default)]
pub struct OwnWrites(Arc<Mutex<HashMap<PathBuf, ContentHash>>>);

impl OwnWrites {
    /// Adds the line to a log. Returns the line's index: two runs can write to one chat log, so
    /// only the file knows it.
    fn append(&self, path: &Path, line: &EventLine) -> Result<u32, StoreError> {
        let mut writes = self.lock();
        jg_store::append(path, line)?;
        let text = fs::read_to_string(path)?;
        let lines = text.lines().count();
        writes.insert(path.to_path_buf(), ContentHash::of(text.as_bytes()));
        Ok(u32::try_from(lines).unwrap_or(u32::MAX).saturating_sub(1))
    }

    pub fn is_own(&self, path: &Path) -> bool {
        let Some(hash) = self.lock().get(path).cloned() else {
            return false;
        };
        fs::read(path).is_ok_and(|bytes| ContentHash::of(&bytes) == hash)
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<PathBuf, ContentHash>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Records one run, to its own log or to the chat log of its start day.
pub struct Recorder {
    project: ProjectId,
    log: LogRef,
    path: PathBuf,
    run: RunId,
    next_seq: u64,
    turn: String,
    secrets: Arc<Secrets>,
    events: broadcast::Sender<PushEvent>,
    own_writes: OwnWrites,
}

pub struct Sinks {
    pub project: ProjectId,
    pub secrets: Arc<Secrets>,
    pub events: broadcast::Sender<PushEvent>,
    pub own_writes: OwnWrites,
}

impl Recorder {
    /// A run log is `.jamgoblin/runs/<start>-<run>.jsonl`. A chat log is
    /// `.jamgoblin/chat/<date>.jsonl`, and new lines go after the lines it has.
    pub fn new(
        root: &Path,
        run: RunId,
        chat: bool,
        start: DateTime,
        sinks: Sinks,
    ) -> Result<Self, StoreError> {
        let start = start.to_offset(time::UtcOffset::UTC);
        let (log, path) = if chat {
            let path = root
                .join(".jamgoblin/chat")
                .join(format!("{}.jsonl", format_date(start.date())));
            (LogRef::Chat(start.date()), path)
        } else {
            let start = start
                .format(format_description!(
                    "[year]-[month]-[day]T[hour]-[minute]-[second]Z"
                ))
                .unwrap_or_default();
            let path = root
                .join(".jamgoblin/runs")
                .join(format!("{start}-{run}.jsonl"));
            (LogRef::Run(run.clone()), path)
        };
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        Ok(Self {
            project: sinks.project,
            log,
            path,
            run,
            next_seq: 1,
            turn: String::new(),
            secrets: sinks.secrets,
            events: sinks.events,
            own_writes: sinks.own_writes,
        })
    }

    /// Goes on with a run that has `lines` lines in its log.
    pub fn reopen(path: PathBuf, log: LogRef, run: RunId, lines: u64, sinks: Sinks) -> Self {
        Self {
            project: sinks.project,
            log,
            path,
            run,
            next_seq: lines + 1,
            turn: String::new(),
            secrets: sinks.secrets,
            events: sinks.events,
            own_writes: sinks.own_writes,
        }
    }

    /// A text piece is pushed at once and kept for the turn's message. Any other event ends the
    /// turn first. A `message` replaces the pieces, because it holds the whole turn.
    pub fn record(&mut self, event: Event) -> Result<(), StoreError> {
        match event {
            Event::TextDelta { text } => {
                self.turn.push_str(&text);
                let line = self.line(self.secrets.scrub(Event::TextDelta { text }));
                self.push(None, line);
                Ok(())
            }
            Event::Message { .. } => {
                self.turn.clear();
                self.write(event)
            }
            event => {
                self.end_turn()?;
                self.write(event)
            }
        }
    }

    /// Writes the joined text pieces as one `message`, if there are any.
    pub fn end_turn(&mut self) -> Result<(), StoreError> {
        if self.turn.is_empty() {
            return Ok(());
        }
        let text = std::mem::take(&mut self.turn);
        self.write(Event::Message {
            role: AGENT.to_owned(),
            text,
            note: None,
        })
    }

    fn write(&mut self, event: Event) -> Result<(), StoreError> {
        let mut event = self.secrets.scrub(event);
        // After the scrub: half a key looks like no key.
        if let Event::ToolCall { detail, .. } | Event::ToolResult { detail, .. } = &mut event {
            *detail = detail.take().map(|detail| cut(&detail));
        }
        if let Event::RunStarted { pack, .. } = &mut event {
            *pack = Some(PACK_VERSION.to_owned());
        }
        let line = self.line(event);
        let index = self.own_writes.append(&self.path, &line)?;
        self.push(Some(index), line);
        self.next_seq += 1;
        Ok(())
    }

    /// A text piece has the `seq` of the message that will hold it.
    fn line(&self, event: Event) -> EventLine {
        EventLine {
            v: SCHEMA_VERSION,
            ts: OffsetDateTime::now_utc()
                .replace_nanosecond(0)
                .unwrap_or(OffsetDateTime::UNIX_EPOCH),
            run: self.run.clone(),
            seq: self.next_seq,
            event,
        }
    }

    fn push(&self, index: Option<u32>, line: EventLine) {
        let _ = self.events.send(PushEvent::RunEvent {
            project: self.project.clone(),
            log: self.log.clone(),
            index,
            line,
        });
    }
}

#[cfg(test)]
mod tests {
    use jg_domain::event::{Role, parse_line};
    use time::macros::datetime;

    use super::*;

    struct Rig {
        _dir: tempfile::TempDir,
        root: PathBuf,
        events: broadcast::Receiver<PushEvent>,
        own_writes: OwnWrites,
        recorder: Recorder,
    }

    fn rig() -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        let (sender, events) = broadcast::channel(64);
        let own_writes = OwnWrites::default();
        let sinks = Sinks {
            project: ProjectId::from_canonical_path("/game"),
            secrets: Arc::new(Secrets::new([
                "pixellab-0123456789".to_owned(),
                "short".to_owned(),
            ])),
            events: sender,
            own_writes: own_writes.clone(),
        };
        let run = "r-1".parse().unwrap();
        let start = datetime!(2026-12-16 10:42:07.5 UTC);
        let recorder = Recorder::new(&root, run, false, start, sinks).unwrap();
        Rig {
            _dir: dir,
            root,
            events,
            own_writes,
            recorder,
        }
    }

    fn started() -> Event {
        Event::RunStarted {
            task: None,
            role: Role::Worker,
            runtime: "claude-code".into(),
            runtime_version: "2.1.0".into(),
            model: "m".into(),
            effort: None,
            session: None,
            pack: Some(PACK_VERSION.into()),
        }
    }

    fn delta(text: &str) -> Event {
        Event::TextDelta { text: text.into() }
    }

    fn lines(path: &Path) -> Vec<EventLine> {
        let name = jg_domain::common::RelPath::new("log");
        fs::read_to_string(path)
            .unwrap()
            .lines()
            .zip(1..)
            .map(|(text, no)| parse_line(&name, no, text).unwrap())
            .collect()
    }

    fn pushed(events: &mut broadcast::Receiver<PushEvent>) -> Vec<(Option<u32>, u64, Event)> {
        std::iter::from_fn(|| events.try_recv().ok())
            .map(|push| match push {
                PushEvent::RunEvent { index, line, .. } => (index, line.seq, line.event),
                other => panic!("unexpected push {other:?}"),
            })
            .collect()
    }

    #[test]
    fn pieces_become_one_message_per_turn() {
        let mut rig = rig();
        rig.recorder.record(started()).unwrap();
        rig.recorder.record(delta("Hello, ")).unwrap();
        rig.recorder.record(delta("director.")).unwrap();
        rig.recorder
            .record(Event::ToolCall {
                tool: "Bash".into(),
                summary: "ls".into(),
                call_id: "c1".into(),
                detail: None,
            })
            .unwrap();
        rig.recorder.record(delta("Done.")).unwrap();
        rig.recorder.end_turn().unwrap();
        rig.recorder.end_turn().unwrap();

        let path = rig
            .root
            .join(".jamgoblin/runs/2026-12-16T10-42-07Z-r-1.jsonl");
        let written: Vec<_> = lines(&path)
            .into_iter()
            .map(|line| (line.seq, line.event))
            .collect();
        let message = |text: &str| Event::Message {
            role: AGENT.into(),
            text: text.into(),
            note: None,
        };
        assert_eq!(written[0], (1, started()));
        assert_eq!(written[1], (2, message("Hello, director.")));
        assert!(matches!(written[2], (3, Event::ToolCall { .. })));
        assert_eq!(written[3], (4, message("Done.")));
        assert_eq!(written.len(), 4);

        let pushes = pushed(&mut rig.events);
        let shape: Vec<_> = pushes
            .iter()
            .map(|(index, seq, _)| (*index, *seq))
            .collect();
        assert_eq!(
            shape,
            [
                (Some(0), 1),
                (None, 2),
                (None, 2),
                (Some(1), 2),
                (Some(2), 3),
                (None, 4),
                (Some(3), 4)
            ]
        );
        assert!(rig.own_writes.is_own(&path));
        fs::write(&path, "edited by hand\n").unwrap();
        assert!(!rig.own_writes.is_own(&path));
    }

    #[test]
    fn a_message_replaces_the_pieces() {
        let mut rig = rig();
        rig.recorder.record(delta("Hel")).unwrap();
        let whole = Event::Message {
            role: AGENT.into(),
            text: "Hello".into(),
            note: None,
        };
        rig.recorder.record(whole.clone()).unwrap();
        rig.recorder.end_turn().unwrap();
        let path = rig
            .root
            .join(".jamgoblin/runs/2026-12-16T10-42-07Z-r-1.jsonl");
        let written: Vec<_> = lines(&path).into_iter().map(|line| line.event).collect();
        assert_eq!(written, [whole]);
    }

    #[test]
    fn chat_lines_follow_the_lines_already_there() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(".jamgoblin/chat/2026-12-16.jsonl");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "{}\n{}\n").unwrap();
        let (sender, mut events) = broadcast::channel(4);
        let sinks = Sinks {
            project: ProjectId::from_canonical_path("/game"),
            secrets: Arc::new(Secrets::new([])),
            events: sender,
            own_writes: OwnWrites::default(),
        };
        let start = datetime!(2026-12-16 23:00 UTC);
        let mut recorder =
            Recorder::new(dir.path(), "r-2".parse().unwrap(), true, start, sinks).unwrap();
        recorder.record(started()).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap().lines().count(), 3);
        assert_eq!(pushed(&mut events)[0].0, Some(2));
        // Another run wrote a line in the meantime.
        let mut text = fs::read_to_string(&path).unwrap();
        text.push_str("{}\n");
        fs::write(&path, text).unwrap();
        recorder.record(delta("Hi")).unwrap();
        recorder.end_turn().unwrap();
        assert_eq!(pushed(&mut events)[1].0, Some(4));
    }

    #[test]
    fn secrets_are_removed_before_the_write() {
        let mut rig = rig();
        // Made at run time, so the source holds nothing that looks like a real key.
        let hex = "0123456789abcdef";
        let letters = "abcdefghijklmnopqrstuvwxyz0123";
        let keys = [
            format!("sk-ant-api03-{letters}"),
            format!("sk-proj-{letters}"),
            format!("sk-or-v1-{}", hex.repeat(4)),
            format!("gh{}_{letters}456789", 'p'),
            format!("github_{}_11ABCDEFG0123456789_{letters}", "pat"),
            format!("AK{}IOSFODNN7EXAMPLE", "IA"),
            format!("AI{}SyA-{letters}4", "za"),
            format!("sk_{}", hex.repeat(3)),
            format!("01234567-89ab-cdef-0123-456789abcdef:{}", hex.repeat(2)),
            format!(
                "-----BEGIN OPENSSH {0}-----\nb3BlbnNzaA==\n-----END OPENSSH {0}-----",
                "PRIVATE KEY"
            ),
            "pixellab-0123456789".to_owned(),
        ];
        for key in &keys {
            rig.recorder
                .record(Event::ToolResult {
                    call_id: "c1".into(),
                    ok: true,
                    summary: format!("key: {key} end"),
                    // The cut would leave half of the key.
                    detail: Some(format!("{} {key} {}", "a".repeat(1989), "b".repeat(9000))),
                })
                .unwrap();
        }
        rig.recorder
            .record(delta(&format!("my {}", keys[0])))
            .unwrap();
        rig.recorder.end_turn().unwrap();
        let path = rig
            .root
            .join(".jamgoblin/runs/2026-12-16T10-42-07Z-r-1.jsonl");
        let text = fs::read_to_string(&path).unwrap();
        for key in &keys {
            assert!(!text.contains(key.lines().next().unwrap()), "{key}");
        }
        assert_eq!(text.matches("[removed]").count(), 2 * keys.len() + 1);
        for (_, _, event) in pushed(&mut rig.events) {
            assert!(!format!("{event:?}").contains("sk-ant"), "{event:?}");
        }
    }

    #[test]
    fn key_names_are_found() {
        for name in [
            "PIXELLAB_TOKEN",
            "fal_key",
            "AWS_SECRET_ACCESS_KEY",
            "DB_PASSWORD",
        ] {
            assert!(holds_key(name), "{name}");
        }
        for name in ["PATH", "HOME", "JAMGOBLIN_HOME"] {
            assert!(!holds_key(name), "{name}");
        }
        assert_eq!(Secrets::from_env().scrub_text("git status"), "git status");
    }

    #[test]
    fn plain_text_is_kept() {
        let secrets = Secrets::new(["short".to_owned()]);
        for text in [
            "sk-learn is short",
            "a short note",
            "git status",
            "task-0001",
        ] {
            assert_eq!(secrets.scrub_text(text), text);
        }
    }
}
