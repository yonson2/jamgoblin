//! The programs for the stage: one folder for each version of the game's files on `main`. The app
//! runs them itself, with no window (`jg-stage`).

use std::fs::File;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use anyhow::Result;
use jg_domain::version::current;
use jg_engine_bevy::{Failure, PROGRAM};
use jg_protocol::{PlayBuild, ReplyBody, ReplyResult};

use crate::git::Repo;
use crate::projects::{LoadedProject, rejected};
use crate::{Service, builds, scheduler, versions, worker};

/// The versions that stay on the disk. The director can go back to them at once.
const VERSIONS: usize = 5;

/// The program of `main` or of a version, or a build of it when there is none. The result arrives as
/// `PlayBuild` pushes.
pub async fn play(
    service: &Arc<Service>,
    project: &Arc<LoadedProject>,
    version: Option<u32>,
) -> ReplyResult {
    if project.is_replayed() {
        return rejected("a replayed project is read-only");
    }
    if !project.root.join("game/Cargo.toml").is_file() {
        return rejected("the project has no game to play");
    }
    let of = Arc::clone(project);
    let tree = match tokio::task::spawn_blocking(move || tree(&of, version)).await {
        Ok(Ok(tree)) => tree,
        Ok(Err(error)) => return rejected(format!("{error:#}")),
        Err(error) => {
            return ReplyResult::Error {
                message: error.to_string(),
            };
        }
    };
    let folder = project.plays.join(&tree);
    if folder.is_dir() {
        // The oldest folder goes first, and this one is in use again.
        let _ = File::open(&folder).and_then(|folder| folder.set_modified(SystemTime::now()));
        tell(project, version, ready(service, project, version, &tree));
    } else if !service.toolchain.can_build() {
        return rejected("install Rust first, in Settings");
    } else {
        let new = match version {
            None => project.ask_play_build(),
            Some(_) => true,
        };
        if new {
            project.push_play_build(version, PlayBuild::Building { line: None });
            scheduler::start(service, project);
            project.work.ask_play(version);
        }
    }
    ReplyResult::Ok(ReplyBody::Done)
}

/// The game's files of `main` or of a version.
fn tree(project: &LoadedProject, version: Option<u32>) -> Result<String> {
    let Some(number) = version else {
        return Repo::open(&project.root)?.game_tree();
    };
    let snapshot = project.full_snapshot();
    let version = versions::version(&snapshot, number).map_err(anyhow::Error::msg)?;
    Ok(version.tree.clone())
}

fn ready(
    service: &Service,
    project: &LoadedProject,
    version: Option<u32>,
    tree: &str,
) -> PlayBuild {
    let newest = || current(&project.full_snapshot().versions).map(|version| version.number);
    PlayBuild::Ready {
        program: project.plays.join(tree).join(PROGRAM),
        denied: service.secret_paths.clone(),
        version: version.or_else(newest),
    }
}

fn tell(project: &LoadedProject, version: Option<u32>, build: PlayBuild) {
    if version.is_some() {
        project.push_play_build(version, build);
    } else {
        project.set_play_build(build);
    }
}

/// Builds a program in the work folder of the workers. No worker runs now.
pub async fn make(service: &Arc<Service>, project: &Arc<LoadedProject>, version: Option<u32>) {
    let _guard = service.work();
    let main = project.work.main.lock().await;
    let of = Arc::clone(project);
    let tree = tokio::task::spawn_blocking(move || check_out(&of, version)).await;
    drop(main);
    match tree.map_err(Into::into).flatten() {
        Ok(tree) => keep(service, project, version, &tree).await,
        Err(error) => failed(project, version, &Failure::Engine(error)),
    }
}

/// Returns the version of the game's files.
fn check_out(project: &LoadedProject, version: Option<u32>) -> Result<String> {
    let _head = project.work.head();
    let repo = Repo::open(&project.root)?;
    if let Some(parent) = project.work.folder.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let work = repo.work_folder(&project.work.folder)?;
    work.save_task()?;
    let Some(number) = version else {
        work.checkout(&repo.main_commit()?)?;
        return repo.game_tree();
    };
    let snapshot = project.full_snapshot();
    let version = versions::version(&snapshot, number).map_err(anyhow::Error::msg)?;
    work.checkout(&versions::game_of(&repo, version, "Look at a version")?)?;
    Ok(version.tree.clone())
}

/// Keeps the program of the work folder, which has the files of `tree`. `version` is `None` when
/// they are the ones of `main`.
pub async fn keep(
    service: &Arc<Service>,
    project: &Arc<LoadedProject>,
    version: Option<u32>,
    tree: &str,
) {
    let out = project.plays.join(tree);
    let kept = async {
        if !out.is_dir() {
            std::fs::create_dir_all(&project.plays)?;
            let temp = tempfile::tempdir()?;
            let progress = |line: &str| {
                let line = Some(line.trim().to_owned());
                project.push_play_build(version, PlayBuild::Building { line });
            };
            let engine = worker::engine(service, project, PathBuf::from(temp.path()));
            engine.keep(&out, &progress).await?;
            builds::remove_older(&project.plays, &out, VERSIONS);
        }
        Ok(())
    };
    let kept = tokio::select! {
        kept = kept => kept,
        () = service.quit() => return,
    };
    if version.is_none() && moved(project, tree).await {
        // Another version is on `main` in the meantime. After `GoToVersion`, the app asks for it.
        if project.waits_for_play() {
            project.work.ask_play(None);
        }
        return;
    }
    match kept {
        Ok(()) => tell(project, version, ready(service, project, version, tree)),
        Err(failure) => failed(project, version, &failure),
    }
}

async fn moved(project: &Arc<LoadedProject>, was: &str) -> bool {
    let of = Arc::clone(project);
    let now = tokio::task::spawn_blocking(move || tree(&of, None)).await;
    matches!(now, Ok(Ok(now)) if now != was)
}

fn failed(project: &LoadedProject, version: Option<u32>, failure: &Failure) {
    let reason = match failure {
        Failure::Game { output, .. } => output.clone(),
        Failure::Engine(error) => format!("{error:#}"),
    };
    tracing::warn!(
        project = project.id.as_str(),
        reason,
        "no program for the stage"
    );
    tell(project, version, PlayBuild::Failed { reason });
}
