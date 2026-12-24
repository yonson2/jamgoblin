//! The connection to `jamgoblind`. A small tokio runtime on one background thread owns the socket.
//! Commands go in through a channel; replies come back on oneshot channels; push events and the
//! connection state come out through `ClientEvent`, which a GPUI task reads.

use std::collections::HashMap;
use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use interprocess::local_socket::tokio::Stream;
use interprocess::local_socket::tokio::prelude::*;
use interprocess::local_socket::{GenericFilePath, Name};
use jg_protocol::frame::{read_frame, write_frame};
use jg_protocol::jg_domain::common::{ContentHash, ProjectId, RelPath};
use jg_protocol::jg_domain::event::EventLine;
use jg_protocol::jg_domain::snapshot::LogRef;
use jg_protocol::paths::SocketName;
use jg_protocol::{
    BUILD, ClientMessage, CommandBody, MAX_BLOB_CHUNK, PROTOCOL_VERSION, PushEvent, ReplyBody,
    ReplyResult, ServiceMessage,
};
use tokio::sync::{mpsc, oneshot};

const START_TRIES: u32 = 30;
const START_GAP: Duration = Duration::from_millis(100);
const RECONNECT_TRIES: u32 = 10;
const RECONNECT_GAP: Duration = Duration::from_secs(1);
const WELCOME_TIMEOUT: Duration = Duration::from_secs(2);

pub type LocalFuture<T> = Pin<Box<dyn Future<Output = T>>>;

/// What the views read from the service. Tests serve fixture files instead.
pub trait DataSource {
    /// The whole file, read in chunks.
    fn read_blob(
        &self,
        project: &ProjectId,
        path: &RelPath,
    ) -> LocalFuture<Result<Vec<u8>, String>>;
    fn read_log(
        &self,
        project: &ProjectId,
        log: &LogRef,
        from: u32,
        max: u32,
    ) -> LocalFuture<Result<Vec<EventLine>, String>>;
}

#[derive(Clone, Debug)]
pub struct ClientConfig {
    pub socket: SocketName,
    /// Passed on to a service that the client starts.
    pub socket_arg: Option<String>,
    /// `jamgoblind`, next to the app.
    pub service_program: PathBuf,
    /// The service runs from a folder of its build in here. `None` runs it from its own place.
    pub versions: Option<PathBuf>,
    /// The service writes it at start. `Hello` sends its text.
    pub director_token: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClientEvent {
    Connected,
    Reconnecting,
    Failed(Failure),
    Push(Box<PushEvent>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// Only a damaged install gives this: the app and the service are from one build.
    VersionMismatch,
    Unreachable,
}

type Request = (CommandBody, oneshot::Sender<ReplyResult>);

#[derive(Clone)]
pub struct ServiceClient {
    requests: mpsc::UnboundedSender<Request>,
}

impl ServiceClient {
    pub fn start(config: ClientConfig) -> (Self, mpsc::UnboundedReceiver<ClientEvent>) {
        let (requests, inbox) = mpsc::unbounded_channel();
        let (events, outbox) = mpsc::unbounded_channel();
        let spawned = std::thread::Builder::new()
            .name("service-client".into())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                match runtime {
                    Ok(runtime) => runtime.block_on(run(config, inbox, events)),
                    Err(_) => {
                        let _ = events.send(ClientEvent::Failed(Failure::Unreachable));
                    }
                }
            });
        if spawned.is_err() {
            eprintln!("jamgoblin: cannot start the service client thread");
        }
        (Self { requests }, outbox)
    }

    /// Sends a command whose reply says nothing new.
    pub fn send(&self, body: CommandBody) {
        let _ = self.requests.send((body, oneshot::channel().0));
    }

    pub async fn command(&self, body: CommandBody) -> ReplyResult {
        let (reply, answer) = oneshot::channel();
        if self.requests.send((body, reply)).is_err() {
            return error("the service client stopped");
        }
        answer
            .await
            .unwrap_or_else(|_| error("the connection to the service was lost"))
    }
}

fn error(message: &str) -> ReplyResult {
    ReplyResult::Error {
        message: message.to_owned(),
    }
}

/// A reply as a `Result`: `Rejected` and `Error` give their text.
pub fn reply_body(result: ReplyResult) -> Result<ReplyBody, String> {
    match result {
        ReplyResult::Ok(body) => Ok(body),
        ReplyResult::Rejected { reason } => Err(reason),
        ReplyResult::Error { message } => Err(message),
    }
}

