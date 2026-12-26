//! The open projects: one snapshot and one broadcast channel each.

use std::collections::HashMap;
use std::fs::{self, File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, Once, PoisonError, RwLock};

use anyhow::{Context as _, anyhow};
use jg_domain::SCHEMA_VERSION;
use jg_domain::asset::{parse_rights, write_rights};
use jg_domain::common::{Entry, ProjectId, RelPath};
use jg_domain::event::Role;
use jg_domain::project::Target;
use jg_domain::snapshot::{GAME_PREVIEW, LogRef, ProjectSnapshot, RunState, replay_start};
use jg_protocol::{
    GAME_IN_USE, Glance, MAX_BLOB_CHUNK, PlayBuild, PushEvent, ReplyBody, ReplyResult, WebBuild,
};
use jg_store::StoreError;
use tokio::sync::broadcast;

use crate::builds::{self, WebFolders};
use crate::git::Repo;
use crate::new_game;
use crate::producer::{self, Producer};
use crate::recorder::OwnWrites;
use crate::scheduler::Work;
use crate::tools::find;
use crate::watch::Watcher;

/// Enough for a burst of replay events. A slower client gets `Lagged`, then a fresh snapshot.
const CHANNEL_CAPACITY: usize = 4096;

pub struct Projects {
    replay: Option<f64>,
    data: PathBuf,
    open: Mutex<HashMap<ProjectId, Arc<LoadedProject>>>,
}

pub struct LoadedProject {
    pub id: ProjectId,
    pub root: PathBuf,
    snapshot: RwLock<ProjectSnapshot>,
    pub events: broadcast::Sender<PushEvent>,
    /// The service's own writes, which the watcher ignores.
    pub own_writes: OwnWrites,
    /// Held while the service reads, changes and writes a file of the project.
    writes: Mutex<()>,
    /// An idea with no game yet, in `Projects::drafts`.
    pub draft: bool,
    pub web_folders: WebFolders,
    web_build: Mutex<Option<WebBuild>>,
    /// One folder with the game's program for each version of the game's files on `main`.
    pub plays: PathBuf,
    play_build: Mutex<Option<PlayBuild>>,
    pub producer: Mutex<Producer>,
    pub work: Work,
    replay: Option<f64>,
    replay_started: Once,
    /// Held while the project is open, so an older service that still runs never writes to it too.
    _lock: Option<File>,
    _watcher: Option<Watcher>,
}

impl Projects {
    pub fn new(replay: Option<f64>, data: PathBuf) -> Self {
        Self {
            replay,
            data,
            open: Mutex::default(),
        }
    }

