//! Starts the real `jamgoblind` with a temporary `JAMGOBLIN_HOME`, and talks to it over its socket.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus};
use std::time::{Duration, Instant};

use interprocess::local_socket::tokio::Stream;
use interprocess::local_socket::tokio::prelude::*;
use interprocess::local_socket::{GenericFilePath, Name};
use jg_domain::card::{CardLine, GAME_CARD};
use jg_domain::common::{ContentHash, ProjectId, RelPath};
use jg_domain::event::{Event, parse_line};
use jg_domain::note::{Point, picture_path};
use jg_domain::project::Target;
use jg_domain::snapshot::{GAME_PREVIEW, LogRef, ProjectSnapshot};
use jg_protocol::frame::{read_frame, write_frame};
use jg_protocol::paths::{Folders, SocketName, director_token_path, service_socket};
use jg_protocol::toolchain::{Part, PartState, ToolchainStatus};
use jg_protocol::{
    BUILD, ClientMessage, CommandBody, Login, MAX_BLOB_CHUNK, NewNote, PROTOCOL_VERSION, PushEvent,
    ReplyBody, ReplyResult, ServiceMessage, WebBuild,
};
use tempfile::TempDir;

const WAIT: Duration = Duration::from_secs(10);

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
        .canonicalize()
        .unwrap()
}

fn fake_claude() -> PathBuf {
    fixture("_bin").join(if cfg!(windows) {
        "claude.cmd"
    } else {
        "claude"
    })
}

fn fake_codex() -> PathBuf {
    fixture("_bin").join(if cfg!(windows) { "codex.cmd" } else { "codex" })
}

struct Service {
    child: Child,
    socket: SocketName,
    home: PathBuf,
    /// Deletes the folder when the test ends.
    temp: Option<TempDir>,
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn command(home: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_jamgoblind"));
    command
        .env("JAMGOBLIN_HOME", home)
        .env("JAMGOBLIN_CLAUDE_PATH", fake_claude())
        .env("JAMGOBLIN_CODEX_PATH", fake_codex());
    command
}

async fn start_with(setup: impl FnOnce(&mut Command)) -> Service {
    let temp = tempfile::tempdir().unwrap();
    let mut service = start_in(temp.path().to_path_buf(), setup).await;
    service.temp = Some(temp);
    service
}

async fn start_in(home: PathBuf, setup: impl FnOnce(&mut Command)) -> Service {
    let socket = service_socket(&Folders::new(Some(home.clone())), BUILD);
    let mut command = command(&home);
    setup(&mut command);
    let child = command.spawn().unwrap();
    let started = Instant::now();
    // The service opens its socket first, and then writes the token.
    let token = director_token_path(&Folders::new(Some(home.clone())), &socket);
    while !std::fs::read_to_string(&token).is_ok_and(|token| !token.is_empty())
        || Stream::connect(name(&socket)).await.is_err()
    {
        assert!(started.elapsed() < WAIT, "the service did not start");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    Service {
        child,
        socket,
        home,
        temp: None,
    }
}

async fn start() -> Service {
    start_with(|_| {}).await
}

impl Service {
    fn director_token(&self) -> String {
        let folders = Folders::new(Some(self.home.clone()));
        std::fs::read_to_string(director_token_path(&folders, &self.socket)).unwrap()
    }
}

fn name(socket: &SocketName) -> Name<'_> {
    match socket {
        SocketName::Unix(path) => path.as_os_str().to_fs_name::<GenericFilePath>().unwrap(),
        SocketName::Pipe(pipe) => pipe.as_str().to_fs_name::<GenericFilePath>().unwrap(),
    }
}

struct Client {
    stream: Stream,
    next_id: u64,
    /// The startup toolchain check pushes at any time. Most tests skip its pushes.
    toolchain_pushes: bool,
    /// For one message.
    wait: Duration,
}

impl Client {
    async fn connect(service: &Service, protocol_version: u32) -> Self {
        Self::connect_with(service, protocol_version, Some(service.director_token())).await
    }

    async fn connect_with(
        service: &Service,
        protocol_version: u32,
        director_token: Option<String>,
    ) -> Self {
        let mut client = Self {
            stream: Stream::connect(name(&service.socket)).await.unwrap(),
            next_id: 0,
            toolchain_pushes: false,
            wait: WAIT,
        };
        client
            .send(&ClientMessage::Hello {
                protocol_version,
                client_build: BUILD.to_owned(),
                director_token,
                session_token: None,
            })
            .await;
        client
    }

    /// Connects, and reads `Welcome` and `RuntimeStatus`.
    async fn ready(service: &Service) -> Self {
        let mut client = Self::connect(service, PROTOCOL_VERSION).await;
        assert!(matches!(
            client.recv().await,
            ServiceMessage::Welcome { .. }
        ));
        assert!(matches!(
            client.recv().await,
            ServiceMessage::Push(PushEvent::RuntimeStatus { .. })
        ));
        client
    }

    async fn send(&mut self, message: &ClientMessage) {
        write_frame(&mut &self.stream, message).await.unwrap();
    }

    async fn try_recv(&mut self) -> Option<ServiceMessage> {
        loop {
            let message = tokio::time::timeout(self.wait, read_frame(&mut &self.stream))
                .await
                .expect("no message from the service")
                .unwrap();
            let toolchain = matches!(
                message,
                Some(ServiceMessage::Push(
                    PushEvent::Toolchain(_) | PushEvent::InstallProgress { .. }
                ))
            );
            if self.toolchain_pushes || !toolchain {
                return message;
            }
        }
    }

    async fn recv(&mut self) -> ServiceMessage {
        self.try_recv()
            .await
            .expect("the service closed the connection")
    }

    /// The next push of a step that takes minutes.
    async fn slow_push(&mut self) -> PushEvent {
        let limit = Duration::from_mins(40);
        let message = tokio::time::timeout(limit, read_frame(&mut &self.stream))
            .await
            .expect("no push in 40 minutes")
            .unwrap();
        match message {
            Some(ServiceMessage::Push(event)) => event,
            other => panic!("expected a push event, got {other:?}"),
        }
    }

