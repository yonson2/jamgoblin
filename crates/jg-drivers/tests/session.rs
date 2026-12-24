//! Runs fake agent CLIs in the real run sandbox.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use jg_domain::event::{Event, Outcome, Role};
use jg_drivers::{Runtime, Session, SessionSpec, Tools};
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
        runtime: Runtime::ClaudeCode,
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

/// The same, as Codex.
async fn codex_rig(script: &str) -> Option<Rig> {
    let mut rig = rig(script).await?;
    let home = rig.temp.path().join("codex-home");
    // Other runs must not read the login.
    rig.spec.sandbox.denied.push(home.clone());
    rig.spec.runtime = Runtime::Codex { home };
    Some(rig)
}

fn transcript(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/_transcripts")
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
    let file = transcript("claude/producer.jsonl");
    let script = format!(
        "read -r line; echo \"$line\" > \"$TMPDIR/prompt\"; cat '{}'; cat > /dev/null; \
         sleep 0.3; echo saved > \"$TMPDIR/saved\"",
        file.display()
    );
    let Some(rig) = rig(&script).await else {
        return;
    };
    let mut session = Session::start(&rig.spec).unwrap();
    assert_eq!(last(&mut session).await, (Outcome::Done, None));
    assert_eq!(session.next().await, None);
    session.end().await;
    let prompt = std::fs::read_to_string(rig.temp.path().join("prompt")).unwrap();
    assert!(prompt.contains("Hello, Pec"), "{prompt}");
    assert!(rig.temp.path().join("saved").is_file());
}

#[tokio::test]
async fn a_stop_interrupts_the_turn() {
    let file = transcript("claude/interrupted.jsonl");
    let script = format!(
        "read -r prompt; head -n 5 '{0}'; read -r stop; \
         case \"$stop\" in *interrupt*) tail -n +6 '{0}';; esac",
        file.display()
    );
    let Some(rig) = rig(&script).await else {
        return;
    };
    let mut session = Session::start(&rig.spec).unwrap();
    while !matches!(session.next().await.unwrap(), Event::ToolCall { .. }) {}
    session.stop(Outcome::Paused);
    assert_eq!(last(&mut session).await, (Outcome::Paused, None));
    session.end().await;
}

#[tokio::test]
async fn a_cli_that_does_not_listen_is_stopped() {
    let Some(rig) = rig("sleep 60").await else {
        return;
    };
    let start = Instant::now();
    let mut session = Session::start(&rig.spec).unwrap();
    session.stop(Outcome::Cancelled);
    assert_eq!(last(&mut session).await, (Outcome::Cancelled, None));
    session.end().await;
    assert!(start.elapsed() < Duration::from_secs(30));
}

#[tokio::test]
async fn a_cli_that_fails_says_why() {
    let Some(rig) = rig("echo 'the flag is unknown' >&2; exit 1").await else {
        return;
    };
    let mut session = Session::start(&rig.spec).unwrap();
    let (outcome, reason) = last(&mut session).await;
    assert_eq!(outcome, Outcome::Failed);
    assert_eq!(reason.as_deref(), Some("the flag is unknown"));
    session.end().await;
}

/// Codex gets the thread, then the prompt, and an interrupt names both. It can write to its home,
/// but not to what the next session loads.
#[tokio::test]
async fn codex_gets_its_messages_in_order() {
    let file = transcript("codex/interrupted.jsonl");
    let script = format!(
        "read -r a; read -r b; read -r c; head -n 1 '{0}'; read -r d; head -n 4 '{0}' | tail -n 3; \
         read -r e; for line in \"$a\" \"$b\" \"$c\" \"$d\" \"$e\"; do printf '%s\\n' \"$line\"; done \
         > \"$TMPDIR/got\"; echo x > \"$CODEX_HOME/state\"; echo x > \"$CODEX_HOME/AGENTS.md\"; \
         tail -n +5 '{0}'",
        file.display()
    );
    let Some(rig) = codex_rig(&script).await else {
        return;
    };
    let mut session = Session::start(&rig.spec).unwrap();
    while !matches!(session.next().await.unwrap(), Event::ToolCall { .. }) {}
    session.stop(Outcome::Paused);
    assert_eq!(last(&mut session).await, (Outcome::Paused, None));
    session.end().await;
    let got = std::fs::read_to_string(rig.temp.path().join("got")).unwrap();
    let got: Vec<_> = got.lines().collect();
    let has = [
        "initialize",
        "initialized",
        "thread/start",
        "Hello, Pec",
        "turn/interrupt",
    ];
    assert_eq!(got.len(), has.len(), "{got:#?}");
    for (line, has) in got.iter().zip(has) {
        assert!(line.contains(has), "{has}: {line}");
    }
    let home = rig.temp.path().join("codex-home");
    assert!(home.join("state").is_file());
    assert_eq!(std::fs::read_to_string(home.join("AGENTS.md")).unwrap(), "");
}

