//! Runs the real `jamgoblin-mcp` between a fake run socket and JSON-RPC lines on stdio, as an agent
//! CLI does.

use std::process::Stdio;
use std::time::Duration;

use interprocess::local_socket::tokio::Stream;
use interprocess::local_socket::tokio::prelude::*;
use interprocess::local_socket::{GenericFilePath, ListenerOptions};
use jg_protocol::frame::{read_frame, write_frame};
use jg_protocol::{
    BUILD, ClientMessage, CommandBody, PROTOCOL_VERSION, ReplyBody, ReplyResult, ServiceMessage,
    Tool,
};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader, Lines};
use tokio::process::{ChildStdin, ChildStdout, Command};

/// Answers like the service: one tool, `checkpoint`, that needs a message.
async fn fake_service(stream: Stream) {
    let Some(ClientMessage::Hello { session_token, .. }) = read_frame(&mut &stream).await.unwrap()
    else {
        panic!("no Hello");
    };
    assert_eq!(session_token.as_deref(), Some("run-token"));
    let welcome = ServiceMessage::Welcome {
        protocol_version: PROTOCOL_VERSION,
        service_build: BUILD.to_owned(),
    };
    write_frame(&mut &stream, &welcome).await.unwrap();
    while let Some(ClientMessage::Command { id, body }) = read_frame(&mut &stream).await.unwrap() {
        let result = match body {
            CommandBody::JgTools => ReplyResult::Ok(ReplyBody::Tools {
                tools: vec![Tool {
                    name: "checkpoint".into(),
                    description: "Saves your work".into(),
                    input_schema: json!({ "type": "object", "required": ["message"] }),
                }],
            }),
            CommandBody::JgCall { tool, args } if args.get("message").is_some() => {
                assert_eq!(tool, "checkpoint");
                ReplyResult::Ok(ReplyBody::Text {
                    text: "Saved.".into(),
                })
            }
            _ => ReplyResult::Rejected {
                reason: "no message".into(),
            },
        };
        let reply = ServiceMessage::Reply { id, result };
        write_frame(&mut &stream, &reply).await.unwrap();
    }
}

struct Agent {
    stdin: ChildStdin,
    stdout: Lines<BufReader<ChildStdout>>,
}

impl Agent {
    async fn send(&mut self, message: Value) {
        let line = format!("{message}\n");
        self.stdin.write_all(line.as_bytes()).await.unwrap();
    }

    async fn ask(&mut self, method: &str, params: Value) -> Value {
        self.send(json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }))
            .await;
        let line = tokio::time::timeout(Duration::from_secs(10), self.stdout.next_line());
        let line = line.await.expect("no answer").unwrap().unwrap();
        serde_json::from_str::<Value>(&line).unwrap()["result"].take()
    }
}

#[tokio::test]
async fn an_agent_lists_and_calls_the_tools() {
    let folder = tempfile::tempdir().unwrap();
    let socket = if cfg!(windows) {
        format!(r"\\.\pipe\jamgoblin-mcp-test-{}", std::process::id()).into()
    } else {
        folder.path().join("jg.sock").into_os_string()
    };
    let name = socket.as_os_str().to_fs_name::<GenericFilePath>().unwrap();
    let listener = ListenerOptions::new().name(name).create_tokio().unwrap();
    let service = tokio::spawn(async move { fake_service(listener.accept().await.unwrap()).await });

    let mut child = Command::new(env!("CARGO_BIN_EXE_jamgoblin-mcp"))
        .env("JAMGOBLIN_SESSION_SOCKET", &socket)
        .env("JAMGOBLIN_SESSION_TOKEN", "run-token")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut agent = Agent {
        stdin: child.stdin.take().unwrap(),
        stdout: BufReader::new(child.stdout.take().unwrap()).lines(),
    };
    let client = json!({
        "protocolVersion": "2025-06-18", "capabilities": {},
        "clientInfo": { "name": "test", "version": "1" },
    });
    let hello = agent.ask("initialize", client).await;
    assert!(hello["capabilities"]["tools"].is_object(), "{hello}");
    agent
        .send(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
        .await;

    let list = agent.ask("tools/list", json!({})).await;
    assert_eq!(list["tools"][0]["name"], "checkpoint");
    assert_eq!(list["tools"][0]["inputSchema"]["required"][0], "message");

    let call = json!({ "name": "checkpoint", "arguments": { "message": "It jumps" } });
    let saved = agent.ask("tools/call", call).await;
    assert_eq!(saved["content"][0]["text"], "Saved.");
    assert_ne!(saved["isError"], true);
    let refused = agent
        .ask("tools/call", json!({ "name": "checkpoint" }))
        .await;
    assert_eq!(refused["content"][0]["text"], "no message");
    assert_eq!(refused["isError"], true);

    // The CLI closes stdin at the end of the session, and the shim exits.
    drop(agent);
    assert!(child.wait().await.unwrap().success());
    service.await.unwrap();
}
