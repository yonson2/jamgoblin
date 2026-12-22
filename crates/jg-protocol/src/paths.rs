//! The per-user folders and the service socket name, for both the service and the app.
//! This module reads no environment variable: each `main` reads `JAMGOBLIN_HOME` and passes it in.

use std::fmt::{self, Write as _};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folders {
    pub runtime: PathBuf,
    pub config: PathBuf,
    pub logs: PathBuf,
    pub data: PathBuf,
    /// A folder for each build, with its service and its MCP shim.
    pub versions: PathBuf,
}

impl Folders {
    /// With a home folder (tests and `jg-shots`), every folder is inside it. Otherwise the user's folders.
    pub fn new(home: Option<PathBuf>) -> Self {
        home.map_or_else(Self::for_user, |home| Self::under(&home))
    }

    fn under(root: &Path) -> Self {
        Self {
            runtime: root.join("run"),
            config: root.join("config"),
            logs: root.join("logs"),
            data: root.join("data"),
            versions: root.join("versions"),
        }
    }

    #[cfg(target_os = "macos")]
    fn for_user() -> Self {
        directories::BaseDirs::new().map_or_else(Self::fallback, |dirs| {
            Self::under(&dirs.data_dir().join("Jam Goblin"))
        })
    }

    /// Linux: `runtime` is `$XDG_RUNTIME_DIR/jamgoblin`, or `<data>/run`. Windows: the folders from `directories`.
    #[cfg(not(target_os = "macos"))]
    fn for_user() -> Self {
        directories::ProjectDirs::from("", "", "Jam Goblin").map_or_else(Self::fallback, |dirs| {
            let data = dirs.data_dir().to_path_buf();
            Self {
                runtime: dirs
                    .runtime_dir()
                    .map_or_else(|| data.join("run"), Path::to_path_buf),
                config: dirs.config_dir().to_path_buf(),
                logs: dirs.data_local_dir().join("logs"),
                versions: data.join("versions"),
                data,
            }
        })
    }

    /// Only when the system has no home folder for the user.
    fn fallback() -> Self {
        Self::under(&std::env::temp_dir().join("jamgoblin"))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SocketName {
    Unix(PathBuf),
    Pipe(String),
}

impl fmt::Display for SocketName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unix(path) => write!(f, "{}", path.display()),
            Self::Pipe(name) => f.write_str(name),
        }
    }
}

/// The longest socket path used as it is. The limit on macOS is about 104 bytes.
pub const MAX_SOCKET_PATH: usize = 100;

/// The service socket of one build: a Unix socket on macOS and Linux, a named pipe on Windows.
pub fn service_socket(folders: &Folders, build: &str) -> SocketName {
    if cfg!(windows) {
        SocketName::Pipe(pipe_name(&folders.data, build))
    } else {
        SocketName::Unix(unix_socket_path(&folders.runtime, build))
    }
}

/// `<runtime>/director-<hash of the socket name>.token`. Each service has its own, so a second
/// service with another socket never replaces the token of the first.
pub fn director_token_path(folders: &Folders, socket: &SocketName) -> PathBuf {
    folders.runtime.join(format!(
        "director-{}.token",
        short_hash(&socket.to_string())
    ))
}

/// `<runtime>/service-<build>.sock`, or `/tmp/jamgoblin-<hash>/service.sock` when that path is too long.
pub fn unix_socket_path(runtime: &Path, build: &str) -> PathBuf {
    let path = runtime.join(format!("service-{build}.sock"));
    if path.as_os_str().len() <= MAX_SOCKET_PATH {
        return path;
    }
    let hash = short_hash(&path.to_string_lossy());
    PathBuf::from(format!("/tmp/jamgoblin-{hash}")).join("service.sock")
}

/// `\\.\pipe\jamgoblin-<build>-<hash of the data folder>`. The data folder is different for each user.
pub fn pipe_name(data: &Path, build: &str) -> String {
    format!(
        r"\\.\pipe\jamgoblin-{build}-{}",
        short_hash(&data.to_string_lossy())
    )
}

/// The first 16 hex characters of the SHA-256 hash.
fn short_hash(text: &str) -> String {
    let mut hex = String::with_capacity(16);
    for byte in &Sha256::digest(text.as_bytes())[..8] {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}
