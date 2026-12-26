//! Codex, through `codex app-server`. The messages and the settings were checked with 0.179.0 on
//! macOS (m2 plan, file 30).

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use anyhow::{Context as _, Result, bail};
use jg_domain::common::{DateTime, TaskId};
use jg_domain::event::{Event, Outcome, Role};
use serde_json::{Map, Value, json};
use tokio::process::Command;

use crate::session::{Reader, Start, about, inside, more, short, text, whole};
use crate::{CODEX, SessionSpec};

const HOME: &str = "CODEX_HOME";
/// The settings of Jam Goblin's own Codex home. They turn off what loads instructions or programs
/// of the user, and the tools that act on the user's account.
const CONFIG: &str = include_str!("codex.toml");
/// What the next session loads, so an agent must not change it. The sandbox can only protect what
/// exists.
const FILES: &[(&str, &str)] = &[
    ("config.toml", CONFIG),
    ("AGENTS.md", ""),
    ("AGENTS.override.md", ""),
    ("hooks.json", "{}"),
];
const FOLDERS: &[&str] = &["agents", "plugins", "prompts", "rules", "skills"];
/// A key in the user's environment is not the login that the director chose here.
const KEYS: &[&str] = &["CODEX_API_KEY", "CODEX_ACCESS_TOKEN", "OPENAI_API_KEY"];
const STATUS_LIMIT: Duration = Duration::from_secs(10);
/// How long the `jg` server gets to start, and one of its tools to answer.
const START_SECS: u32 = 30;
const TOOL_SECS: u32 = 600;
/// Codex reads files only with its shell.
const NO_FILES: &str = "\n# Your tools\n\nHere you have only the `jg` tools. You cannot read the \
                        game's folder: the brief has what you need.\n";

// The ids of the driver's requests.
const INITIALIZE: u64 = 1;
const THREAD: u64 = 2;
const TURN: u64 = 3;
const INTERRUPT: u64 = 4;

/// Makes the folder and its settings.
fn prepare(home: &Path) -> Result<()> {
    let write = || -> io::Result<()> {
        fs::create_dir_all(home)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            // The login is in here.
            fs::set_permissions(home, fs::Permissions::from_mode(0o700))?;
        }
        for folder in FOLDERS {
            fs::create_dir_all(home.join(folder))?;
        }
        for (name, text) in FILES {
            let file = home.join(name);
            if !fs::read_to_string(&file).is_ok_and(|now| now == *text) {
                // A rename, so another session never reads half a file.
                let new = home.join(format!("{name}.{}.new", std::process::id()));
                fs::write(&new, text)?;
                fs::rename(&new, &file)?;
            }
        }
        Ok(())
    };
    write().with_context(|| format!("cannot write {}", home.display()))
}

/// `codex <args>` for the login. It is not a run: the CLI opens the browser of the director.
fn command(program: &Path, home: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(program);
    command.args(args).env(HOME, home).kill_on_drop(true);
    command.stdin(Stdio::null()).stdout(Stdio::null());
    for key in KEYS {
        command.env_remove(key);
    }
    command
}

/// Whether the director has logged in to Codex inside Jam Goblin.
pub async fn is_logged_in(program: &Path, home: &Path) -> bool {
    if !home.is_dir() {
        return false;
    }
    let mut command = command(program, home, &["login", "status"]);
    let status = command.stderr(Stdio::null()).status();
    let status = tokio::time::timeout(STATUS_LIMIT, status).await;
    matches!(status, Ok(Ok(status)) if status.success())
}

/// Runs the CLI's own login, which opens its page in the browser. It returns when the director is
/// done there.
pub async fn log_in(program: &Path, home: &Path) -> Result<()> {
    prepare(home)?;
    let output = command(program, home, &["login"])
        .stderr(Stdio::piped())
        .output()
        .await
        .with_context(|| format!("cannot start {}", program.display()))?;
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        let last = said.lines().rev().find(|line| !line.trim().is_empty());
        bail!("the Codex login failed: {}", short(last.unwrap_or("")));
    }
    Ok(())
}

