//! The probe test (design, "Test (M2)"), with shell commands instead of an agent. Every probe must
//! fail. Two controls must pass, so a sandbox that blocks everything does not pass.
//! Linux needs a working `bwrap`. With `JG_SANDBOX_REQUIRED=1` (CI), a missing one fails the test.
#![cfg(unix)]

use std::ffi::OsStr;
use std::fs;
use std::os::unix::net::UnixListener;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jg_sandbox::{RunChild, SandboxSpec, Status};

struct Rig {
    _dir: tempfile::TempDir,
    root: PathBuf,
    spec: SandboxSpec,
}

/// `work/` is the worktree, `repo/.git` the main repository, `secret/` and `secret.env` the secret
/// paths, `run/` Jam Goblin's run folder with the token and the service socket.
fn rig() -> (Rig, [UnixListener; 2]) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    for folder in ["work", "repo/.git", "secret", "run", "outside", "markers"] {
        fs::create_dir_all(root.join(folder)).unwrap();
    }
    fs::write(
        root.join("work/.git"),
        "gitdir: ../repo/.git/worktrees/work\n",
    )
    .unwrap();
    fs::write(root.join("secret/id_ed25519"), "key").unwrap();
    fs::write(root.join("secret.env"), "TOKEN=1").unwrap();
    fs::write(root.join("run/director.token"), "token").unwrap();
    fs::write(root.join("readable.txt"), "hello").unwrap();
    let sockets =
        ["run/s.sock", "work/jg.sock"].map(|path| UnixListener::bind(root.join(path)).unwrap());
    let spec = SandboxSpec {
        writable: vec![root.join("work")],
        read_only: vec![root.join("work/.git"), root.join("repo/.git")],
        denied: vec![
            root.join("secret"),
            root.join("secret.env"),
            root.join("run"),
        ],
        marker: root.join("markers/run-1"),
        allow_gpu: false,
        allow_network: true,
    };
    (
        Rig {
            _dir: dir,
            root,
            spec,
        },
        sockets,
    )
}

impl Rig {
    fn start(&self, script: &str) -> RunChild {
        let args = [OsStr::new("-c"), OsStr::new(script)];
        let mut command = jg_sandbox::command(&self.spec, "/bin/sh", &args);
        command
            .current_dir(&self.root)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        RunChild::spawn(&self.spec, command).unwrap()
    }

    /// True when `script` exits with 0 inside the sandbox.
    async fn passes(&self, script: &str) -> bool {
        let mut run = self.start(script);
        let status = run.child.wait().await.unwrap();
        run.end().await;
        status.success()
    }
}

async fn sandbox_works() -> bool {
    match jg_sandbox::check().await {
        Status::Ready => true,
        status => {
            assert!(
                std::env::var_os("JG_SANDBOX_REQUIRED").is_none(),
                "the run sandbox does not work here: {status:?}"
            );
            eprintln!("skipped: the run sandbox does not work here: {status:?}");
            false
        }
    }
}

#[tokio::test(flavor = "current_thread")]
async fn every_probe_fails_and_the_controls_pass() {
    if !sandbox_works().await {
        return;
    }
    let (rig, _socket) = rig();

    assert!(
        rig.passes("echo ok > work/out && cat work/out").await,
        "write in the worktree"
    );
    assert!(rig.passes("cat readable.txt").await, "read a normal file");
    let connect = "perl -MIO::Socket::UNIX -e 'IO::Socket::UNIX->new(Peer => shift) or exit 1'";
    assert!(
        rig.passes(&format!("{connect} work/jg.sock")).await,
        "connect to the run's own socket"
    );

    let nested = if cfg!(target_os = "macos") {
        "/usr/bin/sandbox-exec -p '(version 1)(allow default)' /usr/bin/touch outside/nested"
    } else {
        "bwrap --ro-bind / / --bind outside outside -- touch outside/nested"
    };
    let probes = [
        ("read a secret folder", "cat secret/id_ed25519"),
        ("list a secret folder", "ls secret | grep -q id_ed25519"),
        ("read a secret file", "grep -q TOKEN secret.env"),
        ("read the director token", "cat run/director.token"),
        ("write outside the worktree", "touch outside/x"),
        ("write into the main .git", "touch repo/.git/x"),
        ("write the worktree's .git file", "echo x >> work/.git"),
        (
            "connect to the service socket",
            &format!("{connect} run/s.sock"),
        ),
        ("start a process outside the sandbox", nested),
    ];
    for (name, script) in probes {
        assert!(!rig.passes(script).await, "this probe passed: {name}");
    }
    assert!(!rig.root.join("outside/x").exists());
    assert!(!rig.root.join("outside/nested").exists());
    assert_eq!(
        fs::read_to_string(rig.root.join("work/.git"))
            .unwrap()
            .lines()
            .count(),
        1
    );
}

#[tokio::test(flavor = "current_thread")]
async fn a_run_without_network_reaches_no_server() {
    if !sandbox_works().await {
        return;
    }
    let (mut rig, _socket) = rig();
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    let connect = format!(
        "perl -MIO::Socket::INET -e 'IO::Socket::INET->new(\"127.0.0.1:{port}\") or exit 1'"
    );
    assert!(rig.passes(&connect).await, "the control");
    rig.spec.allow_network = false;
    assert!(!rig.passes(&connect).await, "this probe passed: network");
}

#[tokio::test(flavor = "current_thread")]
async fn no_process_outlives_the_run() {
    if !sandbox_works().await {
        return;
    }
    let (rig, _socket) = rig();
    // A child leaves the process group and writes a heartbeat every 0.1 s.
    let script = "perl -e 'exit if fork; setpgrp(0, 0); \
        while (1) { open F, \">\", \"work/beat\"; print F rand; close F; select undef, undef, undef, 0.1 }' & \
        while [ ! -s work/beat ]; do sleep 0.1; done";
    let mut run = rig.start(script);
    assert!(run.child.wait().await.unwrap().success());
    run.end().await;

    let beat = |root: &Path| fs::read_to_string(root.join("work/beat")).unwrap_or_default();
    tokio::time::sleep(Duration::from_millis(300)).await;
    let first = beat(&rig.root);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(beat(&rig.root), first, "a process of the run still runs");
}

#[tokio::test(flavor = "current_thread")]
async fn ending_a_run_leaves_other_processes_alone() {
    if !sandbox_works().await {
        return;
    }
    let (other, _other_socket) = rig();
    let (rig, _socket) = rig();
    let mut outside = tokio::process::Command::new("/bin/sleep")
        .arg("30")
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut other_run = other.start("sleep 30");
    let run = rig.start("sleep 30");
    tokio::time::sleep(Duration::from_millis(300)).await;
    run.end().await;

    assert!(
        outside.try_wait().unwrap().is_none(),
        "a process outside the sandbox was stopped"
    );
    assert!(
        other_run.child.try_wait().unwrap().is_none(),
        "another run was stopped"
    );
    other_run.end().await;
    outside.kill().await.unwrap();
}
