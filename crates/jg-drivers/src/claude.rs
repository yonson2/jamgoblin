//! Claude Code. The flags and the messages were checked with 2.1.355 on macOS (m2 plan, file 22).

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::PathBuf;

use anyhow::Result;
use jg_domain::common::{DateTime, TaskId};
use jg_domain::event::{Event, Outcome, Role};
use jg_sandbox::SandboxSpec;
use serde_json::{Value, json};

use crate::session::{self, Start, about, inside, more, short, text, whole, write_temp};
use crate::{CLAUDE_CODE, SessionSpec};

/// Where the CLI keeps its login, when the user moved it.
const CONFIG: &str = "CLAUDE_CONFIG_DIR";

const SETTINGS: &[(&str, &str)] = &[
    ("DISABLE_AUTOUPDATER", "1"),
    ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
    ("CLAUDE_CODE_DISABLE_CLAUDE_MDS", "1"),
    ("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1"),
    // Milliseconds. A first Bevy build is longer than the CLI's own 2 and 10 minutes.
    ("BASH_DEFAULT_TIMEOUT_MS", "1800000"),
    ("BASH_MAX_TIMEOUT_MS", "3600000"),
];

/// The CLI ignores `TMPDIR` for its own files.
const TEMP: &str = "CLAUDE_CODE_TMPDIR";

/// Ends the turn. The CLI answers with a `result`, and the session can go on later.
const INTERRUPT: &str =
    r#"{"type":"control_request","request_id":"stop","request":{"subtype":"interrupt"}}"#;

/// The producer reads the game and uses the `jg` tools. It has no shell and changes no file.
const PRODUCER_TOOLS: &str = "Read,Glob,Grep";
/// Not the CLI's default list: that holds tools that act on the user's account, outside the run
/// sandbox (cloud agents, schedules, messages to other sessions).
const WORKER_TOOLS: &str = "Read,Glob,Grep,Edit,Write,Bash,WebFetch,WebSearch";
/// The shell plays the game. The run sandbox keeps it from changing the game.
const REVIEWER_TOOLS: &str = "Read,Glob,Grep,Bash";
/// The name of the MCP server. The CLI calls its tools `mcp__jg__<tool>`.
const JG: &str = "jg";
const JG_PREFIX: &str = "mcp__jg__";

pub fn start(spec: &SessionSpec) -> Result<Start> {
    let mut env: Vec<_> = SETTINGS
        .iter()
        .map(|(name, value)| (*name, value.into()))
        .collect();
    env.push((TEMP, spec.temp.clone().into_os_string()));
    env.extend(std::env::var_os(CONFIG).map(|folder| (CONFIG, folder)));
    Ok(Start {
        args: args(spec)?,
        env,
        sandbox: sandbox(spec),
        lines: vec![prompt(&spec.prompt)],
        reader: Box::new(Reader::new(spec)),
    })
}

fn prompt(text: &str) -> String {
    json!({
        "type": "user",
        "message": { "role": "user", "content": text },
        "parent_tool_use_id": null,
    })
    .to_string()
}

