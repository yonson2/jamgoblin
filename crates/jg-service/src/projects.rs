//! The open projects: one snapshot and one broadcast channel each.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Once, PoisonError, RwLock};

use jg_domain::asset::artwork_asset;
use jg_domain::common::{ProjectId, RelPath};
use jg_domain::project::ProjectConfig;
use jg_domain::snapshot::{LogRef, ProjectSnapshot, replay_start};
use jg_protocol::{MAX_BLOB_CHUNK, PushEvent, ReplyBody, ReplyResult};
use jg_store::StoreError;
use tokio::sync::broadcast;

use crate::recorder::OwnWrites;
use crate::watch::Watcher;

/// Enough for a burst of replay events. A slower client gets `Lagged`, then a fresh snapshot.
const CHANNEL_CAPACITY: usize = 4096;

pub struct Projects {
    replay: Option<f64>,
    open: Mutex<HashMap<ProjectId, Arc<LoadedProject>>>,
}

pub struct LoadedProject {
    pub id: ProjectId,
    pub root: PathBuf,
    snapshot: RwLock<ProjectSnapshot>,
    pub events: broadcast::Sender<PushEvent>,
    /// The service's own writes, which the watcher ignores.
    pub own_writes: OwnWrites,
    replay: Option<f64>,
    replay_started: Once,
    _watcher: Option<Watcher>,
}

impl Projects {
    pub fn new(replay: Option<f64>) -> Self {
        Self {
            replay,
            open: Mutex::default(),
        }
    }

    pub fn get(&self, id: &ProjectId) -> Option<Arc<LoadedProject>> {
        self.lock().get(id).cloned()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<ProjectId, Arc<LoadedProject>>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub async fn open(&self, path: PathBuf) -> ReplyResult {
        let loaded = tokio::task::spawn_blocking(move || {
            let root = path.canonicalize().map_err(StoreError::from)?;
            let snapshot = jg_store::load_project(&root)?;
            Ok::<_, StoreError>((root, snapshot))
        })
        .await;
        let (root, snapshot) = match loaded {
            Ok(Ok(loaded)) => loaded,
            Ok(Err(error)) => return store_error(&error),
            Err(error) => return internal(&error),
        };
        let id = ProjectId::from_canonical_path(&root.to_string_lossy());
        let mut open = self.lock();
        if !open.contains_key(&id) {
            tracing::info!(project = id.as_str(), root = %root.display(), "project opened");
            let project = LoadedProject::new(id.clone(), root, snapshot, self.replay);
            open.insert(id.clone(), project);
        }
        ReplyResult::Ok(ReplyBody::Opened { project: id })
    }
}

impl LoadedProject {
    fn new(
        id: ProjectId,
        root: PathBuf,
        snapshot: ProjectSnapshot,
        replay: Option<f64>,
    ) -> Arc<Self> {
        let (events, _) = broadcast::channel(CHANNEL_CAPACITY);
        let own_writes = OwnWrites::default();
        Arc::new_cyclic(|weak| Self {
            _watcher: replay
                .is_none()
                .then(|| crate::watch::start(weak.clone(), &root, own_writes.clone()))
                .flatten(),
            own_writes,
            id,
            root,
            snapshot: RwLock::new(snapshot),
            events,
            replay,
            replay_started: Once::new(),
        })
    }

    /// The snapshot a client sees: in replay mode, the replay start.
    pub fn client_snapshot(&self) -> PushEvent {
        let snapshot = self.snapshot.read().unwrap_or_else(PoisonError::into_inner);
        let snapshot = if self.replay.is_some() {
            replay_start(&snapshot)
        } else {
            snapshot.clone()
        };
        PushEvent::Snapshot {
            project: self.id.clone(),
            snapshot: Box::new(snapshot),
        }
    }

    /// Replay mode: starts the replay at the first `Subscribe`, once.
    pub fn start_replay(self: &Arc<Self>) {
        if let Some(speed) = self.replay {
            self.replay_started.call_once(|| {
                tokio::spawn(crate::replay::run(Arc::clone(self), speed));
            });
        }
    }