    async fn push(&mut self) -> PushEvent {
        match self.recv().await {
            ServiceMessage::Push(event) => event,
            other => panic!("expected a push event, got {other:?}"),
        }
    }

    /// Sends a command and returns its reply. Push events that arrive first are kept in `pushed`.
    async fn command_with(
        &mut self,
        body: CommandBody,
        pushed: &mut Vec<PushEvent>,
    ) -> ReplyResult {
        self.next_id += 1;
        let id = self.next_id;
        self.send(&ClientMessage::Command { id, body }).await;
        loop {
            match self.recv().await {
                ServiceMessage::Reply {
                    id: reply_id,
                    result,
                } if reply_id == id => return result,
                ServiceMessage::Push(event) => pushed.push(event),
                other => panic!("unexpected message {other:?}"),
            }
        }
    }

    async fn command(&mut self, body: CommandBody) -> ReplyResult {
        self.command_with(body, &mut Vec::new()).await
    }

    async fn open(&mut self, path: &Path) -> ProjectId {
        match self
            .command(CommandBody::OpenProject {
                path: path.to_path_buf(),
            })
            .await
        {
            ReplyResult::Ok(ReplyBody::Opened { project }) => project,
            other => panic!("open failed: {other:?}"),
        }
    }

    /// The next status of the agent tools.
    async fn agent_tools(&mut self) -> (Option<String>, Option<Login>) {
        loop {
            if let PushEvent::AgentTools { uses, logins, .. } = self.push().await {
                return (uses, logins.get("codex").copied());
            }
        }
    }

    async fn log_in_to_codex(&mut self) {
        let log_in = CommandBody::LogIn {
            runtime: "codex".to_owned(),
        };
        let mut pushed = Vec::new();
        let reply = self.command_with(log_in, &mut pushed).await;
        assert_eq!(reply, ReplyResult::Ok(ReplyBody::Done));
        let done = |push: &PushEvent| {
            matches!(push, PushEvent::AgentTools { uses: Some(uses), logins, .. }
                if uses == "codex" && logins["codex"] == Login::In)
        };
        // The login can end before the reply arrives.
        if !pushed.iter().any(done) {
            while !done(&self.push().await) {}
        }
    }