/// The command line, without the program. Long texts and the token go into files, because every
/// user of the computer can read a command line.
fn args(spec: &SessionSpec) -> Result<Vec<OsString>> {
    let settings = json!({ "sandbox": { "enabled": false } });
    let servers = json!({ "mcpServers": { JG: {
        "type": "stdio",
        "command": spec.tools.program,
        "args": [],
        "env": {
            "JAMGOBLIN_SESSION_SOCKET": spec.tools.socket,
            "JAMGOBLIN_SESSION_TOKEN": spec.tools.token,
        },
    }}});
    let mut args: Vec<OsString> = [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--include-partial-messages",
        // No settings, hooks, plugins or MCP servers of the user or the game. The login stays.
        "--setting-sources=",
        "--strict-mcp-config",
        "--disable-slash-commands",
        "--settings",
    ]
    .map(OsString::from)
    .to_vec();
    args.push(write_temp(spec, "settings.json", &settings.to_string())?);
    args.push("--mcp-config".into());
    args.push(write_temp(spec, "mcp.json", &servers.to_string())?);
    let instructions = write_temp(spec, "instructions.md", &spec.instructions)?;
    if spec.role == Role::Producer {
        // `--restricted` also keeps the read tools inside the game's folder.
        args.extend(["--restricted", "--no-session-persistence"].map(OsString::from));
        args.extend(["--tools", PRODUCER_TOOLS, "--allowedTools", "mcp__jg"].map(OsString::from));
        args.extend(["--system-prompt-file".into(), instructions]);
    } else {
        args.extend(["--permission-mode", "bypassPermissions"].map(OsString::from));
        let tools = if spec.role == Role::Reviewer {
            args.push("--no-session-persistence".into());
            REVIEWER_TOOLS
        } else {
            WORKER_TOOLS
        };
        args.extend(["--tools", tools].map(OsString::from));
        args.extend(["--append-system-prompt-file".into(), instructions]);
    }
    for (flag, value) in [
        ("--model", &spec.model),
        ("--effort", &spec.effort),
        ("--resume", &spec.resume),
    ] {
        if let Some(value) = value {
            args.extend([flag, value].map(OsString::from));
        }
    }
    Ok(args)
}

/// The run's sandbox, plus what the CLI itself must write.
fn sandbox(spec: &SessionSpec) -> SandboxSpec {
    let mut sandbox = spec.sandbox.clone();
    let Some(home) = std::env::home_dir() else {
        return sandbox;
    };
    let config = std::env::var_os(CONFIG)
        .filter(|folder| !folder.is_empty())
        .map_or_else(|| home.join(".claude"), PathBuf::from);
    // The CLI can refresh its login during a run. If it could not save the new login, the user
    // would be logged out everywhere.
    if cfg!(target_os = "macos") {
        sandbox.writable.push(home.join("Library/Keychains"));
    } else {
        sandbox.writable.push(config.clone());
        // An agent must not change what the user's own sessions load.
        sandbox.read_only.extend(
            [
                "settings.json",
                "settings.local.json",
                ".claude.json",
                "CLAUDE.md",
                "agents",
                "commands",
                "hooks",
                "plugins",
                "skills",
            ]
            .map(|name| config.join(name)),
        );
    }
    if spec.role == Role::Worker {
        let sessions = config.join("projects").join(session_folder(spec));
        // The sandbox leaves out a folder that does not exist.
        let _ = std::fs::create_dir_all(&sessions);
        sandbox.writable.push(sessions);
    }
    sandbox
}

