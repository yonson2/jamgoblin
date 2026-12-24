use std::fs;
use std::path::{Path, PathBuf};

use jg_domain::common::{ContentHash, DecisionId, ProjectId, RelPath, TaskId};
use jg_domain::event::{AskAnswer, Event, EventLine};
use jg_domain::note::Point;
use jg_domain::project::Target;
use jg_domain::snapshot::{LogRef, ProjectSnapshot};
use jg_protocol::frame::{FrameError, MAX_FRAME, read_frame, write_frame};
use jg_protocol::paths::{Folders, MAX_SOCKET_PATH, pipe_name, service_socket, unix_socket_path};
use jg_protocol::{
    BUILD, ClientMessage, CommandBody, Login, MAX_BLOB_CHUNK, NewNote, PROTOCOL_VERSION, PlayBuild,
    PushEvent, ReplyBody, ReplyResult, ServiceMessage, Tool, WebBuild,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::io::AsyncWriteExt as _;

fn project() -> ProjectId {
    ProjectId::from_canonical_path("/games/moss-knight")
}

fn line() -> EventLine {
    let text = r#"{"v":0,"ts":"2026-12-16T10:42:07Z","run":"r-art","seq":3,"kind":"state","state":"waiting","reason":"needs a choice","decision":"0003"}"#;
    jg_domain::event::parse_line(&RelPath::new("log.jsonl"), 1, text).unwrap()
}

/// A snapshot with every kind of entry, from a fixture's files, without reading them through jg-store.
fn snapshot() -> ProjectSnapshot {
    use jg_domain::common::Entry;
    use jg_domain::task::parse_task;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/decision-waiting");
    let config_text = fs::read_to_string(root.join("jamgoblin.toml")).unwrap();
    let config_path = RelPath::new("jamgoblin.toml");
    let task_path = RelPath::new(".jamgoblin/tasks/0002-core-movement.md");
    let task_text = fs::read_to_string(root.join(task_path.as_str())).unwrap();
    ProjectSnapshot {
        config: Entry {
            parsed: jg_domain::project::parse_project_config(&config_path, &config_text),
            path: config_path,
        },
        card: None,
        tasks: vec![
            Entry {
                parsed: parse_task(&task_path, &task_text),
                path: task_path.clone(),
            },
            Entry {
                parsed: parse_task(&task_path, "broken"),
                path: task_path,
            },
        ],
        decisions: Vec::new(),
        reviews: Vec::new(),
        versions: Vec::new(),
        assets: Vec::new(),
        runs: Vec::new(),
        chat: Vec::new(),
        checks: Vec::new(),
        game_preview: Some(jg_domain::common::ContentHash::of(b"preview")),
    }
}

async fn round_trip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(message: &T) {
    let (mut a, mut b) = tokio::io::duplex(64 * 1024);
    let (sent, got) = tokio::join!(write_frame(&mut a, message), read_frame::<_, T>(&mut b));
    sent.unwrap();
    assert_eq!(got.unwrap().as_ref(), Some(message));
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "one of each message")]
async fn every_client_message_round_trips() {
    let p = project();
    let clients = [
        ClientMessage::Hello {
            protocol_version: PROTOCOL_VERSION,
            client_build: BUILD.into(),
            director_token: Some("ab".repeat(32)),
            session_token: None,
        },
        ClientMessage::Command {
            id: 1,
            body: CommandBody::OpenProject {
                path: PathBuf::from("/games/moss-knight"),
            },
        },
        ClientMessage::Command {
            id: 2,
            body: CommandBody::Subscribe { project: p.clone() },
        },
        ClientMessage::Command {
            id: 3,
            body: CommandBody::Unsubscribe { project: p.clone() },
        },
        ClientMessage::Command {
            id: 4,
            body: CommandBody::ReadLog {
                project: p.clone(),
                log: LogRef::Run("r-art".parse().unwrap()),
                from: 0,
                max: 50,
            },
        },
        ClientMessage::Command {
            id: 5,
            body: CommandBody::ReadBlob {
                project: p.clone(),
                path: RelPath::new("game/a.png"),
                offset: 0,
                len: 1024,
            },
        },
        ClientMessage::Command {
            id: 6,
            body: CommandBody::Decide {
                project: p.clone(),
                decision: DecisionId(3),
                choice: "Soft clay".into(),
            },
        },
        ClientMessage::Command {
            id: 7,
            body: CommandBody::SendChat {
                project: p.clone(),
                text: "Hi".into(),
                note: Some(Box::new(NewNote {
                    point: Point {
                        thing: Some("Knight".into()),
                        x: 1,
                        y: 2,
                        size: (390, 844),
                        step: 60,
                        version: None,
                    },
                    picture: vec![0, 255],
                    take: "{}".into(),
                })),
            },
        },
        ClientMessage::Command {
            id: 8,
            body: CommandBody::Approve {
                project: p.clone(),
                task: TaskId(5),
            },
        },
        ClientMessage::Command {
            id: 9,
            body: CommandBody::MakeGame {
                draft: p.clone(),
                parent: PathBuf::from("/games"),
            },
        },
        ClientMessage::Command {
            id: 10,
            body: CommandBody::Export {
                project: p.clone(),
                target: Target::Web,
            },
        },
        ClientMessage::Command {
            id: 30,
            body: CommandBody::Play {
                project: p.clone(),
                version: Some(3),
            },
        },
        ClientMessage::Command {
            id: 21,
            body: CommandBody::KeepVersion {
                project: p.clone(),
                version: 4,
            },
        },
        ClientMessage::Command {
            id: 22,
            body: CommandBody::GoToVersion {
                project: p.clone(),
                version: 3,
            },
        },
        ClientMessage::Command {
            id: 11,
            body: CommandBody::JgTools,
        },
        ClientMessage::Command {
            id: 12,
            body: CommandBody::JgCall {
                tool: "checkpoint".into(),
                args: serde_json::json!({ "message": "It jumps" }),
            },
        },
        ClientMessage::Command {
            id: 13,
            body: CommandBody::AnswerAsk {
                project: p.clone(),
                run: "r-art".parse().unwrap(),
                ask: "a1".into(),
                answer: AskAnswer::AllowOnce,
            },
        },
        ClientMessage::Command {
            id: 14,
            body: CommandBody::StopRun {
                project: p.clone(),
                run: "r-art".parse().unwrap(),
            },
        },
        ClientMessage::Command {
            id: 15,
            body: CommandBody::ResumeRun {
                project: p.clone(),
                run: "r-art".parse().unwrap(),
            },
        },
        ClientMessage::Command {
            id: 16,
            body: CommandBody::PauseAll,
        },
        ClientMessage::Command {
            id: 17,
            body: CommandBody::LogIn {
                runtime: "codex".into(),
            },
        },
        ClientMessage::Command {
            id: 18,
            body: CommandBody::UseAgent {
                runtime: "codex".into(),
            },
        },
        ClientMessage::Command {
            id: 23,
            body: CommandBody::LeaveOut {
                project: p.clone(),
                task: TaskId(5),
            },
        },
        ClientMessage::Command {
            id: 24,
            body: CommandBody::AnswerRights {
                project: p.clone(),
                media: RelPath::new("game/a.png"),
                yours: true,
            },
        },
        ClientMessage::Command {
            id: 25,
            body: CommandBody::Rest { rests: true },
        },
    ];
    for message in &clients {
        round_trip(message).await;
    }
}