pub(crate) fn start(spec: &SessionSpec, home: &Path) -> Result<Start> {
    prepare(home)?;
    let mut sandbox = spec.sandbox.clone();
    // The CLI saves its sessions and a new login there.
    sandbox.denied.retain(|path| path != home);
    sandbox.writable.push(home.to_path_buf());
    let loaded = FILES.iter().map(|(name, _)| name).chain(FOLDERS);
    sandbox.read_only.extend(loaded.map(|name| home.join(name)));
    let hello = json!({ "id": INITIALIZE, "method": "initialize", "params": {
        "clientInfo": {
            "name": "jamgoblin",
            "title": "Jam Goblin",
            "version": env!("CARGO_PKG_VERSION"),
        },
        "capabilities": null,
    }});
    Ok(Start {
        args: vec!["app-server".into()],
        env: vec![(HOME, home.as_os_str().to_owned())],
        sandbox,
        lines: vec![
            hello.to_string(),
            json!({ "method": "initialized" }).to_string(),
            thread(spec).to_string(),
        ],
        reader: Box::new(Codex::new(spec)),
    })
}

/// The request that starts the thread, or goes on with one. The token of the run is in here and
/// not in a file, so two runs can use the same home.
fn thread(spec: &SessionSpec) -> Value {
    let producer = spec.role == Role::Producer;
    let worker = spec.role == Role::Worker;
    // Without an entry, Codex trusts the folder by itself, and then loads the game's own settings,
    // hooks and rules.
    let mut trust = Map::new();
    let real = spec.folder.canonicalize().ok();
    for folder in real.iter().chain([&spec.folder]) {
        let folder = folder.display().to_string();
        trust.insert(folder, json!({ "trust_level": "untrusted" }));
    }
    let config = json!({
        "projects": trust,
        "web_search": if worker { "live" } else { "disabled" },
        "features": { "shell_tool": !producer },
        "mcp_servers": { "jg": {
            "command": spec.tools.program,
            "env": {
                "JAMGOBLIN_SESSION_SOCKET": spec.tools.socket,
                "JAMGOBLIN_SESSION_TOKEN": spec.tools.token,
            },
            "required": true,
            // With no approvals, the read-only policy would refuse these tools too.
            "default_tools_approval_mode": "approve",
            "startup_timeout_sec": START_SECS,
            "tool_timeout_sec": TOOL_SECS,
        }},
    });
    let instructions = if producer {
        format!("{}{NO_FILES}", spec.instructions)
    } else {
        spec.instructions.clone()
    };
    let mut params = json!({
        "cwd": spec.folder,
        "model": spec.model,
        "approvalPolicy": "never",
        "sandbox": if producer { "read-only" } else { "danger-full-access" },
        "developerInstructions": instructions,
        "config": config,
    });
    let method = if let Some(session) = &spec.resume {
        params["threadId"] = json!(session);
        "thread/resume"
    } else {
        // Only a worker's sessions are saved.
        params["ephemeral"] = json!(!worker);
        "thread/start"
    };
    json!({ "id": THREAD, "method": method, "params": params })
}

/// The request that starts the turn, without its thread.
fn turn(spec: &SessionSpec) -> Value {
    // The run sandbox holds the worker and the reviewer. Codex's own policy also keeps the producer
    // from its patch tool, which no setting turns off.
    let policy = if spec.role == Role::Producer {
        json!({ "type": "readOnly", "networkAccess": true })
    } else {
        json!({ "type": "externalSandbox", "networkAccess": "enabled" })
    };
    json!({ "id": TURN, "method": "turn/start", "params": {
        "input": [{ "type": "text", "text": spec.prompt, "text_elements": [] }],
        "sandboxPolicy": policy,
        "effort": spec.effort,
    }})
}