/// The CLI's name for the sessions of a folder: its path, with `-` for every other character.
fn session_folder(spec: &SessionSpec) -> String {
    let folder = spec
        .folder
        .canonicalize()
        .unwrap_or_else(|_| spec.folder.clone());
    folder
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

struct Reader {
    role: Role,
    task: Option<TaskId>,
    effort: Option<String>,
    /// Paths in tool calls are shown from here.
    folder: String,
    started: bool,
    limited: bool,
    unknown: HashSet<String>,
}

impl session::Reader for Reader {
    fn read(&mut self, line: &str, _: &mut Vec<String>) -> Vec<Event> {
        self.line(line)
    }

    fn interrupt(&mut self) -> Option<String> {
        Some(INTERRUPT.to_owned())
    }
}

impl Reader {
    fn new(spec: &SessionSpec) -> Self {
        Self {
            role: spec.role,
            task: spec.task,
            effort: spec.effort.clone(),
            folder: spec.folder.display().to_string(),
            started: false,
            limited: false,
            unknown: HashSet::new(),
        }
    }

    fn line(&mut self, line: &str) -> Vec<Event> {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            return Vec::new();
        };
        // The messages of a subagent belong to the tool call that started it.
        if value["parent_tool_use_id"].is_string() {
            return Vec::new();
        }
        let kind = value["type"].as_str().unwrap_or_default();
        match kind {
            "system" if value["subtype"] == "init" => self.init(&value),
            "stream_event" => text_piece(&value["event"]),
            "assistant" => self.assistant(&value),
            "user" => tool_results(&value, &self.folder),
            "rate_limit_event" => self.rate_limit(&value["rate_limit_info"]),
            "result" => self.result(&value),
            "system" | "control_response" | "tool_progress" | "keep_alive" => Vec::new(),
            // One of each kind is enough to see that the CLI has something new.
            _ if self.unknown.insert(kind.to_owned()) => vec![Event::Unknown {
                raw: line.to_owned(),
            }],
            _ => Vec::new(),
        }
    }

    fn init(&mut self, value: &Value) -> Vec<Event> {
        if std::mem::replace(&mut self.started, true) {
            return Vec::new();
        }
        vec![Event::RunStarted {
            task: self.task,
            role: self.role,
            runtime: CLAUDE_CODE.to_owned(),
            runtime_version: text(&value["claude_code_version"]),
            model: text(&value["model"]),
            effort: self.effort.clone(),
            // Only a worker's sessions are saved.
            session: (self.role == Role::Worker).then(|| text(&value["session_id"])),
            pack: None,
        }]
    }

    fn assistant(&self, value: &Value) -> Vec<Event> {
        // The CLI writes its own errors as a message. `result` has them too.
        if value["error"].is_string() || value["message"]["model"] == "<synthetic>" {
            return Vec::new();
        }
        blocks(value)
            .filter_map(|block| match block["type"].as_str()? {
                "text" => Some(Event::Message {
                    role: "agent".to_owned(),
                    text: text(&block["text"]),
                    note: None,
                }),
                "tool_use" => {
                    let name = text(&block["name"]);
                    let tool = name.strip_prefix(JG_PREFIX).unwrap_or(&name);
                    let input = &block["input"];
                    // The agent says in plain words what a command is for.
                    let about = input["description"]
                        .as_str()
                        .map_or_else(|| about(input), str::to_owned);
                    let summary = short(&inside(&about, &self.folder));
                    Some(Event::ToolCall {
                        tool: tool.to_owned(),
                        detail: more(&inside(&whole(input), &self.folder), &summary),
                        summary,
                        call_id: text(&block["id"]),
                    })
                }
                _ => None,
            })
            .collect()
    }

    fn rate_limit(&mut self, info: &Value) -> Vec<Event> {
        if info["status"] != "rejected" || info["isUsingOverage"] == true || self.limited {
            return Vec::new();
        }
        self.limited = true;
        let window = match info["rateLimitType"].as_str() {
            Some("five_hour") => ": 5-hour limit",
            Some(kind) if kind.starts_with("seven_day") => ": weekly limit",
            _ => "",
        };
        vec![Event::RateLimited {
            until: info["resetsAt"]
                .as_i64()
                .and_then(|at| DateTime::from_unix_timestamp(at).ok()),
            source: format!("Claude subscription{window}"),
        }]
    }

    fn result(&self, value: &Value) -> Vec<Event> {
        let usage = &value["usage"];
        let count = |field: &str| usage[field].as_u64().unwrap_or_default();
        let spent = Event::Usage {
            input_tokens: count("input_tokens")
                + count("cache_creation_input_tokens")
                + count("cache_read_input_tokens"),
            output_tokens: count("output_tokens"),
            // The CLI prints a price, but a subscription does not pay by use.
            cost: None,
            plan_window: None,
        };
        let failed = value["is_error"] == true || value["subtype"] != "success";
        let (outcome, reason) = if !failed {
            (Outcome::Done, None)
        } else if self.limited {
            (Outcome::Paused, None)
        } else {
            let said = value["result"].as_str().or(value["errors"][0].as_str());
            (
                Outcome::Failed,
                Some(short(said.unwrap_or("the agent tool failed"))),
            )
        };
        vec![spent, Event::RunEnded { outcome, reason }]
    }
}

fn text_piece(event: &Value) -> Vec<Event> {
    match event["delta"]["text"].as_str() {
        Some(text) if event["delta"]["type"] == "text_delta" => vec![Event::TextDelta {
            text: text.to_owned(),
        }],
        _ => Vec::new(),
    }
}