#[tokio::test]
#[expect(clippy::too_many_lines, reason = "one of each message")]
async fn every_service_message_round_trips() {
    let p = project();
    let date = jg_domain::common::parse_date("2026-12-16").unwrap();
    let services = [
        ServiceMessage::Welcome {
            protocol_version: PROTOCOL_VERSION,
            service_build: BUILD.into(),
        },
        ServiceMessage::VersionMismatch { expected: 0 },
        ServiceMessage::Reply {
            id: 1,
            result: ReplyResult::Ok(ReplyBody::Done),
        },
        ServiceMessage::Reply {
            id: 1,
            result: ReplyResult::Ok(ReplyBody::Opened { project: p.clone() }),
        },
        ServiceMessage::Reply {
            id: 1,
            result: ReplyResult::Ok(ReplyBody::Created {
                project: p.clone(),
                path: PathBuf::from("/games/moss-knight"),
            }),
        },
        ServiceMessage::Reply {
            id: 2,
            result: ReplyResult::Ok(ReplyBody::LogLines {
                lines: vec![line()],
            }),
        },
        ServiceMessage::Reply {
            id: 3,
            result: ReplyResult::Ok(ReplyBody::BlobChunk {
                bytes: vec![0, 1, 2, 255],
                total_len: 4,
                content_hash: ContentHash::of(&[0, 1, 2, 255]),
            }),
        },
        ServiceMessage::Reply {
            id: 12,
            result: ReplyResult::Ok(ReplyBody::Tools {
                tools: vec![Tool {
                    name: "checkpoint".into(),
                    description: "Saves".into(),
                    input_schema: serde_json::json!({ "type": "object" }),
                }],
            }),
        },
        ServiceMessage::Reply {
            id: 13,
            result: ReplyResult::Ok(ReplyBody::Text {
                text: "Saved.".into(),
            }),
        },
        ServiceMessage::Reply {
            id: 4,
            result: ReplyResult::Rejected {
                reason: "read-only".into(),
            },
        },
        ServiceMessage::Reply {
            id: 5,
            result: ReplyResult::Error {
                message: "disk".into(),
            },
        },
        ServiceMessage::Push(PushEvent::Snapshot {
            project: p.clone(),
            snapshot: Box::new(snapshot()),
        }),
        ServiceMessage::Push(PushEvent::RunEvent {
            project: p.clone(),
            log: LogRef::Chat(date),
            index: Some(3),
            line: line(),
        }),
        ServiceMessage::Push(PushEvent::RunEvent {
            project: p.clone(),
            log: LogRef::Run("r-art".parse().unwrap()),
            index: None,
            line: EventLine {
                event: Event::TextDelta { text: "Hel".into() },
                ..line()
            },
        }),
        ServiceMessage::Push(PushEvent::RuntimeStatus {
            runtime: "claude-code".into(),
            installed: true,
            version: Some("2.1.0".into()),
        }),
        ServiceMessage::Push(PushEvent::AgentTools {
            uses: Some("codex".into()),
            logins: [("codex".to_owned(), Login::In)].into(),
            rests: true,
        }),
        ServiceMessage::Push(PushEvent::ServiceNotice {
            text: "Hello".into(),
        }),
        ServiceMessage::Push(PushEvent::WebBuild {
            project: p.clone(),
            build: WebBuild::Building { line: None },
        }),
        ServiceMessage::Push(PushEvent::WebBuild {
            project: p.clone(),
            build: WebBuild::Ready {
                folder: PathBuf::from("/exports/1"),
                run: Some("r-art".parse().unwrap()),
            },
        }),
        ServiceMessage::Push(PushEvent::WebBuild {
            project: p.clone(),
            build: WebBuild::Failed {
                reason: "error".into(),
            },
        }),
        ServiceMessage::Push(PushEvent::PlayBuild {
            project: p.clone(),
            version: Some(3),
            build: PlayBuild::Ready {
                program: PathBuf::from("/plays/1/game"),
                denied: vec![PathBuf::from("/home/.ssh")],
                version: Some(3),
            },
        }),
        ServiceMessage::Push(PushEvent::ReplayRestart { project: p }),
    ];
    for message in &services {
        round_trip(message).await;
    }
}

