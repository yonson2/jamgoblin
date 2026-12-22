//! Runs fake agent CLIs in the real run sandbox.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use jg_domain::event::{Event, Outcome, Role};
use jg_drivers::{Session, SessionSpec, Tools};
use jg_sandbox::{SandboxSpec, Status};
use tempfile::TempDir;

struct Rig {
    temp: TempDir,
    spec: SessionSpec,
}

/// A CLI that runs `script`. `None` when the sandbox does not work here.
async fn rig(script: &str) -> Option<Rig> {
    let status = jg_sandbox::check().await;
    if status != Status::Ready {
        assert!(
            std::env::var_os("JG_SANDBOX_REQUIRED").is_none(),
            "{status:?}"
        );
        eprintln!("skipped: {status:?}");
        return None;
    }
    let temp = tempfile::tempdir().unwrap();
    let folder = temp.path().canonicalize().unwrap();
    let program = folder.join("claude");
    std::fs::write(&program, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let spec = SessionSpec {
        program,
        role: Role::Producer,
        task: None,
        folder: folder.clone(),
        instructions: "Be Pec.".into(),
        prompt: "Hello, Pec".into(),
        model: None,
        effort: None,
        resume: None,
        tools: Tools {
            program: "jamgoblin-mcp".into(),
            socket: "s".into(),
            token: "t".into(),
        },
        env: Vec::new(),
        sandbox: SandboxSpec {
            writable: vec![folder.clone()],
            marker: folder.join("run-marker"),
            ..SandboxSpec::default()
        },
        temp: folder,
    };
    Some(Rig { temp, spec })
}

fn transcript(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/_transcripts/claude")
        .join(name)
        .canonicalize()
        .unwrap()
}

async fn last(session: &mut Session) -> (Outcome, Option<String>) {
    let mut last = None;
    while let Some(event) = session.next().await {
        last = Some(event);
    }
    match last {
        Some(Event::RunEnded { outcome, reason }) => (outcome, reason),
        other => panic!("{other:?}"),
    }
}

/// The CLI gets the prompt on stdin, and can save its session after the result.
#[tokio::test]
async fn a_turn_ends_and_the_cli_exits_by_itself() {
    let file = transcript("producer.jsonl");
    let script = format!(
        "read -r line; echo \"$line\" > \"$TMPDIR/prompt\"; cat '{}'; cat > /dev/null; \
         sleep 0.3; echo saved > \"$TMPDIR/saved\"",
        file.display()
    );
    let Some(rig) = rig(&script).await else {
        return;
    };
    let mut session = Session::start(&rig.spec).await.unwrap();
    assert_eq!(last(&mut session).await, (Outcome::Done, None));
    assert_eq!(session.next().await, None);
    session.end().await;
    let prompt = std::fs::read_to_string(rig.temp.path().join("prompt")).unwrap();
    assert!(prompt.contains("Hello, Pec"), "{prompt}");
    assert!(rig.temp.path().join("saved").is_file());
}

#[tokio::test]
async fn a_stop_interrupts_the_turn() {
    let file = transcript("interrupted.jsonl");
    let script = format!(
        "read -r prompt; head -n 5 '{0}'; read -r stop; \
         case \"$stop\" in *interrupt*) tail -n +6 '{0}';; esac",
        file.display()
    );
    let Some(rig) = rig(&script).await else {
        return;
    };
    let mut session = Session::start(&rig.spec).await.unwrap();
    while !matches!(session.next().await.unwrap(), Event::ToolCall { .. }) {}
    session.stop(Outcome::Paused).await;
    assert_eq!(last(&mut session).await, (Outcome::Paused, None));
    session.end().await;
}

#[tokio::test]
async fn a_cli_that_does_not_listen_is_stopped() {
    let Some(rig) = rig("sleep 60").await else {
        return;
    };
    let start = Instant::now();
    let mut session = Session::start(&rig.spec).await.unwrap();
    session.stop(Outcome::Cancelled).await;
    assert_eq!(last(&mut session).await, (Outcome::Cancelled, None));
    session.end().await;
    assert!(start.elapsed() < Duration::from_secs(30));
}

#[tokio::test]
async fn a_cli_that_fails_says_why() {
    let Some(rig) = rig("echo 'the flag is unknown' >&2; exit 1").await else {
        return;
    };
    let mut session = Session::start(&rig.spec).await.unwrap();
    let (outcome, reason) = last(&mut session).await;
    assert_eq!(outcome, Outcome::Failed);
    assert_eq!(reason.as_deref(), Some("the flag is unknown"));
    session.end().await;
}