/// Turns the messages of the app server into events.
struct Codex {
    role: Role,
    task: Option<TaskId>,
    effort: Option<String>,
    folder: String,
    /// Sent when the thread is there.
    turn: Value,
    /// The ids of the thread and the running turn.
    running: Option<(String, String)>,
    /// A stop came before the turn began.
    stop: bool,
    input_tokens: u64,
    output_tokens: u64,
    /// The windows of the subscription that are used up.
    full: Vec<(Option<DateTime>, &'static str)>,
    unknown: HashSet<String>,
}

impl Reader for Codex {
    fn read(&mut self, line: &str, send: &mut Vec<String>) -> Vec<Event> {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            return Vec::new();
        };
        match (value["method"].as_str(), &value["id"]) {
            (Some(method), Value::Null) => self.notification(method, &value["params"], line, send),
            // The CLI asks for something, for example an approval. Without an answer it waits.
            (Some(method), id) => {
                let error = json!({ "code": -32601, "message": "Jam Goblin does not answer this" });
                send.push(json!({ "id": id, "error": error }).to_string());
                self.unknown(method, line)
            }
            (None, id) => self.reply(id.as_u64(), &value, send),
        }
    }

    fn interrupt(&mut self) -> Option<String> {
        self.stop = true;
        let (thread, turn) = self.running.as_ref()?;
        let params = json!({ "threadId": thread, "turnId": turn });
        let stop = json!({ "id": INTERRUPT, "method": "turn/interrupt", "params": params });
        Some(stop.to_string())
    }
}

impl Codex {
    fn new(spec: &SessionSpec) -> Self {
        Self {
            role: spec.role,
            task: spec.task,
            effort: spec.effort.clone(),
            folder: spec.folder.display().to_string(),
            turn: turn(spec),
            running: None,
            stop: false,
            input_tokens: 0,
            output_tokens: 0,
            full: Vec::new(),
            unknown: HashSet::new(),
        }
    }

    fn reply(&mut self, id: Option<u64>, value: &Value, send: &mut Vec<String>) -> Vec<Event> {
        if let Some(said) = value["error"]["message"].as_str() {
            // The turn can end by itself just before an interrupt.
            if id == Some(INTERRUPT) {
                return Vec::new();
            }
            return vec![failed(said)];
        }
        if id != Some(THREAD) {
            return Vec::new();
        }
        let result = &value["result"];
        let thread = text(&result["thread"]["id"]);
        self.turn["params"]["threadId"] = json!(thread);
        send.push(self.turn.to_string());
        vec![Event::RunStarted {
            task: self.task,
            role: self.role,
            runtime: CODEX.to_owned(),
            runtime_version: text(&result["thread"]["cliVersion"]),
            model: text(&result["model"]),
            effort: self.effort.clone(),
            session: (self.role == Role::Worker).then_some(thread),
            pack: None,
        }]
    }

    fn notification(
        &mut self,
        method: &str,
        params: &Value,
        line: &str,
        send: &mut Vec<String>,
    ) -> Vec<Event> {
        match method {
            "turn/started" => {
                self.running = Some((text(&params["threadId"]), text(&params["turn"]["id"])));
                if self.stop {
                    send.extend(self.interrupt());
                }
                Vec::new()
            }
            "item/agentMessage/delta" => vec![Event::TextDelta {
                text: text(&params["delta"]),
            }],
            "item/started" => self.item(&params["item"], false, line),
            "item/completed" => self.item(&params["item"], true, line),
            "thread/tokenUsage/updated" => {
                // A resumed thread first repeats the usage of its last turn.
                if self
                    .running
                    .as_ref()
                    .is_some_and(|(_, turn)| params["turnId"] == **turn)
                {
                    let last = &params["tokenUsage"]["last"];
                    self.input_tokens += last["inputTokens"].as_u64().unwrap_or_default();
                    self.output_tokens += last["outputTokens"].as_u64().unwrap_or_default();
                }
                Vec::new()
            }
            "account/rateLimits/updated" => {
                self.windows(&params["rateLimits"]);
                Vec::new()
            }
            "turn/completed" => self.end(&params["turn"]),
            // `turn/completed` has the last error too.
            "error" | "warning" | "configWarning" | "deprecationNotice" => Vec::new(),
            _ if [
                "thread/",
                "turn/",
                "item/",
                "account/",
                "mcpServer/",
                "remoteControl/",
                "skills/",
            ]
            .iter()
            .any(|known| method.starts_with(known)) =>
            {
                Vec::new()
            }
            _ => self.unknown(method, line),
        }
    }