impl DataSource for ServiceClient {
    fn read_blob(
        &self,
        project: &ProjectId,
        path: &RelPath,
    ) -> LocalFuture<Result<Vec<u8>, String>> {
        let client = self.clone();
        let (project, path) = (project.clone(), path.clone());
        Box::pin(async move {
            let mut bytes = Vec::new();
            let mut hash: Option<ContentHash> = None;
            loop {
                let body = reply_body(
                    client
                        .command(CommandBody::ReadBlob {
                            project: project.clone(),
                            path: path.clone(),
                            offset: bytes.len() as u64,
                            len: MAX_BLOB_CHUNK,
                        })
                        .await,
                )?;
                let ReplyBody::BlobChunk {
                    bytes: chunk,
                    total_len,
                    content_hash,
                } = body
                else {
                    return Err("unexpected reply".to_owned());
                };
                if hash.get_or_insert_with(|| content_hash.clone()) != &content_hash {
                    // The file changed between chunks: start again.
                    bytes.clear();
                    hash = None;
                    continue;
                }
                bytes.extend(chunk);
                if bytes.len() as u64 >= total_len {
                    return Ok(bytes);
                }
            }
        })
    }

    fn read_log(
        &self,
        project: &ProjectId,
        log: &LogRef,
        from: u32,
        max: u32,
    ) -> LocalFuture<Result<Vec<EventLine>, String>> {
        let client = self.clone();
        let body = CommandBody::ReadLog {
            project: project.clone(),
            log: log.clone(),
            from,
            max,
        };
        Box::pin(async move {
            match reply_body(client.command(body).await)? {
                ReplyBody::LogLines { lines } => Ok(lines),
                _ => Err("unexpected reply".to_owned()),
            }
        })
    }
}

/// What a new connection sends again: the opened projects and the subscriptions.
#[derive(Default)]
struct Memory {
    opened: Vec<PathBuf>,
    subscribed: Vec<ProjectId>,
}

impl Memory {
    fn note(&mut self, body: &CommandBody) {
        match body {
            CommandBody::OpenProject { path } if !self.opened.contains(path) => {
                self.opened.push(path.clone());
            }
            CommandBody::Subscribe { project } if !self.subscribed.contains(project) => {
                self.subscribed.push(project.clone());
            }
            CommandBody::Unsubscribe { project } => self.subscribed.retain(|id| id != project),
            _ => {}
        }
    }
}

async fn run(
    config: ClientConfig,
    mut requests: mpsc::UnboundedReceiver<Request>,
    events: mpsc::UnboundedSender<ClientEvent>,
) {
    let mut memory = Memory::default();
    let mut stream = match connect(&config, START_TRIES, START_GAP).await {
        Ok(stream) => stream,
        Err(failure) => {
            let _ = events.send(ClientEvent::Failed(failure));
            return;
        }
    };
    let _ = events.send(ClientEvent::Connected);
    loop {
        if !serve(stream, &mut requests, &events, &mut memory).await {
            return;
        }
        let _ = events.send(ClientEvent::Reconnecting);
        stream = match connect(&config, RECONNECT_TRIES, RECONNECT_GAP).await {
            Ok(stream) => stream,
            Err(failure) => {
                let _ = events.send(ClientEvent::Failed(failure));
                return;
            }
        };
        let _ = events.send(ClientEvent::Connected);
        let mut stream_ref = &*stream;
        let again = memory
            .opened
            .iter()
            .map(|path| CommandBody::OpenProject { path: path.clone() })
            .chain(
                memory
                    .subscribed
                    .iter()
                    .map(|project| CommandBody::Subscribe {
                        project: project.clone(),
                    }),
            );
        // Replies to these ids match no request, so they are dropped.
        for body in again {
            let command = ClientMessage::Command { id: 0, body };
            if write_frame(&mut stream_ref, &command).await.is_err() {
                break;
            }
        }
    }
}

fn name(socket: &SocketName) -> std::io::Result<Name<'_>> {
    match socket {
        SocketName::Unix(path) => path.as_os_str().to_fs_name::<GenericFilePath>(),
        SocketName::Pipe(pipe) => pipe.as_str().to_fs_name::<GenericFilePath>(),
    }
}

/// Connects and says Hello. If nothing answers, starts the service once, then tries `tries` times.
/// A service that closes without a reply is tried again too: it may have opened its socket but not
/// yet written the director token, or it may be stopping.
async fn connect(config: &ClientConfig, tries: u32, gap: Duration) -> Result<Arc<Stream>, Failure> {
    let mut started = false;
    for _ in 0..=tries {
        if let Ok(name) = name(&config.socket)
            && let Ok(stream) = Stream::connect(name).await
        {
            match handshake(stream, &config.director_token).await {
                Err(Failure::Unreachable) => {}
                result => return result,
            }
        }
        if !started {
            started = true;
            start_service(config);
        }
        tokio::time::sleep(gap).await;
    }
    Err(Failure::Unreachable)
}

async fn handshake(stream: Stream, token_file: &Path) -> Result<Arc<Stream>, Failure> {
    let stream = Arc::new(stream);
    let mut stream_ref = &*stream;
    let hello = ClientMessage::Hello {
        protocol_version: PROTOCOL_VERSION,
        client_build: BUILD.to_owned(),
        director_token: std::fs::read_to_string(token_file).ok(),
        session_token: None,
    };
    write_frame(&mut stream_ref, &hello)
        .await
        .map_err(|_| Failure::Unreachable)?;
    match tokio::time::timeout(WELCOME_TIMEOUT, read_frame(&mut stream_ref)).await {
        Ok(Ok(Some(ServiceMessage::Welcome { .. }))) => Ok(stream),
        Ok(Ok(Some(ServiceMessage::VersionMismatch { .. }))) => Err(Failure::VersionMismatch),
        _ => Err(Failure::Unreachable),
    }
}

