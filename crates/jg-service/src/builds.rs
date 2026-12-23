//! The web build of a game's `main`. It runs in its own work folder with its own build folder, so
//! a worker can work at the same time.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jg_domain::common::ProjectId;
use jg_engine_bevy::{Engine, Failure};
use jg_protocol::{PushEvent, ReplyBody, ReplyResult, WebBuild};

use crate::Service;
use crate::git::Repo;
use crate::projects::{LoadedProject, rejected};

/// Where the service builds one game for the web: all of it is outside the game's repository.
pub struct WebFolders {
    /// The work folder. Its path never changes (cargo issue 12516).
    work: PathBuf,
    /// The build folder.
    build: PathBuf,
    /// One folder for each version of the game's files on `main`.
    exports: PathBuf,
}

impl WebFolders {
    pub fn new(data: &Path, project: &ProjectId) -> Self {
        let id = project.as_str();
        Self {
            work: data.join("worktrees").join(id).join("web"),
            build: data.join("builds").join(id).join("web"),
            exports: data.join("exports").join(id).join("web"),
        }
    }
}

/// The finished build of the current `main`, when an earlier service made one.
pub fn last_web_build(root: &Path, folders: &WebFolders) -> Option<WebBuild> {
    if !folders.exports.is_dir() {
        return None;
    }
    let repo = Repo::open(root).ok()?;
    let folder = folders.exports.join(repo.game_tree().ok()?);
    folder.is_dir().then(|| ready(&repo, folder))
}

fn ready(repo: &Repo, folder: PathBuf) -> WebBuild {
    let run = repo.game_run().ok().flatten();
    WebBuild::Ready {
        folder,
        run: run.and_then(|run| run.parse().ok()),
    }
}

/// Starts the web build. The result arrives as `WebBuild` pushes.
pub fn start_web_build(service: &Arc<Service>, project: &Arc<LoadedProject>) -> ReplyResult {
    if project.is_replayed() {
        return rejected("a replayed project is read-only");
    }
    if !project.root.join("game/Cargo.toml").is_file() {
        return rejected("the project has no game to build");
    }
    if !service.toolchain.can_build() {
        return rejected("install Rust first, in Settings");
    }
    if !project.start_web_build() {
        return rejected("the web build is running");
    }
    // The build keeps the service open, as a client does.
    let guard = service.work();
    let service = Arc::clone(service);
    let project = Arc::clone(project);
    tokio::spawn(async move {
        let _guard = guard;
        let build = match newest_web_build(&service, &project).await {
            Ok(build) => build,
            Err(Failure::Game { stage, output }) => {
                tracing::info!(project = project.id.as_str(), %stage, output, "web build failed");
                WebBuild::Failed { reason: output }
            }
            Err(Failure::Engine(error)) => {
                tracing::warn!(project = project.id.as_str(), ?error, "web build failed");
                WebBuild::Failed {
                    reason: format!("{error:#}"),
                }
            }
        };
        project.set_web_build(build);
    });
    ReplyResult::Ok(ReplyBody::Done)
}

/// Builds again when a task changed the game during the build.
async fn newest_web_build(
    service: &Service,
    project: &Arc<LoadedProject>,
) -> Result<WebBuild, Failure> {
    loop {
        let folder = web_build(service, project).await?;
        let root = project.root.clone();
        let build = tokio::task::spawn_blocking(move || -> anyhow::Result<_> {
            let repo = Repo::open(&root)?;
            let current = folder.ends_with(repo.game_tree()?);
            Ok(current.then(|| ready(&repo, folder)))
        });
        if let Some(build) = build.await?? {
            return Ok(build);
        }
    }
}

async fn web_build(service: &Service, project: &Arc<LoadedProject>) -> Result<PathBuf, Failure> {
    let checked_out = Arc::clone(project);
    let tree = tokio::task::spawn_blocking(move || check_out_main(&checked_out)).await??;
    let folders = &project.web_folders;
    let out = folders.exports.join(tree);
    if out.is_dir() {
        return Ok(out);
    }
    let temp = tempfile::tempdir()?;
    let engine = Engine {
        tools: service.toolchain.tools(),
        root: folders.work.clone(),
        build: folders.build.clone(),
        temp: temp.path().to_path_buf(),
        denied: service.secret_paths.clone(),
    };
    fs::create_dir_all(&folders.exports)?;
    // Only the last line matters, so it is a push and no more: the stored state has no line.
    let progress = |line: &str| {
        let _ = project.events.send(PushEvent::WebBuild {
            project: project.id.clone(),
            build: WebBuild::Building {
                line: Some(line.trim().to_owned()),
            },
        });
    };
    let bytes = engine.export_web(&out, &progress).await?;
    tracing::info!(project = project.id.as_str(), bytes, "web build done");
    // A browser can still play the one before it.
    remove_older(&folders.exports, &out, 2);
    Ok(out)
}

/// Returns the version of the game's files.
fn check_out_main(project: &LoadedProject) -> anyhow::Result<String> {
    let repo = Repo::open(&project.root)?;
    let commit = repo.main_commit()?;
    let tree = repo.game_tree()?;
    if let Some(parent) = project.web_folders.work.parent() {
        fs::create_dir_all(parent)?;
    }
    repo.work_folder(&project.web_folders.work)?
        .checkout(&commit)?;
    Ok(tree)
}

/// Keeps the newest version and the ones before it, `count` in all.
pub fn remove_older(versions: &Path, newest: &Path, count: usize) {
    let Ok(entries) = fs::read_dir(versions) else {
        return;
    };
    let mut older: Vec<_> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path != newest)
        .filter_map(|path| Some((fs::metadata(&path).ok()?.modified().ok()?, path)))
        .collect();
    older.sort();
    older.truncate((older.len() + 1).saturating_sub(count));
    for (_, path) in older {
        let _ = fs::remove_dir_all(path);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::time::{Duration, SystemTime};

    use super::*;

    #[test]
    fn the_last_two_exports_stay() {
        let home = tempfile::tempdir().unwrap();
        for (age, name) in ["c", "b", "a"].iter().enumerate() {
            let folder = home.path().join(name);
            fs::create_dir(&folder).unwrap();
            let time = SystemTime::now() - Duration::from_secs(60 * age as u64);
            fs::File::open(&folder).unwrap().set_modified(time).unwrap();
        }
        remove_older(home.path(), &home.path().join("c"), 9);
        assert_eq!(fs::read_dir(home.path()).unwrap().count(), 3);
        remove_older(home.path(), &home.path().join("c"), 2);
        let mut names: Vec<_> = fs::read_dir(home.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, ["b", "c"]);
    }
}