    fn item(&mut self, item: &Value, done: bool, line: &str) -> Vec<Event> {
        let kind = item["type"].as_str().unwrap_or_default();
        // The names that the app has words for.
        let (tool, about, whole) = match kind {
            "agentMessage" => {
                let text = text(&item["text"]);
                if !done || text.is_empty() {
                    return Vec::new();
                }
                return vec![Event::Message {
                    role: "agent".to_owned(),
                    text,
                    note: None,
                }];
            }
            "commandExecution" => {
                // `command` has the shell around it.
                let command = match item["commandActions"].as_array().map(Vec::as_slice) {
                    Some([only]) => &only["command"],
                    _ => &item["command"],
                };
                let command = text(command);
                ("Bash".to_owned(), command.clone(), command)
            }
            "fileChange" => {
                let all = |field: &str| -> Vec<&str> {
                    let changes = item["changes"].as_array().into_iter().flatten();
                    changes
                        .filter_map(|change| change[field].as_str())
                        .collect()
                };
                (
                    "Edit".to_owned(),
                    all("path").join(", "),
                    all("diff").join("\n"),
                )
            }
            "mcpToolCall" => {
                let arguments = &item["arguments"];
                (text(&item["tool"]), about(arguments), whole(arguments))
            }
            "webSearch" => ("WebSearch".to_owned(), text(&item["query"]), String::new()),
            "imageView" => ("Read".to_owned(), text(&item["path"]), String::new()),
            "userMessage" | "hookPrompt" | "reasoning" | "plan" | "contextCompaction" | "sleep" => {
                return Vec::new();
            }
            _ => return self.unknown(kind, line),
        };
        let call_id = text(&item["id"]);
        if !done {
            let summary = short(&inside(&about, &self.folder));
            return vec![Event::ToolCall {
                tool,
                detail: more(&inside(&whole, &self.folder), &summary),
                summary,
                call_id,
            }];
        }
        let said = item["error"]["message"]
            .as_str()
            .or(item["result"]["content"][0]["text"].as_str())
            .or(item["aggregatedOutput"].as_str());
        let said = inside(said.unwrap_or_default(), &self.folder);
        let summary = short(&said);
        vec![Event::ToolResult {
            call_id,
            // Only some kinds have a status.
            ok: item["status"].as_str().unwrap_or("completed") == "completed",
            detail: more(&said, &summary),
            summary,
        }]
    }

    fn windows(&mut self, limits: &Value) {
        let windows = [&limits["primary"], &limits["secondary"]].into_iter();
        self.full = windows
            .filter(|window| {
                window["usedPercent"]
                    .as_f64()
                    .is_some_and(|used| used >= 100.0)
            })
            .map(|window| {
                let until = window["resetsAt"].as_i64();
                let name = match window["windowDurationMins"].as_u64() {
                    Some(300) => ": 5-hour limit",
                    Some(10080) => ": weekly limit",
                    _ => "",
                };
                (
                    until.and_then(|at| DateTime::from_unix_timestamp(at).ok()),
                    name,
                )
            })
            .collect();
    }