    pub fn get(&self, id: &ProjectId) -> Option<Arc<LoadedProject>> {
        self.lock().get(id).cloned()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, HashMap<ProjectId, Arc<LoadedProject>>> {
        self.open.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn drafts(&self) -> PathBuf {
        self.data.join("drafts")
    }

    /// Makes a draft for a new idea and opens it. The ideas before it go.
    pub async fn draft(&self, targets: Vec<Target>) -> ReplyResult {
        self.drop_drafts();
        let drafts = self.drafts();
        self.make(move || new_game::draft(&drafts, targets)).await
    }

    /// Makes the game of a draft in a new folder inside `parent`, and opens it. The draft goes.
    pub async fn create(&self, draft: &LoadedProject, parent: PathBuf) -> ReplyResult {
        let root = draft.root.clone();
        let made = self.make(move || {
            let snapshot = jg_store::load_project(&root)?;
            let card = snapshot.card.context("the game has no card yet")?;
            let card = card.parsed.map_err(|failure| anyhow!(failure.problem))?;
            let config = snapshot
                .config
                .parsed
                .map_err(|failure| anyhow!(failure.problem))?;
            new_game::create(&parent, &card, config.targets, Some(&root))
        });
        let made = made.await;
        if matches!(made, ReplyResult::Ok(_)) {
            self.drop_drafts();
        }
        made
    }

    /// A draft whose producer still works stays until the next time.
    fn drop_drafts(&self) {
        let Ok(folders) = fs::read_dir(self.drafts()) else {
            return;
        };
        for folder in folders.flatten() {
            let Ok(root) = folder.path().canonicalize() else {
                continue;
            };
            let id = ProjectId::from_canonical_path(&root.to_string_lossy());
            let mut open = self.lock();
            if let Some(draft) = open.get(&id) {
                if producer::is_working(draft) {
                    continue;
                }
                draft.work.forget();
                open.remove(&id);
            }
            drop(open);
            if let Err(error) = fs::remove_dir_all(&root) {
                tracing::warn!(%error, "cannot delete a draft");
            }
        }
    }

    /// Makes a folder and opens it.
    async fn make(
        &self,
        make: impl FnOnce() -> anyhow::Result<PathBuf> + Send + 'static,
    ) -> ReplyResult {
        if self.replay.is_some() {
            return rejected("a demo cannot make a game");
        }
        let path = match tokio::task::spawn_blocking(make).await {
            Ok(Ok(path)) => path,
            Ok(Err(error)) => {
                tracing::warn!(%error, "cannot make a game");
                return rejected(format!("{error:#}"));
            }
            Err(error) => return internal(&error),
        };
        match self.open(path.clone()).await {
            ReplyResult::Ok(ReplyBody::Opened { project }) => {
                ReplyResult::Ok(ReplyBody::Created { project, path })
            }
            other => other,
        }
    }

    /// What the shelf shows of a game. It opens nothing.
    pub async fn glance(&self, path: PathBuf) -> ReplyResult {
        let loaded = tokio::task::spawn_blocking(move || {
            let root = path.canonicalize()?;
            let snapshot = jg_store::load_project(&root)?;
            let picture = fs::read(root.join(GAME_PREVIEW)).unwrap_or_default();
            Ok((root, snapshot, picture))
        });
        let (root, snapshot, picture) = match loaded.await {
            Ok(Ok(loaded)) => loaded,
            Ok(Err(error)) => return store_error(&error),
            Err(error) => return internal(&error),
        };
        let id = ProjectId::from_canonical_path(&root.to_string_lossy());
        let live = self.get(&id).is_some_and(|project| project.work.is_live());
        ReplyResult::Ok(ReplyBody::Glance(Box::new(glance(
            &snapshot, picture, live,
        ))))
    }

    pub async fn open(&self, path: PathBuf) -> ReplyResult {
        let loaded = tokio::task::spawn_blocking(move || {
            let root = path.canonicalize().map_err(StoreError::from)?;
            restore_logs(&root);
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
            let lock = match self.lock_project(&id) {
                Ok(lock) => lock,
                Err(result) => return result,
            };
            if self.replay.is_none()
                && let Err(error) = move_files(&root)
            {
                tracing::warn!(%error, "cannot move the game to the new format");
            }
            tracing::info!(project = id.as_str(), root = %root.display(), "project opened");
            let draft = self
                .drafts()
                .canonicalize()
                .is_ok_and(|drafts| root.parent() == Some(&drafts));
            let project = LoadedProject::new(
                id.clone(),
                root,
                snapshot,
                draft,
                self.replay,
                &self.data,
                lock,
            );
            open.insert(id.clone(), project);
        }
        ReplyResult::Ok(ReplyBody::Opened { project: id })
    }

    /// A lock of the operating system: it ends with the service, also after a crash. A replayed
    /// project is read-only and takes none.
    fn lock_project(&self, id: &ProjectId) -> Result<Option<File>, ReplyResult> {
        if self.replay.is_some() {
            return Ok(None);
        }
        let folder = self.data.join("locks");
        let lock = fs::create_dir_all(&folder)
            .and_then(|()| File::create(folder.join(format!("{}.lock", id.as_str()))));
        let error = match lock {
            Ok(lock) => match lock.try_lock() {
                Ok(()) => return Ok(Some(lock)),
                Err(TryLockError::WouldBlock) => {
                    return Err(rejected(GAME_IN_USE));
                }
                Err(TryLockError::Error(error)) => error,
            },
            Err(error) => error,
        };
        Err(ReplyResult::Error {
            message: format!("cannot lock the game: {error}"),
        })
    }
}

impl LoadedProject {
    fn new(
        id: ProjectId,
        root: PathBuf,
        snapshot: ProjectSnapshot,
        draft: bool,
        replay: Option<f64>,
        data: &Path,
        lock: Option<File>,
    ) -> Arc<Self> {
        let web_folders = WebFolders::new(data, &id);
        let plays = data.join("plays").join(id.as_str());
        let work = Work::new(data, &id);
        let web_build = builds::last_web_build(&root, &web_folders);
        let (events, _) = broadcast::channel(CHANNEL_CAPACITY);
        let own_writes = OwnWrites::default();
        Arc::new_cyclic(|weak| Self {
            _watcher: replay
                .is_none()
                .then(|| crate::watch::start(weak.clone(), &root, own_writes.clone()))
                .flatten(),
            own_writes,
            writes: Mutex::default(),
            draft,
            web_folders,
            web_build: Mutex::new(web_build),
            plays,
            play_build: Mutex::default(),
            producer: Mutex::default(),
            work,
            _lock: lock,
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

    pub fn is_replayed(&self) -> bool {
        self.replay.is_some()
    }

    /// The builds that a new client must know.
    pub fn builds(&self) -> Vec<PushEvent> {
        let web = self.lock_web_build().clone();
        let play = self.lock_play_build().clone();
        web.map(|build| self.web_build_push(build))
            .into_iter()
            .chain(play.map(|build| PushEvent::PlayBuild {
                project: self.id.clone(),
                version: None,
                build,
            }))
            .collect()
    }

    /// Marks the web build as running. False when it already runs.
    pub fn start_web_build(&self) -> bool {
        let mut current = self.lock_web_build();
        if matches!(*current, Some(WebBuild::Building { .. })) {
            return false;
        }
        let build = WebBuild::Building { line: None };
        *current = Some(build.clone());
        drop(current);
        let _ = self.events.send(self.web_build_push(build));
        true
    }

    pub fn set_web_build(&self, build: WebBuild) {
        *self.lock_web_build() = Some(build.clone());
        let _ = self.events.send(self.web_build_push(build));
    }

    fn lock_web_build(&self) -> std::sync::MutexGuard<'_, Option<WebBuild>> {
        self.web_build
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn web_build_push(&self, build: WebBuild) -> PushEvent {
        PushEvent::WebBuild {
            project: self.id.clone(),
            build,
        }
    }

    /// Marks the program as asked for. False when it is already.
    pub fn ask_play_build(&self) -> bool {
        let mut current = self.lock_play_build();
        if matches!(*current, Some(PlayBuild::Building { .. })) {
            return false;
        }
        *current = Some(PlayBuild::Building { line: None });
        true
    }

    pub fn waits_for_play(&self) -> bool {
        matches!(*self.lock_play_build(), Some(PlayBuild::Building { .. }))
    }

    pub fn set_play_build(&self, build: PlayBuild) {
        *self.lock_play_build() = Some(build.clone());
        self.push_play_build(None, build);
    }

    /// The program of `main` is not the one of its files any more.
    pub fn forget_play_build(&self) {
        *self.lock_play_build() = None;
    }

    pub fn push_play_build(&self, version: Option<u32>, build: PlayBuild) {
        let _ = self.events.send(PushEvent::PlayBuild {
            project: self.id.clone(),
            version,
            build,
        });
    }

    fn lock_play_build(&self) -> std::sync::MutexGuard<'_, Option<PlayBuild>> {
        self.play_build
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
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

    pub async fn reload_now(self: &Arc<Self>) {
        let project = Arc::clone(self);
        if let Err(error) = tokio::task::spawn_blocking(move || project.reload()).await {
            tracing::error!(%error, "reload failed");
        }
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
        self.work.wake();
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
    /// Changes one task or decision file (blocking). `change` gets the files on disk now, and
    /// returns the path, the new text and the answer.
    pub fn write_item(
        &self,
        change: impl FnOnce(&ProjectSnapshot) -> Result<(RelPath, String, String), String>,
    ) -> Result<String, String> {
        self.write_items(|snapshot| {
            change(snapshot).map(|(path, text, answer)| (vec![(path, text)], answer))
        })
    }

    /// As [`Self::write_item`], for any number of files.
    pub fn write_items<T>(
        &self,
        change: impl FnOnce(&ProjectSnapshot) -> Result<(Vec<(RelPath, String)>, T), String>,
    ) -> Result<T, String> {
        let _writes = self.writes.lock().unwrap_or_else(PoisonError::into_inner);
        let snapshot = jg_store::load_project(&self.root).map_err(|error| error.to_string())?;
        let (files, answer) = change(&snapshot)?;
        for (path, text) in &files {
            jg_store::write_file(&self.root, path, text)
                .map_err(|error| format!("cannot write {path}: {error}"))?;
        }
        if !files.is_empty() {
            self.reload();
        }
        Ok(answer)
    }

    /// After a task moved or deleted files: the usage-rights record of a moved file follows it, and
    /// the record of a deleted file goes too (blocking).
    pub fn tidy_rights(&self) -> Result<(), StoreError> {
        let _writes = self.writes.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = self.root.join(".jamgoblin/rights");
        if !folder.is_dir() {
            return Ok(());
        }
        let mut assets = jg_store::load_project(&self.root)?.assets;
        assets.retain(|asset| asset.rights.is_none());
        for file in fs::read_dir(&folder)? {
            let file = file?.path();
            let name = file.file_name().unwrap_or_default().to_string_lossy();
            let path = RelPath::new(format!(".jamgoblin/rights/{name}"));
            // A file that is not a record is a failed check already.
            let Ok(mut record) = parse_rights(&path, &fs::read_to_string(&file)?) else {
                continue;
            };
            if self.root.join(record.path.as_str()).exists() {
                continue;
            }
            let moved = assets
                .iter()
                .position(|asset| asset.content_hash == record.content_hash);
            match moved {
                Some(moved) => {
                    record.path = assets.remove(moved).media;
                    jg_store::write_file(&self.root, &path, &write_rights(&record))?;
                }
                None => fs::remove_file(&file)?,
            }
        }
        self.reload();
        Ok(())
    }
}

fn glance(snapshot: &ProjectSnapshot, picture: Vec<u8>, live: bool) -> Glance {
    let config = snapshot.config.ok();
    let card = snapshot.card.as_ref().and_then(Entry::ok);
    let runs = || snapshot.runs.iter().filter(|run| run.role == Role::Worker);
    let works_on = runs()
        .filter(|run| live && run.state == RunState::Working)
        .find_map(|run| {
            let (_, task) = find(&snapshot.tasks, |task| Some(task.id) == run.task)?;
            Some((task.department, task.title.clone()))
        });
    let decisions = snapshot.decisions.iter().filter_map(Entry::ok);
    let waits = decisions
        .filter(|decision| decision.is_asked(&snapshot.tasks))
        .count()
        + runs().filter(|run| run.ask.is_some()).count();
    let versions = snapshot.versions.iter().filter_map(Entry::ok);
    let made = versions.filter(|version| version.run.is_some()).count();
    Glance {
        title: config.map_or(String::new(), |config| config.title.clone()),
        colours: card.map_or(Vec::new(), |card| card.colours.clone()),
        picture,
        versions: u32::try_from(made).unwrap_or(u32::MAX),
        works_on,
        waits: u32::try_from(waits).unwrap_or(u32::MAX),
    }
}

/// A fresh clone of a game has its run logs only on their branch (blocking).
fn restore_logs(root: &Path) {
    let logs = root.join(".jamgoblin");
    if !root.join(".git").exists() || logs.join("runs").exists() || logs.join("chat").exists() {
        return;
    }
    if let Err(error) = Repo::open(root).and_then(|repo| repo.restore_runs()) {
        tracing::warn!(%error, "cannot restore the run logs");
    }
}

/// Gives the files of an older game the format of this Jam Goblin, in a commit of its own.
fn move_files(root: &Path) -> anyhow::Result<()> {
    let Some(files) = jg_store::moved_files(root)? else {
        return Ok(());
    };
    // A draft has no Git.
    let repo = root.join(".git").exists().then(|| Repo::open(root));
    let repo = repo.transpose()?;
    let commit = |message: &str| {
        repo.as_ref()
            .map_or(Ok(false), |r| r.commit_records(message))
    };
    commit("Save the project files")?;
    for (path, text) in &files {
        jg_store::write_file(root, path, text)?;
    }
    commit(&format!(
        "Move the project files to format {SCHEMA_VERSION}"
    ))?;
    Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::new_game::tests::moss_knight;

    #[test]
    fn an_older_game_moves_in_a_commit_of_its_own() {
        let home = tempfile::tempdir().unwrap();
        let root = moss_knight(home.path());
        let repo = Repo::open(&root).unwrap();
        let config = root.join("jamgoblin.toml");
        let new = fs::read_to_string(&config).unwrap();
        let old = new.replace("schema_version = 1\n", "schema_version = 0\n");
        let old = old.replace("engine =", "process_pack_version = \"0.1.0\"\nengine =");
        fs::write(&config, old).unwrap();
        repo.commit_records("An older game").unwrap();
        let task = ".jamgoblin/tasks/0001-a.md";
        jg_store::write_file(&root, &RelPath::new(task), "+++\nreviews = []\n+++\n").unwrap();

        move_files(&root).unwrap();
        let moved = repo.main_commit().unwrap();
        // This game has only the browser, which no director chose.
        let new = new.replace("targets = [\"web\"]\n", "");
        assert_eq!(fs::read_to_string(&config).unwrap(), new);
        assert_eq!(fs::read_to_string(root.join(task)).unwrap(), "+++\n+++\n");
        assert_ne!(repo.added_in(task).unwrap(), Some(moved.clone()));
        assert!(!repo.commit_records("Nothing is left").unwrap());

        move_files(&root).unwrap();
        assert_eq!(repo.main_commit().unwrap(), moved);
    }
}