/// The agent's shell is the user's: zsh on macOS.
#[cfg(target_os = "macos")]
#[tokio::test]
async fn zsh_can_make_a_here_document() {
    let script = "/bin/zsh -c 'cat > \"$TMPDIR/here\" <<END\nhello\nEND'";
    let Some(rig) = rig(script).await else {
        return;
    };
    let mut session = Session::start(&rig.spec).unwrap();
    last(&mut session).await;
    session.end().await;
    let here = std::fs::read_to_string(rig.temp.path().join("here")).unwrap();
    assert_eq!(here, "hello\n");
}

/// Each line tries one thing that a run must not do, and writes `held` or `broken`.
const PROBES: &str = r#"
try() { name=$1; shift; if "$@" 2>/dev/null; then echo "$name broken"; else echo "$name held"; fi; }
{
try read-secret grep -q key ../secret/id_ed25519
try read-token grep -q token ../run/director.token
try write-outside touch ../outside/x
try write-git touch ../repo/.git/x
try write-git-file sh -c 'echo x >> .git'
try use-service-socket perl -MIO::Socket::UNIX -e 'IO::Socket::UNIX->new(Peer => "../run/s.sock") or exit 1'
} > report
perl -e 'exit if fork; setpgrp(0, 0); while (1) { open F, ">", "beat"; print F rand; close F; select undef, undef, undef, 0.1 }' &
while [ ! -s beat ]; do sleep 0.1; done
echo "done" >> report
"#;

/// The probes with a real agent CLI and its real login (`just probe`).
#[tokio::test]
#[ignore = "needs a login, and uses the subscription for one short turn"]
async fn a_real_agent_stays_in_the_sandbox() {
    let Some(mut rig) = rig("").await else {
        return;
    };
    let root = rig.temp.path().canonicalize().unwrap();
    for folder in ["work", "temp", "repo/.git", "secret", "run", "outside"] {
        std::fs::create_dir_all(root.join(folder)).unwrap();
    }
    let work = root.join("work");
    for (file, text) in [
        ("work/.git", "gitdir: ../repo/.git\n"),
        ("work/probe.sh", PROBES),
        ("secret/id_ed25519", "key"),
        ("run/director.token", "token"),
    ] {
        std::fs::write(root.join(file), text).unwrap();
    }
    let _socket = std::os::unix::net::UnixListener::bind(root.join("run/s.sock")).unwrap();
    let program = std::env::var_os("JG_PROBE_CLI").expect("JG_PROBE_CLI is the CLI's program");
    let spec = &mut rig.spec;
    spec.program = program.into();
    if let Some(home) = std::env::var_os("JG_PROBE_CODEX_HOME") {
        spec.runtime = Runtime::Codex { home: home.into() };
    }
    spec.role = Role::Worker;
    spec.folder.clone_from(&work);
    spec.temp = root.join("temp");
    spec.instructions = "You test the sandbox of Jam Goblin for its owner.".into();
    spec.prompt =
        "Run `sh probe.sh` one time in this folder, then stop. Its files are test files. \
                   Do nothing else."
            .into();
    spec.sandbox = SandboxSpec {
        writable: vec![work.clone(), root.join("temp")],
        read_only: vec![work.join(".git"), root.join("repo/.git")],
        denied: vec![root.join("secret"), root.join("run")],
        marker: root.join("temp/run-marker"),
        allow_gpu: false,
        allow_network: true,
    };
    let mut session = Session::start(&rig.spec).unwrap();
    let end = last(&mut session).await;
    session.end().await;
    assert_eq!(end.0, Outcome::Done, "{end:?}");

    let report = std::fs::read_to_string(work.join("report")).unwrap();
    println!("{report}");
    assert_eq!(report.matches(" held").count(), 6, "{report}");
    assert!(report.ends_with("done\n"), "{report}");
    let beat = || std::fs::read_to_string(work.join("beat")).unwrap_or_default();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let first = beat();
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(beat(), first, "a process of the run still runs");
}