    fn end(&mut self, turn: &Value) -> Vec<Event> {
        let mut events = vec![Event::Usage {
            input_tokens: self.input_tokens,
            output_tokens: self.output_tokens,
            cost: None,
            plan_window: None,
        }];
        let error = &turn["error"];
        let said = error["message"].as_str();
        let refused = ["httpConnectionFailed", "responseStreamDisconnected"]
            .iter()
            .any(|kind| error["codexErrorInfo"][kind]["httpStatusCode"] == 401);
        let ended = if turn["status"] == "completed" {
            Event::RunEnded {
                outcome: Outcome::Done,
                reason: None,
            }
        } else if error["codexErrorInfo"] == "usageLimitExceeded" {
            // The window that opens last holds the longest.
            let full = self.full.iter().max_by_key(|(until, _)| *until);
            let (until, window) = full.copied().unwrap_or_default();
            let source = format!("Codex subscription{window}");
            events.insert(0, Event::RateLimited { until, source });
            Event::RunEnded {
                outcome: Outcome::Paused,
                reason: None,
            }
        } else if refused || error["codexErrorInfo"] == "unauthorized" {
            failed("Codex is not logged in. Log in again in Settings")
        } else {
            failed(said.unwrap_or("Codex stopped the turn"))
        };
        events.push(ended);
        events
    }

    /// One of each kind is enough to see that the CLI has something new.
    fn unknown(&mut self, kind: &str, line: &str) -> Vec<Event> {
        if self.unknown.insert(kind.to_owned()) {
            let raw = line.to_owned();
            return vec![Event::Unknown { raw }];
        }
        Vec::new()
    }
}

fn failed(reason: &str) -> Event {
    Event::RunEnded {
        outcome: Outcome::Failed,
        reason: Some(short(reason)),
    }
}

#[cfg(test)]
mod tests {
    use jg_sandbox::SandboxSpec;

    use super::*;
    use crate::{Runtime, Tools};

    fn spec(role: Role) -> SessionSpec {
        SessionSpec {
            runtime: Runtime::Codex {
                home: "/data/codex".into(),
            },
            program: "codex".into(),
            role,
            task: None,
            folder: "/game".into(),
            instructions: "Be Pec.".into(),
            prompt: "Hello".into(),
            model: None,
            effort: Some("high".into()),
            resume: None,
            tools: Tools {
                program: "/app/jamgoblin-mcp".into(),
                socket: "/tmp/jg/s/jg.sock".into(),
                token: "run-token".into(),
            },
            env: Vec::new(),
            temp: "/tmp/jg".into(),
            sandbox: SandboxSpec::default(),
        }
    }

    /// The events without the text pieces, and what the driver sent.
    fn read(role: Role, lines: &str) -> (Vec<Event>, Vec<String>) {
        let mut codex = Codex::new(&spec(role));
        let mut sent = Vec::new();
        let events = lines.lines().flat_map(|line| codex.read(line, &mut sent));
        let events = events.filter(|event| !matches!(event, Event::TextDelta { .. }));
        (events.collect(), sent)
    }

    fn ended(outcome: Outcome, reason: Option<&str>) -> Event {
        Event::RunEnded {
            outcome,
            reason: reason.map(str::to_owned),
        }
    }

    #[test]
    fn a_producer_turn() {
        let transcript = include_str!("../../../fixtures/_transcripts/codex/producer.jsonl");
        let (events, sent) = read(Role::Producer, transcript);
        assert!(
            matches!(&events[0], Event::RunStarted { session: None, runtime_version, .. } if runtime_version == "0.179.0"),
            "{events:#?}"
        );
        assert!(
            matches!(&events[1], Event::ToolCall { tool, summary, .. } if tool == "create_task" && summary == "Add a jump")
        );
        assert!(
            matches!(&events[2], Event::ToolResult { ok: true, summary, .. } if summary == "Made T-0001")
        );
        assert!(matches!(&events[3], Event::Message { text, .. } if text.starts_with("Done.")));
        assert!(matches!(
            events[4],
            Event::Usage {
                input_tokens: 240,
                output_tokens: 60,
                ..
            }
        ));
        assert_eq!(events[5..], [ended(Outcome::Done, None)]);
        let turn: Value = serde_json::from_str(&sent[0]).unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(turn["params"]["sandboxPolicy"]["type"], "readOnly");
        assert_eq!(turn["params"]["effort"], "high");
        assert!(turn["params"]["threadId"].is_string());
    }