/// Starts `jamgoblind` in the background. It never stops another service: a second one exits by itself.
fn start_service(config: &ClientConfig) {
    let program = config
        .versions
        .as_ref()
        .and_then(|versions| versioned(&config.service_program, &versions.join(BUILD)))
        .unwrap_or_else(|| config.service_program.clone());
    let mut command = std::process::Command::new(program);
    if let Some(socket) = &config.socket_arg {
        command.args(["--socket", socket]);
    }
    command
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    if let Ok(mut child) = command.spawn() {
        // Collects the exit status, so no zombie stays behind.
        let _ = std::thread::Builder::new()
            .name("service-wait".into())
            .spawn(move || child.wait());
    }
}

/// Copies the service and the agents' shim into the folder of this build, so an update of the app
/// never replaces the files of a service that still works. `None` when that is not possible.
fn versioned(service: &Path, folder: &Path) -> Option<PathBuf> {
    let shim = service.with_file_name(format!("jamgoblin-mcp{}", std::env::consts::EXE_SUFFIX));
    for program in [&shim, service] {
        let target = folder.join(program.file_name()?);
        if let Err(error) = copy_new(program, &target) {
            eprintln!("jamgoblin: cannot copy {}: {error}", program.display());
            if !target.is_file() {
                return None;
            }
        }
    }
    Some(folder.join(service.file_name()?))
}

fn copy_new(from: &Path, to: &Path) -> std::io::Result<()> {
    let new = from.metadata()?;
    if let Ok(old) = to.metadata()
        && old.len() == new.len()
        && old.modified()? >= new.modified()?
    {
        return Ok(());
    }
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder)?;
    }
    // A rename, so a service that runs keeps its own file.
    let part = to.with_extension(format!("part-{}", std::process::id()));
    let copied = std::fs::copy(from, &part).and_then(|_| std::fs::rename(&part, to));
    if copied.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    copied
}

/// Serves one connection. Returns false when the app closed the client, true when the connection is lost.
async fn serve(
    stream: Arc<Stream>,
    requests: &mut mpsc::UnboundedReceiver<Request>,
    events: &mpsc::UnboundedSender<ClientEvent>,
    memory: &mut Memory,
) -> bool {
    // `read_frame` is not cancel-safe, so a task of its own reads the frames.
    let (frames_tx, mut frames) = mpsc::unbounded_channel();
    let reader_stream = Arc::clone(&stream);
    let reader = tokio::spawn(async move {
        let mut reader = &*reader_stream;
        while let Ok(Some(message)) = read_frame::<_, ServiceMessage>(&mut reader).await {
            if frames_tx.send(message).is_err() {
                break;
            }
        }
    });
    let mut writer = &*stream;
    let mut pending: HashMap<u64, oneshot::Sender<ReplyResult>> = HashMap::new();
    let mut next_id = 0;
    let lost = loop {
        tokio::select! {
            frame = frames.recv() => match frame {
                Some(ServiceMessage::Reply { id, result }) => {
                    if let Some(reply) = pending.remove(&id) {
                        let _ = reply.send(result);
                    }
                }
                Some(ServiceMessage::Push(event)) => {
                    let _ = events.send(ClientEvent::Push(Box::new(event)));
                }
                Some(_) => {}
                None => break true,
            },
            request = requests.recv() => {
                let Some((body, reply)) = request else { break false };
                memory.note(&body);
                next_id += 1;
                pending.insert(next_id, reply);
                let command = ClientMessage::Command { id: next_id, body };
                if write_frame(&mut writer, &command).await.is_err() {
                    break true;
                }
            }
        }
    };
    reader.abort();
    lost
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_service_runs_from_the_folder_of_its_build() {
        let home = tempfile::tempdir().unwrap();
        let app = home.path().join("app");
        std::fs::create_dir(&app).unwrap();
        let name = |name: &str| format!("{name}{}", std::env::consts::EXE_SUFFIX);
        let service = app.join(name("jamgoblind"));
        let folder = home.path().join("versions/1.0.0");
        assert_eq!(versioned(&service, &folder), None, "nothing to copy");

        std::fs::write(&service, "one").unwrap();
        std::fs::write(app.join(name("jamgoblin-mcp")), "shim").unwrap();
        let copy = versioned(&service, &folder).unwrap();
        assert_eq!(copy, folder.join(name("jamgoblind")));
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "one");
        assert!(folder.join(name("jamgoblin-mcp")).is_file());

        std::fs::write(&service, "newer").unwrap();
        versioned(&service, &folder).unwrap();
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "newer");
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
    }
}