#[tokio::test]
async fn the_largest_blob_chunk_fits_in_a_frame() {
    let bytes = vec![0xAB; MAX_BLOB_CHUNK as usize];
    let message = ServiceMessage::Reply {
        id: u64::MAX,
        result: ReplyResult::Ok(ReplyBody::BlobChunk {
            content_hash: ContentHash::of(&bytes),
            total_len: u64::MAX,
            bytes,
        }),
    };
    assert!(serde_json::to_vec(&message).unwrap().len() < MAX_FRAME);
    let (mut a, mut b) = tokio::io::duplex(4 * 1024 * 1024);
    let (sent, got) = tokio::join!(
        write_frame(&mut a, &message),
        read_frame::<_, ServiceMessage>(&mut b)
    );
    sent.unwrap();
    assert_eq!(got.unwrap(), Some(message));
}

#[tokio::test]
async fn an_oversized_frame_is_rejected() {
    let (mut a, mut b) = tokio::io::duplex(64);
    a.write_all(&(u32::try_from(MAX_FRAME).unwrap() + 1).to_le_bytes())
        .await
        .unwrap();
    let got = read_frame::<_, ClientMessage>(&mut b).await;
    assert!(matches!(got, Err(FrameError::TooLarge(_))), "{got:?}");

    let big = "x".repeat(MAX_FRAME);
    let (mut a, _b) = tokio::io::duplex(64);
    let sent = write_frame(&mut a, &big).await;
    assert!(matches!(sent, Err(FrameError::TooLarge(_))), "{sent:?}");
}