    /// Subscribes, and returns the first snapshot.
    async fn subscribe(&mut self, project: &ProjectId) -> ProjectSnapshot {
        let mut pushed = Vec::new();
        let reply = self
            .command_with(
                CommandBody::Subscribe {
                    project: project.clone(),
                },
                &mut pushed,
            )
            .await;
        assert_eq!(reply, ReplyResult::Ok(ReplyBody::Done));
        match pushed.into_iter().next() {
            Some(PushEvent::Snapshot { snapshot, .. }) => *snapshot,
            other => panic!("expected a snapshot first, got {other:?}"),
        }
    }
}

fn created(reply: ReplyResult) -> (ProjectId, PathBuf) {
    match reply {
        ReplyResult::Ok(ReplyBody::Created { project, path }) => (project, path),
        other => panic!("nothing was made: {other:?}"),
    }
}

fn start_idea(idea: &str) -> CommandBody {
    CommandBody::StartIdea {
        idea: idea.to_owned(),
        targets: vec![Target::Ios],
    }
}

impl Client {
    /// A draft with a card, when the producer has ended its turn. The fake CLI writes no card.
    async fn idea(&mut self, idea: &str) -> (ProjectId, PathBuf) {
        let (draft, path) = created(self.command(start_idea(idea)).await);
        let card = "name = \"Moss Knight\"\nyou_are = \"A knight\"\nyou_do = \"Tap to jump\"\n\
                    you_win = \"The top\"\nit_feels = \"Calm\"\nyou_play_it = \"On a phone\"\n";
        std::fs::write(path.join(GAME_CARD), card).unwrap();
        let started = Instant::now();
        while is_rejected(&self.change_card(&draft).await) {
            assert!(started.elapsed() < WAIT, "the producer does not end");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        (draft, path)
    }

    async fn change_card(&mut self, draft: &ProjectId) -> ReplyResult {
        let change = CommandBody::ChangeCard {
            project: draft.clone(),
            line: CardLine::YouDo,
            text: "Tap to hop".to_owned(),
        };
        self.command(change).await
    }

    async fn make_game(&mut self, draft: &ProjectId, parent: &Path) -> (ProjectId, PathBuf) {
        let make = CommandBody::MakeGame {
            draft: draft.clone(),
            parent: parent.to_path_buf(),
        };
        created(self.command(make).await)
    }
}

fn is_rejected(result: &ReplyResult) -> bool {
    matches!(result, ReplyResult::Rejected { .. })
}

#[tokio::test]
async fn handshake_sends_welcome_then_the_fake_tool_versions() {
    let service = start().await;
    let mut client = Client::connect(&service, PROTOCOL_VERSION).await;
    assert_eq!(
        client.recv().await,
        ServiceMessage::Welcome {
            protocol_version: PROTOCOL_VERSION,
            service_build: BUILD.to_owned(),
        }
    );
    assert_eq!(
        client.push().await,
        PushEvent::RuntimeStatus {
            runtime: "claude-code".to_owned(),
            installed: true,
            version: Some("2.1.0".to_owned()),
        }
    );
    assert_eq!(
        client.push().await,
        PushEvent::RuntimeStatus {
            runtime: "codex".to_owned(),
            installed: true,
            version: Some("0.178.0".to_owned()),
        }
    );
}

#[tokio::test]
async fn tool_path_none_means_not_installed() {
    let service = start_with(|command| {
        command
            .env("JAMGOBLIN_CLAUDE_PATH", "none")
            .env("JAMGOBLIN_CODEX_PATH", "none");
    })
    .await;
    let mut client = Client::connect(&service, PROTOCOL_VERSION).await;
    assert!(matches!(
        client.recv().await,
        ServiceMessage::Welcome { .. }
    ));
    assert_eq!(
        client.push().await,
        PushEvent::RuntimeStatus {
            runtime: "claude-code".to_owned(),
            installed: false,
            version: None,
        }
    );
    assert_eq!(
        client.push().await,
        PushEvent::RuntimeStatus {
            runtime: "codex".to_owned(),
            installed: false,
            version: None,
        }
    );
}

#[tokio::test]
async fn wrong_protocol_version_gets_mismatch_and_close() {
    let service = start().await;
    let mut client = Client::connect(&service, PROTOCOL_VERSION + 1).await;
    assert_eq!(
        client.recv().await,
        ServiceMessage::VersionMismatch {
            expected: PROTOCOL_VERSION
        }
    );
    assert_eq!(client.try_recv().await, None);
}

#[tokio::test]
async fn hello_without_the_director_token_is_closed() {
    let service = start().await;
    let token = service.director_token();
    assert_eq!(token.len(), 64);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let folders = Folders::new(Some(service.home.clone()));
        let mode = std::fs::metadata(director_token_path(&folders, &service.socket))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    for wrong in [None, Some("0".repeat(64))] {
        let mut client = Client::connect_with(&service, PROTOCOL_VERSION, wrong).await;
        assert_eq!(client.try_recv().await, None);
    }
}

#[tokio::test]
async fn open_and_subscribe_give_the_loaded_snapshot() {
    let service = start().await;
    let mut client = Client::ready(&service).await;
    let root = fixture("decision-waiting");
    let project = client.open(&root).await;
    assert_eq!(
        project,
        ProjectId::from_canonical_path(&root.to_string_lossy())
    );
    assert_eq!(
        client.open(&root).await,
        project,
        "opening twice gives the same id"
    );
    let snapshot = client.subscribe(&project).await;
    assert_eq!(snapshot, jg_store::load_project(&root).unwrap());
}

#[tokio::test]
async fn bad_requests_are_rejected() {
    let service = start().await;
    let mut client = Client::ready(&service).await;
    let empty = tempfile::tempdir().unwrap();
    let missing = empty.path().join("missing");
    for path in [empty.path(), missing.as_path()] {
        let reply = client
            .command(CommandBody::OpenProject {
                path: path.to_path_buf(),
            })
            .await;
        assert!(is_rejected(&reply), "{reply:?}");
    }

    let project = client.open(&fixture("decision-waiting")).await;
    let snapshot = client.subscribe(&project).await;
    let decision = snapshot.decisions[0].ok().unwrap().id;
    let no_option = CommandBody::Decide {
        project: project.clone(),
        decision,
        choice: "not an option".to_owned(),
    };
    let silence = CommandBody::SendChat {
        project: project.clone(),
        text: " \n".to_owned(),
        note: None,
    };
    for command in [no_option, silence] {
        let reply = client.command(command).await;
        assert!(is_rejected(&reply), "{reply:?}");
    }
    let outside = client
        .command(CommandBody::ReadBlob {
            project: project.clone(),
            path: RelPath::new("../studio-busy/jamgoblin.toml"),
            offset: 0,
            len: 10,
        })
        .await;
    assert!(is_rejected(&outside), "{outside:?}");
    let unknown = client
        .command(CommandBody::Subscribe {
            project: ProjectId::from_canonical_path("/nowhere"),
        })
        .await;
    assert!(is_rejected(&unknown), "{unknown:?}");
}

#[tokio::test]
async fn read_blob_chunks_join_to_the_file() {
    let service = start().await;
    let mut client = Client::ready(&service).await;
    let root = fixture("export-blocked");
    let project = client.open(&root).await;
    let path = RelPath::new("game/sprites/hero.png");
    let file = std::fs::read(root.join(path.as_str())).unwrap();

    let mut joined = Vec::new();
    let mut hash = None;
    loop {
        let reply = client
            .command(CommandBody::ReadBlob {
                project: project.clone(),
                path: path.clone(),
                offset: joined.len() as u64,
                len: 100,
            })
            .await;
        let ReplyResult::Ok(ReplyBody::BlobChunk {
            bytes,
            total_len,
            content_hash,
        }) = reply
        else {
            panic!("{reply:?}");
        };
        assert_eq!(total_len, file.len() as u64);
        assert_eq!(*hash.get_or_insert(content_hash.clone()), content_hash);
        if bytes.is_empty() {
            break;
        }
        joined.extend(bytes);
    }
    assert_eq!(joined, file);

    let too_long = client
        .command(CommandBody::ReadBlob {
            project,
            path,
            offset: 0,
            len: MAX_BLOB_CHUNK + 1,
        })
        .await;
    assert!(is_rejected(&too_long), "{too_long:?}");
}

#[tokio::test]
async fn read_log_returns_the_log_lines() {
    let service = start().await;
    let mut client = Client::ready(&service).await;
    let root = fixture("studio-busy");
    let project = client.open(&root).await;
    let snapshot = client.subscribe(&project).await;
    let log = snapshot.runs[0].cursor.log.clone();
    let path = jg_store::log_path(&root, &log).unwrap();
    let reply = client
        .command(CommandBody::ReadLog {
            project,
            log,
            from: 1,
            max: 2,
        })
        .await;
    assert_eq!(
        reply,
        ReplyResult::Ok(ReplyBody::LogLines {
            lines: jg_store::read_lines(&path, 1, 2).unwrap()
        })
    );
}

fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_folder(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

#[tokio::test]
async fn a_file_change_pushes_a_new_snapshot() {
    let service = start().await;
    let mut client = Client::ready(&service).await;
    let copy = tempfile::tempdir().unwrap();
    copy_folder(&fixture("decision-waiting"), copy.path());
    let root = copy.path().canonicalize().unwrap();
    let project = client.open(&root).await;
    client.subscribe(&project).await;

    let task = root.join(".jamgoblin/tasks/0004-knight-sprite.md");
    let text = std::fs::read_to_string(&task).unwrap();
    std::fs::write(
        &task,
        text.replace("title = \"Knight sprite\"", "title = \"Knight, edited\""),
    )
    .unwrap();
    let expected = jg_store::load_project(&root).unwrap();

    let edited = Instant::now();
    loop {
        if let PushEvent::Snapshot { snapshot, .. } = client.push().await
            && *snapshot == expected
        {
            break;
        }
    }
    let took = edited.elapsed();
    assert!(
        took < Duration::from_secs(1),
        "the new snapshot took {took:?}"
    );
}

async fn blob_hash(client: &mut Client, project: &ProjectId, path: &str) -> ContentHash {
    let reply = client
        .command(CommandBody::ReadBlob {
            project: project.clone(),
            path: RelPath::new(path),
            offset: 0,
            len: 1,
        })
        .await;
    let ReplyResult::Ok(ReplyBody::BlobChunk { content_hash, .. }) = reply else {
        panic!("{reply:?}");
    };
    content_hash
}

#[tokio::test]
async fn studio_images_are_read_blobs_and_a_replaced_preview_pushes_its_hash() {
    let service = start().await;
    let mut client = Client::ready(&service).await;
    let copy = tempfile::tempdir().unwrap();
    copy_folder(&fixture("export-blocked"), copy.path());
    let root = copy.path().canonicalize().unwrap();
    let project = client.open(&root).await;
    let snapshot = client.subscribe(&project).await;

    let artwork = snapshot.config.ok().unwrap().artwork.clone().unwrap();
    let asset = snapshot.assets.iter().find(|a| a.media == artwork).unwrap();
    assert_eq!(
        blob_hash(&mut client, &project, artwork.as_str()).await,
        asset.content_hash
    );
    let old = snapshot.game_preview.clone().unwrap();
    assert_eq!(blob_hash(&mut client, &project, GAME_PREVIEW).await, old);

    std::fs::copy(root.join("art-src/boss.png"), root.join(GAME_PREVIEW)).unwrap();
    let new = ContentHash::of(&std::fs::read(root.join(GAME_PREVIEW)).unwrap());
    assert_ne!(new, old);
    loop {
        if let PushEvent::Snapshot { snapshot, .. } = client.push().await
            && snapshot.game_preview.as_ref() == Some(&new)
        {
            break;
        }
    }
    assert_eq!(blob_hash(&mut client, &project, GAME_PREVIEW).await, new);
}

#[tokio::test]
async fn set_artwork_writes_the_config_and_pushes_the_snapshot() {
    let service = start().await;
    let mut client = Client::ready(&service).await;
    let copy = tempfile::tempdir().unwrap();
    copy_folder(&fixture("export-blocked"), copy.path());
    let root = copy.path().canonicalize().unwrap();
    let project = client.open(&root).await;
    client.subscribe(&project).await;

    for artwork in [Some(RelPath::new("art-src/tiles.png")), None] {
        let mut pushed = Vec::new();
        let reply = client
            .command_with(
                CommandBody::SetArtwork {
                    project: project.clone(),
                    artwork: artwork.clone(),
                },
                &mut pushed,
            )
            .await;
        assert_eq!(reply, ReplyResult::Ok(ReplyBody::Done));
        let on_disk = jg_store::load_project(&root).unwrap();
        assert_eq!(on_disk.config.ok().unwrap().artwork, artwork);
        let shows = |event: &PushEvent| matches!(event, PushEvent::Snapshot { snapshot, .. } if **snapshot == on_disk);
        if !pushed.iter().any(shows) {
            while !shows(&client.push().await) {}
        }
    }

    for wrong in ["audio-src/theme.wav", "art-src/missing.png", "../hero.png"] {
        let reply = client
            .command(CommandBody::SetArtwork {
                project: project.clone(),
                artwork: Some(RelPath::new(wrong)),
            })
            .await;
        assert!(is_rejected(&reply), "{wrong}: {reply:?}");
    }
    let config = jg_store::load_project(&root).unwrap().config;
    assert_eq!(config.ok().unwrap().artwork, None);
}

/// `(log, index)` of every line of every log, in replay order.
fn replay_order(root: &Path) -> Vec<(String, u32)> {
    let mut lines = Vec::new();
    for folder in ["runs", "chat"] {
        for entry in std::fs::read_dir(root.join(".jamgoblin").join(folder)).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            let text = std::fs::read_to_string(&path).unwrap();
            for (text, index) in text.lines().zip(0u32..) {
                let line = parse_line(&RelPath::new(name.as_str()), index + 1, text).unwrap();
                lines.push((line.ts, name.clone(), index));
            }
        }
    }
    lines.sort();
    lines
        .into_iter()
        .map(|(_, name, index)| (name, index))
        .collect()
}

fn log_name(root: &Path, log: &LogRef) -> String {
    let path = jg_store::log_path(root, log).unwrap();
    path.file_name().unwrap().to_string_lossy().into_owned()
}

#[tokio::test]
async fn replay_sends_every_line_in_order_then_restarts() {
    let service = start_with(|command| {
        command.args(["--replay", "100"]);
    })
    .await;
    let mut client = Client::ready(&service).await;
    let root = fixture("studio-busy");
    let project = client.open(&root).await;
    let first = client.subscribe(&project).await;
    assert_eq!(first.runs.len(), 0);
    assert_ne!(first.chat.len(), 0);
    assert!(first.chat.iter().all(|cursor| cursor.lines == 0));

    let mut order = Vec::new();
    let mut deltas = String::new();
    loop {
        match client.push().await {
            PushEvent::RunEvent {
                index: None, line, ..
            } => {
                let Event::TextDelta { text } = line.event else {
                    panic!("a line with no index must be a text delta");
                };
                deltas.push_str(&text);
            }
            PushEvent::RunEvent {
                index: Some(index),
                line,
                log,
                ..
            } => {
                if let Event::Message { text, .. } = &line.event {
                    assert_eq!(&deltas, text, "the deltas join to the message");
                }
                assert!(deltas.is_empty() || matches!(line.event, Event::Message { .. }));
                deltas.clear();
                order.push((log_name(&root, &log), index));
            }
            PushEvent::ReplayRestart { project: restarted } => {
                assert_eq!(restarted, project);
                break;
            }
            other => panic!("unexpected push {other:?}"),
        }
    }
    assert_eq!(order, replay_order(&root));
    match client.push().await {
        PushEvent::Snapshot { snapshot, .. } => assert_eq!(*snapshot, first),
        other => panic!("expected the replay snapshot, got {other:?}"),
    }
}

async fn wait_exit(child: &mut Child, limit: Duration) -> Option<ExitStatus> {
    let started = Instant::now();
    while started.elapsed() < limit {
        if let Some(status) = child.try_wait().unwrap() {
            return Some(status);
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    None
}

#[tokio::test]
async fn a_second_instance_exits_with_code_0() {
    let mut service = start().await;
    let home = service.home.clone();
    let mut second = command(&home).spawn().unwrap();
    let status = wait_exit(&mut second, WAIT)
        .await
        .expect("the second instance kept running");
    assert!(status.success());
    assert!(
        service.child.try_wait().unwrap().is_none(),
        "the first instance still runs"
    );
}

#[tokio::test]
async fn no_clients_means_idle_exit() {
    let mut service = start_with(|command| {
        command.env("JAMGOBLIN_IDLE_EXIT_SECS", "1");
    })
    .await;
    let status = wait_exit(&mut service.child, Duration::from_secs(3))
        .await
        .expect("the service did not exit within 3 s");
    assert!(status.success());
}

impl Client {
    /// Waits for a `Toolchain` push that `done` accepts. Keeps the other pushes in `pushed`.
    async fn toolchain_until(
        &mut self,
        pushed: &mut Vec<PushEvent>,
        done: impl Fn(&ToolchainStatus) -> bool,
    ) -> ToolchainStatus {
        if let Some(PushEvent::Toolchain(status)) = pushed
            .iter()
            .rev()
            .find(|push| matches!(push, PushEvent::Toolchain(status) if done(status)))
        {
            return status.clone();
        }
        loop {
            match self.push().await {
                PushEvent::Toolchain(status) if done(&status) => return status,
                other => pushed.push(other),
            }
        }
    }
}

fn state(status: &ToolchainStatus, part: Part) -> Option<PartState> {
    status.get(part).map(|status| status.state)
}

#[tokio::test]
async fn the_toolchain_check_reports_every_part() {
    let service = start().await;
    let mut client = Client::ready(&service).await;
    client.toolchain_pushes = true;
    let mut pushed = Vec::new();
    let reply = client
        .command_with(CommandBody::CheckToolchain, &mut pushed)
        .await;
    assert_eq!(reply, ReplyResult::Ok(ReplyBody::Done));
    let status = client
        .toolchain_until(&mut pushed, |status| !status.parts.is_empty())
        .await;
    let parts: Vec<Part> = status.parts.iter().map(|status| status.part).collect();
    let mut expected = vec![Part::Git, Part::Linker, Part::Rust];
    if cfg!(target_os = "linux") {
        expected.push(Part::Sandbox);
    }
    assert_eq!(parts, expected);
    // The temporary home has no Rust.
    assert_eq!(state(&status, Part::Rust), Some(PartState::Missing));
    assert!(!status.installing);
}

/// A fake `rustup-init`: it writes its arguments and Rust folders, then puts a fake `rustup` in
/// `$CARGO_HOME/bin` that answers the service's checks.
#[cfg(unix)]
const FAKE_RUSTUP_INIT: &str = r#"#!/bin/sh
mkdir -p "$CARGO_HOME/bin"
printf '%s\n' "$@" > "$CARGO_HOME/../init-args"
printf '%s\n' "$RUSTUP_HOME" "$CARGO_HOME" "$RUSTUP_INIT_SKIP_PATH_CHECK" > "$CARGO_HOME/../init-env"
echo "info: fake install" >&2
cat > "$CARGO_HOME/bin/rustup" <<'END'
#!/bin/sh
case "$1" in
  run) echo "rustc 1.100.1 (0000000 2026-11-25)" ;;
  component) printf 'clippy-x\nrust-std-wasm32-unknown-unknown\nrustfmt-x\n' ;;
esac
END
chmod +x "$CARGO_HOME/bin/rustup"
bin="$CARGO_HOME/../bin"
mkdir -p "$bin/wasm-bindgen-0.2.130" "$bin/binaryen-134.a/bin"
touch "$bin/wasm-bindgen-0.2.130/wasm-bindgen" "$bin/binaryen-134.a/bin/wasm-opt"
"#;

#[cfg(unix)]
fn program(folder: &Path, name: &str, text: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt as _;

    let file = folder.join(name);
    std::fs::create_dir_all(folder).unwrap();
    std::fs::write(&file, text).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
    file
}

#[cfg(unix)]
#[tokio::test]
async fn install_runs_rustup_init_in_jam_goblins_folders() {
    use jg_protocol::toolchain::{InstallStep, StepState};

    let tools = tempfile::tempdir().unwrap();
    let rustup_init = program(tools.path(), "rustup-init", FAKE_RUSTUP_INIT);
    let service = start_with(|command| {
        command.env("JAMGOBLIN_RUSTUP_INIT", &rustup_init);
    })
    .await;
    let mut client = Client::ready(&service).await;
    client.toolchain_pushes = true;
    let mut pushed = Vec::new();
    client
        .command_with(CommandBody::CheckToolchain, &mut pushed)
        .await;
    let before = client
        .toolchain_until(&mut pushed, |status| !status.parts.is_empty())
        .await;
    if state(&before, Part::Linker) != Some(PartState::Ready) {
        // The install would ask for an admin password or open a dialog.
        eprintln!("skipped: the linker is not ready on this computer");
        return;
    }

    let mut pushed = Vec::new();
    let reply = client
        .command_with(
            CommandBody::InstallToolchain {
                accept_build_tools_licence: false,
            },
            &mut pushed,
        )
        .await;
    assert_eq!(reply, ReplyResult::Ok(ReplyBody::Done));
    let after = client
        .toolchain_until(&mut pushed, |status| {
            !status.installing && state(status, Part::Rust) == Some(PartState::Ready)
        })
        .await;
    assert_eq!(
        after
            .get(Part::Rust)
            .and_then(|rust| rust.version.as_deref()),
        Some("1.100.1")
    );
    let progress: Vec<(InstallStep, StepState, Option<String>)> = pushed
        .into_iter()
        .filter_map(|push| match push {
            PushEvent::InstallProgress { step, state, line } => Some((step, state, line)),
            _ => None,
        })
        .collect();
    assert_eq!(
        progress,
        [
            (InstallStep::Rust, StepState::Running, None),
            (
                InstallStep::Rust,
                StepState::Running,
                Some("info: fake install".to_owned())
            ),
            (
                InstallStep::Rust,
                StepState::Running,
                Some("Downloading the parts of a new game".to_owned())
            ),
            (InstallStep::Rust, StepState::Done, None),
        ]
    );

    let toolchain = service.home.join("data/toolchain");
    let args = std::fs::read_to_string(toolchain.join("init-args")).unwrap();
    assert_eq!(
        args.lines().collect::<Vec<_>>(),
        [
            "-y",
            "--no-modify-path",
            "--profile",
            "minimal",
            "--default-toolchain",
            "1.100.1",
            "-c",
            "rustfmt,clippy",
            "-t",
            "wasm32-unknown-unknown",
        ]
    );
    let env = std::fs::read_to_string(toolchain.join("init-env")).unwrap();
    let rustup_home = toolchain.join("rustup");
    let cargo_home = toolchain.join("cargo");
    assert_eq!(
        env.lines().collect::<Vec<_>>(),
        [
            rustup_home.to_str().unwrap(),
            cargo_home.to_str().unwrap(),
            "yes"
        ]
    );

    // Every part is ready now, so a second install has nothing to do.
    let reply = client
        .command(CommandBody::InstallToolchain {
            accept_build_tools_licence: false,
        })
        .await;
    assert_eq!(reply, ReplyResult::Ok(ReplyBody::Done));
}

#[tokio::test]
async fn a_new_game_is_made_and_opened() {
    let service = start().await;
    let mut client = Client::ready(&service).await;
    let parent = tempfile::tempdir().unwrap();
    let games = parent.path().join("Jam Goblin");
    assert!(is_rejected(&client.command(start_idea("  ")).await));
    let nowhere = CommandBody::StartIdea {
        idea: "A tower".to_owned(),
        targets: Vec::new(),
    };
    assert!(is_rejected(&client.command(nowhere).await));
    // An idea that the director leaves makes no game, and goes with the next one.
    let (_, left) = client.idea("A tower").await;
    let (draft, draft_path) = client.idea("A knight made of moss").await;
    assert!(!left.exists());
    assert!(!games.exists());

    let places = |targets| CommandBody::ChangeTargets {
        project: draft.clone(),
        targets,
    };
    assert!(is_rejected(&client.command(places(Vec::new())).await));
    let changed = client.command(places(vec![Target::Android, Target::Web]));
    assert_eq!(changed.await, ReplyResult::Ok(ReplyBody::Done));

    let (project, path) = client.make_game(&draft, &games).await;
    assert_eq!(path, games.join("moss-knight"));
    assert!(path.join("game/src/main.rs").is_file());
    assert!(!draft_path.exists());
    let snapshot = client.subscribe(&project).await;
    assert_eq!(snapshot.checks, []);
    let config = snapshot.config.ok().unwrap();
    assert_eq!(config.targets, [Target::Android, Target::Web]);
    assert_eq!(snapshot.card.unwrap().ok().unwrap().you_do, "Tap to hop");
    let glance = CommandBody::Glance { path };
    let ReplyResult::Ok(ReplyBody::Glance(glance)) = client.command(glance).await else {
        panic!("no glance");
    };
    assert_eq!((glance.title.as_str(), glance.versions), ("Moss Knight", 0));

    let (draft, _) = client.idea("The same knight").await;
    let make = CommandBody::MakeGame {
        draft,
        parent: games,
    };
    let reply = client.command(make).await;
    assert!(
        matches!(&reply, ReplyResult::Rejected { reason } if reason.contains("already exists")),
        "{reply:?}"
    );
    // The test service has no toolchain, so nothing can be built.
    for (target, reason) in [(Target::Web, "Rust"), (Target::Ios, "web")] {
        let export = CommandBody::Export {
            project: project.clone(),
            target,
        };
        let reply = client.command(export).await;
        assert!(
            matches!(&reply, ReplyResult::Rejected { reason: text } if text.contains(reason)),
            "{reply:?}"
        );
    }
}

/// Sends the command. Returns the run events until the chat turn of the director's `said` has ended.
async fn chat_turn(
    client: &mut Client,
    command: CommandBody,
    said: &str,
) -> Vec<(Option<u32>, Event)> {
    let mut pushed = Vec::new();
    let reply = client.command_with(command, &mut pushed).await;
    assert_eq!(reply, ReplyResult::Ok(ReplyBody::Done));
    let mut pushed = pushed.into_iter();
    let mut events = Vec::new();
    loop {
        let push = match pushed.next() {
            Some(push) => push,
            None => client.push().await,
        };
        if let PushEvent::RunEvent { index, line, .. } = push {
            let ended = matches!(line.event, Event::RunEnded { .. });
            events.push((index, line.event));
            if ended {
                break;
            }
        }
    }
    let first = Event::Message {
        role: "director".to_owned(),
        text: said.to_owned(),
        note: None,
    };
    assert_eq!(events[0].1, first);
    events
}

/// The fake CLI answers every prompt with the recorded turn.
#[tokio::test]
async fn the_producer_answers_in_the_chat_and_hears_decisions() {
    let service = start().await;
    let mut client = Client::ready(&service).await;
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("game");
    copy_folder(&fixture("decision-waiting"), &root);
    let project = client.open(&root).await;
    let before = client.subscribe(&project).await;

    let chat = CommandBody::SendChat {
        project: project.clone(),
        text: "  Hello, Pec ".to_owned(),
        note: None,
    };
    let events = chat_turn(&mut client, chat, "Hello, Pec").await;
    let kinds: Vec<_> = events
        .iter()
        .filter(|(index, _)| index.is_some())
        .map(|(_, event)| serde_json::to_value(event).unwrap()["kind"].take())
        .collect();
    assert_eq!(
        kinds,
        [
            "message",
            "run_started",
            "tool_call",
            "tool_result",
            "message",
            "usage",
            "run_ended"
        ]
    );
    assert!(events.iter().any(|(index, _)| index.is_none()), "no pieces");
    // Today's log is new, so its lines count from 0.
    let indexes: Vec<_> = events.iter().filter_map(|(index, _)| *index).collect();
    assert_eq!(indexes, (0..7).collect::<Vec<_>>());

    let waiting = before
        .decisions
        .iter()
        .filter_map(|entry| entry.ok())
        .find(|decision| decision.choice.is_none())
        .unwrap();
    let decide = |choice: &str| CommandBody::Decide {
        project: project.clone(),
        decision: waiting.id,
        choice: choice.to_owned(),
    };
    let choice = &waiting.options[0].label;
    let said = format!("{}: {choice}", waiting.title);
    chat_turn(&mut client, decide(choice), &said).await;
    assert!(is_rejected(&client.command(decide(choice)).await));

    // A new client gets the lines that the service wrote itself.
    let mut other = Client::ready(&service).await;
    let project = other.open(&root).await;
    let after = other.subscribe(&project).await;
    let decided = after.decisions.iter().filter_map(|entry| entry.ok());
    let decided = decided.into_iter().find(|d| d.id == waiting.id).unwrap();
    assert_eq!(decided.choice.as_ref(), Some(choice));
    let lines = after.chat.iter().map(|cursor| cursor.lines).max();
    assert!(lines >= Some(14), "{:?}", after.chat);
}

#[tokio::test]
async fn a_note_goes_to_the_producer_with_its_picture() {
    let service = start().await;
    let mut client = Client::ready(&service).await;
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("game");
    copy_folder(&fixture("decision-waiting"), &root);
    let project = client.open(&root).await;
    client.subscribe(&project).await;
    let png = b"\x89PNG\r\n\x1a\n and pixels".to_vec();
    let point = Point {
        thing: Some("Knight".to_owned()),
        x: 120,
        y: 400,
        size: (780, 1688),
        step: 840,
        version: None,
    };
    let chat = |picture: Vec<u8>| CommandBody::SendChat {
        project: project.clone(),
        text: "The cape opens too late".to_owned(),
        note: Some(Box::new(NewNote {
            point: point.clone(),
            picture,
            take: "{}".to_owned(),
        })),
    };
    assert!(is_rejected(&client.command(chat(b"GIF89a".to_vec())).await));

    // The message can come before the reply.
    let mut pushed = Vec::new();
    let sent = client.command_with(chat(png.clone()), &mut pushed).await;
    assert_eq!(sent, ReplyResult::Ok(ReplyBody::Done));
    let mut pushed = pushed.into_iter();
    let note = loop {
        let push = match pushed.next() {
            Some(push) => push,
            None => client.push().await,
        };
        if let PushEvent::RunEvent { line, .. } = push
            && let Event::Message { role, note, .. } = line.event
        {
            assert_eq!(role, "director");
            break note.unwrap();
        }
    };
    assert_eq!(note.point, point);
    assert_eq!(
        std::fs::read(root.join(picture_path(&note.id).as_str())).unwrap(),
        png
    );
}

#[tokio::test]
async fn codex_works_after_its_login() {
    let service = start_with(|command| {
        command.env("JAMGOBLIN_CLAUDE_PATH", "none");
    })
    .await;
    let mut client = Client::ready(&service).await;
    assert_eq!(client.agent_tools().await, (None, Some(Login::Out)));
    let codex = "codex".to_owned();
    let choose = CommandBody::UseAgent { runtime: codex };
    assert!(is_rejected(&client.command(choose).await));
    client.log_in_to_codex().await;

    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("game");
    copy_folder(&fixture("decision-waiting"), &root);
    let project = client.open(&root).await;
    client.subscribe(&project).await;
    let chat = CommandBody::SendChat {
        project,
        text: "Hello, Pec".to_owned(),
        note: None,
    };
    let events = chat_turn(&mut client, chat, "Hello, Pec").await;
    assert!(
        events.iter().any(
            |(_, event)| matches!(event, Event::RunStarted { runtime, .. } if runtime == "codex")
        ),
        "{events:?}"
    );
}

#[tokio::test]
async fn the_director_chooses_the_agent_tool() {
    let home = tempfile::tempdir().unwrap();
    let status = |uses: &str, login| (Some(uses.to_owned()), Some(login));
    let runtime = "claude-code".to_owned();
    {
        let service = start_in(home.path().to_path_buf(), |_| {}).await;
        let mut client = Client::ready(&service).await;
        let first = client.agent_tools().await;
        assert_eq!(first, status("claude-code", Login::Out));
        let log_in = CommandBody::LogIn {
            runtime: runtime.clone(),
        };
        assert!(is_rejected(&client.command(log_in).await));
        client.log_in_to_codex().await;
    }
    // The next start knows the login and the choice.
    let service = start_in(home.path().to_path_buf(), |_| {}).await;
    let mut client = Client::ready(&service).await;
    let next = client.agent_tools().await;
    assert_eq!(next, status("codex", Login::In));
    let mut pushed = Vec::new();
    let choose = CommandBody::UseAgent { runtime };
    let reply = client.command_with(choose, &mut pushed).await;
    assert_eq!(reply, ReplyResult::Ok(ReplyBody::Done));
    let uses = match pushed.pop() {
        Some(PushEvent::AgentTools { uses, .. }) => uses,
        _ => client.agent_tools().await.0,
    };
    assert_eq!(uses.as_deref(), Some("claude-code"));
}

#[tokio::test]
async fn without_an_agent_tool_the_director_can_still_decide() {
    let service = start_with(|command| {
        command.env("JAMGOBLIN_CLAUDE_PATH", "none");
    })
    .await;
    let mut client = Client::ready(&service).await;
    let home = tempfile::tempdir().unwrap();
    let root = home.path().join("game");
    copy_folder(&fixture("decision-waiting"), &root);
    let project = client.open(&root).await;
    let snapshot = client.subscribe(&project).await;
    let chat = CommandBody::SendChat {
        project: project.clone(),
        text: "Hello".to_owned(),
        note: None,
    };
    let reply = client.command(chat).await;
    assert!(
        matches!(&reply, ReplyResult::Rejected { reason } if reason.contains("agent tool")),
        "{reply:?}"
    );
    let waiting = snapshot
        .decisions
        .iter()
        .filter_map(|entry| entry.ok())
        .find(|decision| decision.choice.is_none())
        .unwrap();
    let decide = CommandBody::Decide {
        project,
        decision: waiting.id,
        choice: waiting.options[0].label.clone(),
    };
    let reply = client.command(decide).await;
    assert_eq!(reply, ReplyResult::Ok(ReplyBody::Done));
}

#[tokio::test]
async fn a_game_that_another_service_holds_does_not_open() {
    let service = start().await;
    let root = fixture("studio-busy").canonicalize().unwrap();
    let id = ProjectId::from_canonical_path(&root.to_string_lossy());
    let locks = service.home.join("data/locks");
    std::fs::create_dir_all(&locks).unwrap();
    let lock = std::fs::File::create(locks.join(format!("{}.lock", id.as_str()))).unwrap();
    lock.lock().unwrap();

    let mut client = Client::ready(&service).await;
    let open = CommandBody::OpenProject { path: root };
    let reply = client.command(open.clone()).await;
    assert!(
        matches!(&reply, ReplyResult::Rejected { reason } if reason.contains("another Jam Goblin")),
        "{reply:?}"
    );
    lock.unlock().unwrap();
    let reply = client.command(open).await;
    assert_eq!(reply, ReplyResult::Ok(ReplyBody::Opened { project: id }));
}

/// The real path from an empty computer to a web build, with no agent: it downloads Rust and
/// builds a game. `just template` runs it, then checks the engine with the same toolchain.
#[tokio::test]
#[ignore = "downloads Rust and builds for minutes; run `just template`"]
async fn a_new_game_builds_with_a_real_toolchain() {
    let work = PathBuf::from(std::env::var_os("JG_TEMPLATE_WORK").expect("JG_TEMPLATE_WORK"));
    let games = work.join("games");
    let _ = std::fs::remove_dir_all(&games);
    std::fs::create_dir_all(&games).unwrap();
    let service = start_in(work.join("home"), |_| {}).await;
    let mut client = Client::ready(&service).await;
    client.toolchain_pushes = true;
    // Windows checks each new file, so a new game takes long there.
    client.wait = Duration::from_mins(2);

    let reply = client
        .command(CommandBody::InstallToolchain {
            accept_build_tools_licence: false,
        })
        .await;
    assert_eq!(reply, ReplyResult::Ok(ReplyBody::Done));
    // With an earlier `work` folder there is nothing to install, and so no push without this.
    client.command(CommandBody::CheckToolchain).await;
    loop {
        match client.slow_push().await {
            PushEvent::Toolchain(status) if !status.installing && !status.parts.is_empty() => {
                assert_eq!(
                    state(&status, Part::Rust),
                    Some(PartState::Ready),
                    "{status:?}"
                );
                break;
            }
            PushEvent::InstallProgress { step, state, line } => {
                println!("{step:?} {state:?} {}", line.unwrap_or_default());
            }
            _ => {}
        }
    }

    let (draft, _) = client.idea("A knight made of moss").await;
    let (project, _) = client.make_game(&draft, &games).await;
    client.subscribe(&project).await;
    let export = CommandBody::Export {
        project,
        target: Target::Web,
    };
    let reply = client.command(export).await;
    assert_eq!(reply, ReplyResult::Ok(ReplyBody::Done));
    let started = Instant::now();
    let folder = loop {
        if let PushEvent::WebBuild { build, .. } = client.slow_push().await {
            match build {
                WebBuild::Ready { folder, .. } => break folder,
                WebBuild::Failed { reason } => panic!("{reason}"),
                WebBuild::Building { line } => println!("{}", line.unwrap_or_default()),
            }
        }
    };
    let page = std::fs::read_to_string(folder.join("index.html")).unwrap();
    assert!(page.contains("<title>Moss Knight</title>"));
    let module = std::fs::read(folder.join("game_bg.wasm")).unwrap();
    println!(
        "web build: {} bytes of wasm in {} s",
        module.len(),
        started.elapsed().as_secs()
    );
    assert!(module.len() < 60_000_000);
    // A published game must not hold the folder names of its author.
    let path = work.to_string_lossy();
    let leaks = module
        .windows(path.len())
        .any(|part| part == path.as_bytes());
    assert!(!leaks, "the export holds {path}");
}

#[cfg(unix)]
#[path = "protocol/worker.rs"]
mod worker;