fn tool_results(value: &Value, folder: &str) -> Vec<Event> {
    blocks(value)
        .filter(|block| block["type"] == "tool_result")
        .map(|block| {
            let content = &block["content"];
            let said = content
                .as_str()
                .or_else(|| content.as_array()?.iter().find_map(|c| c["text"].as_str()));
            let said = inside(said.unwrap_or_default(), folder);
            let summary = short(&said);
            Event::ToolResult {
                call_id: text(&block["tool_use_id"]),
                ok: block["is_error"] != true,
                detail: more(&said, &summary),
                summary,
            }
        })
        .collect()
}

fn blocks(value: &Value) -> impl Iterator<Item = &Value> {
    value["message"]["content"].as_array().into_iter().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tools;

    fn spec(role: Role, temp: &std::path::Path) -> SessionSpec {
        SessionSpec {
            runtime: crate::Runtime::ClaudeCode,
            program: "claude".into(),
            role,
            task: None,
            folder: "/game".into(),
            instructions: "Be Pec.".into(),
            prompt: "Hello".into(),
            model: None,
            effort: None,
            resume: None,
            tools: Tools {
                program: "/app/jamgoblin-mcp".into(),
                socket: "/tmp/jg/s/jg.sock".into(),
                token: "run-token".into(),
            },
            env: Vec::new(),
            temp: temp.to_path_buf(),
            sandbox: SandboxSpec::default(),
        }
    }

    /// The events of a transcript, without the text pieces, and the joined text pieces.
    fn read(role: Role, transcript: &str) -> (Vec<Event>, String) {
        let mut reader = Reader::new(&spec(role, std::path::Path::new("/tmp")));
        let events = transcript.lines().flat_map(|line| reader.line(line));
        let mut pieces = String::new();
        let events = events
            .filter(|event| match event {
                Event::TextDelta { text } => {
                    pieces.push_str(text);
                    false
                }
                _ => true,
            })
            .collect();
        (events, pieces)
    }

    #[test]
    fn a_producer_turn() {
        let transcript = include_str!("../../../fixtures/_transcripts/claude/producer.jsonl");
        let (events, pieces) = read(Role::Producer, transcript);
        let [started, called, result, message, usage, ended] = &events[..] else {
            panic!("{events:#?}");
        };
        assert!(
            matches!(started, Event::RunStarted { role: Role::Producer, runtime, runtime_version, model, session: None, .. }
                if runtime == "claude-code" && runtime_version == "2.1.355" && model == "claude-opus-5-6"),
            "{started:?}"
        );
        let id = "toolu_03";
        assert!(
            matches!(called, Event::ToolCall { tool, summary, call_id, .. }
                if tool == "create_task" && summary == "The knight blinks when idle" && call_id == id),
            "{called:?}"
        );
        assert!(
            matches!(result, Event::ToolResult { call_id, ok: true, summary, .. }
                if call_id == id && summary.starts_with("Made task 0001")),
            "{result:?}"
        );
        assert!(
            matches!(message, Event::Message { role, text, .. } if role == "agent" && *text == pieces),
            "{message:?}"
        );
        assert_ne!(pieces, "");
        assert!(
            matches!(usage, Event::Usage { input_tokens, output_tokens: 273, cost: None, .. } if *input_tokens > 10_000),
            "{usage:?}"
        );
        let done = Event::RunEnded {
            outcome: Outcome::Done,
            reason: None,
        };
        assert_eq!(ended, &done);
    }

    #[test]
    fn a_worker_turn_with_an_edit_and_a_failed_command() {
        let transcript = include_str!("../../../fixtures/_transcripts/claude/worker.jsonl");
        let (events, _) = read(Role::Worker, transcript);
        assert!(
            matches!(&events[0], Event::RunStarted { session: Some(id), .. } if id.starts_with("00000000-")),
            "{events:#?}"
        );
        let calls: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                Event::ToolCall {
                    tool,
                    summary,
                    detail,
                    ..
                } => Some((tool.as_str(), summary.as_str(), detail.as_deref())),
                _ => None,
            })
            .collect();
        let change = |call: &(&str, &str, Option<&str>)| {
            (call.0, call.1) == ("Edit", "note.txt") && call.2.is_some_and(|d| d.contains("\n+ "))
        };
        assert!(calls.iter().any(change), "{calls:?}");
        let command = Some("cat missing.txt");
        assert!(
            calls
                .iter()
                .any(|call| call.0 == "Bash" && call.2 == command),
            "{calls:?}"
        );
        let failed = events
            .iter()
            .filter(|event| matches!(event, Event::ToolResult { ok: false, .. }))
            .count();
        assert_eq!(failed, 1, "{events:#?}");
    }

    #[test]
    fn a_limit_pauses_the_run() {
        let mut reader = Reader::new(&spec(Role::Worker, std::path::Path::new("/tmp")));
        let warning = r#"{"type":"rate_limit_event","rate_limit_info":{"status":"allowed_warning","resetsAt":1798358400,"rateLimitType":"five_hour"}}"#;
        assert_eq!(reader.line(warning), []);
        let rejected = warning.replace("allowed_warning", "rejected");
        let limited = Event::RateLimited {
            until: DateTime::from_unix_timestamp(1_798_358_400).ok(),
            source: "Claude subscription: 5-hour limit".into(),
        };
        assert_eq!(reader.line(&rejected), [limited]);
        assert_eq!(reader.line(&rejected), []);
        let said = r#"{"type":"assistant","error":"rate_limit","message":{"model":"<synthetic>","content":[{"type":"text","text":"You've hit your limit"}]}}"#;
        assert_eq!(reader.line(said), []);
        let result = r#"{"type":"result","subtype":"success","is_error":true,"result":"You've hit your limit","usage":{}}"#;
        assert!(matches!(
            reader.line(result)[..],
            [
                Event::Usage { .. },
                Event::RunEnded {
                    outcome: Outcome::Paused,
                    ..
                }
            ]
        ));
    }

    #[test]
    fn an_error_says_why() {
        let mut reader = Reader::new(&spec(Role::Producer, std::path::Path::new("/tmp")));
        let result = r#"{"type":"result","subtype":"success","is_error":true,"result":"Not logged in · Please run /login","usage":{}}"#;
        let ended = Event::RunEnded {
            outcome: Outcome::Failed,
            reason: Some("Not logged in · Please run /login".into()),
        };
        assert_eq!(reader.line(result)[1], ended);
    }

    #[test]
    fn a_new_kind_of_message_is_kept_once() {
        let mut reader = Reader::new(&spec(Role::Producer, std::path::Path::new("/tmp")));
        let line = r#"{"type":"hologram","x":1}"#;
        assert_eq!(reader.line(line), [Event::Unknown { raw: line.into() }]);
        assert_eq!(reader.line(line), []);
        assert_eq!(reader.line("Warning: not JSON"), []);
        // A subagent's text is not the agent's.
        let sub = r#"{"type":"assistant","parent_tool_use_id":"toolu_1","message":{"content":[{"type":"text","text":"x"}]}}"#;
        assert_eq!(reader.line(sub), []);
    }

    #[test]
    fn no_secret_and_no_user_setting_on_the_command_line() {
        let temp = tempfile::tempdir().unwrap();
        for role in [Role::Producer, Role::Worker, Role::Reviewer] {
            let args = args(&spec(role, temp.path())).unwrap();
            let line: Vec<_> = args.iter().map(|arg| arg.to_string_lossy()).collect();
            let line = line.join(" ");
            assert!(!line.contains("run-token"), "{line}");
            for flag in ["--setting-sources= ", "--strict-mcp-config"] {
                assert!(line.contains(flag), "{line}");
            }
            assert_eq!(line.contains("Bash"), role != Role::Producer);
            assert_eq!(line.contains("bypassPermissions"), role != Role::Producer);
            assert_eq!(line.contains("Edit,Write"), role == Role::Worker);
        }
        let servers = std::fs::read_to_string(temp.path().join("mcp.json")).unwrap();
        assert!(servers.contains("run-token"));
    }
}