    pub fn full_snapshot(&self) -> ProjectSnapshot {
        self.snapshot
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Loads the project again (blocking). Pushes the snapshot if it changed.
    pub fn reload(&self) {
        let snapshot = match jg_store::load_project(&self.root) {
            Ok(snapshot) => snapshot,
            Err(error) => {
                tracing::warn!(project = self.id.as_str(), %error, "reload failed");
                return;
            }
        };
        {
            let mut current = self
                .snapshot
                .write()
                .unwrap_or_else(PoisonError::into_inner);
            if *current == snapshot {
                return;
            }
            *current = snapshot;
        }
        let _ = self.events.send(self.client_snapshot());
    }

    pub async fn read_log(&self, log: LogRef, from: u32, max: u32) -> ReplyResult {
        let root = self.root.clone();
        blocking(move || {
            let path = jg_store::log_path(&root, &log).ok_or(StoreError::NotFound)?;
            let lines = jg_store::read_lines(&path, from, max)?;
            Ok(ReplyBody::LogLines { lines })
        })
        .await
    }

    pub async fn read_blob(&self, path: RelPath, offset: u64, len: u32) -> ReplyResult {
        if len > MAX_BLOB_CHUNK {
            return rejected(format!("a chunk is at most {MAX_BLOB_CHUNK} bytes"));
        }
        let root = self.root.clone();
        blocking(move || {
            let (total_len, content_hash) = jg_store::blob_info(&root, &path)?;
            let bytes = jg_store::read_chunk(&root, &path, offset, u64::from(len))?;
            Ok(ReplyBody::BlobChunk {
                bytes,
                total_len,
                content_hash,
            })
        })
        .await
    }
}

impl LoadedProject {
    pub async fn set_artwork(self: &Arc<Self>, artwork: Option<RelPath>) -> ReplyResult {
        if self.replay.is_some() {
            return rejected("a replayed project is read-only");
        }
        let project = Arc::clone(self);
        match tokio::task::spawn_blocking(move || project.write_artwork(artwork)).await {
            Ok(result) => result,
            Err(error) => internal(&error),
        }
    }

    /// Checks the choice against the files on disk now, writes `jamgoblin.toml`, and reloads.
    fn write_artwork(&self, artwork: Option<RelPath>) -> ReplyResult {
        let snapshot = match jg_store::load_project(&self.root) {
            Ok(snapshot) => snapshot,
            Err(error) => return store_error(&error),
        };
        let Some(config) = snapshot.config.ok() else {
            return rejected("jamgoblin.toml has an error; fix it first");
        };
        if let Some(path) = &artwork
            && artwork_asset(&snapshot.assets, path).is_none()
        {
            return rejected("the artwork must be a PNG file in the project");
        }
        let config = ProjectConfig {
            artwork,
            ..config.clone()
        };
        if let Err(error) = jg_store::write_config(&self.root, &config) {
            return store_error(&error);
        }
        self.reload();
        ReplyResult::Ok(ReplyBody::Done)
    }
}

async fn blocking(
    work: impl FnOnce() -> Result<ReplyBody, StoreError> + Send + 'static,
) -> ReplyResult {
    match tokio::task::spawn_blocking(work).await {
        Ok(Ok(body)) => ReplyResult::Ok(body),
        Ok(Err(error)) => store_error(&error),
        Err(error) => internal(&error),
    }
}

pub fn rejected(reason: impl Into<String>) -> ReplyResult {
    ReplyResult::Rejected {
        reason: reason.into(),
    }
}

fn internal(error: &tokio::task::JoinError) -> ReplyResult {
    tracing::error!(%error, "blocking task failed");
    ReplyResult::Error {
        message: error.to_string(),
    }
}

/// `Io` is an error. The others are plain answers about the request.
fn store_error(error: &StoreError) -> ReplyResult {
    match error {
        StoreError::Io(error) if error.kind() == std::io::ErrorKind::NotFound => {
            rejected(StoreError::NotFound.to_string())
        }
        StoreError::Io(error) => ReplyResult::Error {
            message: error.to_string(),
        },
        other => rejected(other.to_string()),
    }
}