#[tokio::test]
async fn a_truncated_frame_is_an_error() {
    for bytes in [&[5u8, 0][..], &[5, 0, 0, 0, b'{', b'"'][..]] {
        let (mut a, mut b) = tokio::io::duplex(64);
        a.write_all(bytes).await.unwrap();
        drop(a);
        let got = read_frame::<_, ClientMessage>(&mut b).await;
        assert!(matches!(got, Err(FrameError::Truncated)), "{got:?}");
    }
}

#[tokio::test]
async fn a_closed_connection_and_bad_json() {
    let (a, mut b) = tokio::io::duplex(64);
    drop(a);
    assert!(matches!(
        read_frame::<_, ClientMessage>(&mut b).await,
        Ok(None)
    ));

    let (mut a, mut b) = tokio::io::duplex(64);
    a.write_all(&[2, 0, 0, 0, b'{', b'}']).await.unwrap();
    assert!(matches!(
        read_frame::<_, ClientMessage>(&mut b).await,
        Err(FrameError::Json(_))
    ));
}

#[test]
fn socket_names_differ_by_build_and_home() {
    let a = Folders::new(Some(PathBuf::from("/home/a/jg")));
    let b = Folders::new(Some(PathBuf::from("/home/b/jg")));
    assert_ne!(service_socket(&a, "1.0.0"), service_socket(&a, "1.0.1"));
    assert_ne!(service_socket(&a, "1.0.0"), service_socket(&b, "1.0.0"));
    assert_eq!(a.runtime, PathBuf::from("/home/a/jg/run"));
    assert_eq!(a.logs, PathBuf::from("/home/a/jg/logs"));

    assert_eq!(
        unix_socket_path(&a.runtime, "1.0.0"),
        PathBuf::from("/home/a/jg/run/service-1.0.0.sock")
    );
    assert_ne!(pipe_name(&a.data, "1.0.0"), pipe_name(&b.data, "1.0.0"));
    assert!(pipe_name(&a.data, "1.0.0").starts_with(r"\\.\pipe\jamgoblin-1.0.0-"));
    assert!(service_socket(&a, "1.0.0").to_string().contains("1.0.0"));
}

#[test]
fn a_long_home_gets_a_short_socket_path() {
    let long = PathBuf::from(format!("/home/{}/jg", "x".repeat(120)));
    let path = unix_socket_path(&Folders::new(Some(long.clone())).runtime, "1.0.0");
    assert!(
        path.as_os_str().len() <= MAX_SOCKET_PATH,
        "{}",
        path.display()
    );
    assert!(path.starts_with("/tmp"));
    let other = unix_socket_path(&Folders::new(Some(long.join("y"))).runtime, "1.0.0");
    assert_ne!(path, other);
}

#[test]
fn user_folders_exist_as_paths() {
    let folders = Folders::new(None);
    for folder in [
        &folders.runtime,
        &folders.config,
        &folders.logs,
        &folders.data,
        &folders.versions,
    ] {
        assert!(folder.is_absolute(), "{}", folder.display());
    }
}