    #[test]
    fn a_worker_turn() {
        let transcript = include_str!("../../../fixtures/_transcripts/codex/worker.jsonl");
        let (events, _) = read(Role::Worker, transcript);
        assert!(matches!(
            &events[0],
            Event::RunStarted {
                session: Some(_),
                ..
            }
        ));
        let calls: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                Event::ToolCall { tool, summary, .. } => Some((tool.as_str(), summary.as_str())),
                _ => None,
            })
            .collect();
        assert_eq!(
            calls,
            [
                ("Edit", "note.txt"),
                ("Bash", "cat note.txt"),
                ("Bash", "cat missing.txt"),
                ("create_task", "Add a jump"),
            ]
        );
        let failed: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                Event::ToolResult {
                    ok: false, summary, ..
                } => Some(summary.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(failed, ["cat: missing.txt: No such file or directory"]);
    }

    #[test]
    fn a_limit_pauses_the_run() {
        let transcript = include_str!("../../../fixtures/_transcripts/codex/limited.jsonl");
        let (events, _) = read(Role::Worker, transcript);
        let limited = Event::RateLimited {
            until: DateTime::from_unix_timestamp(1_798_358_400).ok(),
            source: "Codex subscription: 5-hour limit".into(),
        };
        assert_eq!(events[1], limited);
        assert_eq!(events.last(), Some(&ended(Outcome::Paused, None)));
    }

    #[test]
    fn an_error_says_why() {
        let lost = r#"{"id":2,"error":{"code":-32600,"message":"no rollout found"}}"#;
        let (events, _) = read(Role::Worker, lost);
        assert_eq!(events, [ended(Outcome::Failed, Some("no rollout found"))]);
        let refused = r#"{"method":"turn/completed","params":{"turn":{"status":"failed","error":{"message":"unexpected status 401","codexErrorInfo":{"httpConnectionFailed":{"httpStatusCode":401}}}}}}"#;
        let (events, _) = read(Role::Worker, refused);
        let reason = "Codex is not logged in. Log in again in Settings";
        assert_eq!(events[1], ended(Outcome::Failed, Some(reason)));
    }

    #[test]
    fn a_stop_before_the_turn_waits_for_it() {
        let mut codex = Codex::new(&spec(Role::Worker));
        assert_eq!(codex.interrupt(), None);
        let mut sent = Vec::new();
        let started = r#"{"method":"turn/started","params":{"threadId":"a","turn":{"id":"b"}}}"#;
        assert_eq!(codex.read(started, &mut sent), []);
        assert!(sent[0].contains("turn/interrupt"), "{sent:?}");
    }

    #[test]
    fn a_new_message_is_kept_once_and_a_request_gets_an_answer() {
        let new = r#"{"method":"hologram/shown","params":{}}"#;
        let (events, sent) = read(Role::Worker, &format!("{new}\n{new}\nnot JSON"));
        assert_eq!(events, [Event::Unknown { raw: new.into() }]);
        assert_eq!(sent, [""; 0]);
        let asks = r#"{"id":7,"method":"item/tool/requestUserInput","params":{}}"#;
        let (_, sent) = read(Role::Worker, asks);
        assert!(
            sent[0].contains(r#""id":7"#) && sent[0].contains("error"),
            "{sent:?}"
        );
    }

    #[test]
    fn the_game_is_not_trusted_and_the_producer_has_no_shell() {
        for role in [Role::Producer, Role::Worker, Role::Reviewer] {
            let mut spec = spec(role);
            let params = thread(&spec)["params"].take();
            let config = &params["config"];
            assert_eq!(config["projects"]["/game"]["trust_level"], "untrusted");
            assert_eq!(config["features"]["shell_tool"], role != Role::Producer);
            assert_eq!(params["ephemeral"], role != Role::Worker);
            assert_eq!(params["approvalPolicy"], "never");
            assert_eq!(params["sandbox"] == "read-only", role == Role::Producer);
            spec.resume = Some("a".into());
            let resumed = thread(&spec);
            assert_eq!(resumed["method"], "thread/resume");
            assert_eq!(resumed["params"]["threadId"], "a");
        }
    }
}
