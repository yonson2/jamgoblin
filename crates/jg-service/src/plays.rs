//! The programs for the stage: one folder for each version of the game's files on `main`. The app
//! runs them itself, with no window (`jg-stage`).

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use jg_engine_bevy::{Failure, PROGRAM};
use jg_protocol::{PlayBuild, ReplyBody, ReplyResult};

use crate::git::Repo;
use crate::projects::{LoadedProject, rejected};
use crate::{Service, builds, scheduler, worker};

/// The versions that stay on the disk. The director can go back to them at once.
const VERSIONS: usize = 5;

/// The program of `main`, or a build of it when there is none. The result arrives as `PlayBuild`
/// pushes.
pub async fn play(service: &Arc<Service>, project: &Arc<LoadedProject>) -> ReplyResult {
    if project.is_replayed() {
        return rejected("a replayed project is read-only");
    }
    if !project.root.join("game/Cargo.toml").is_file() {
        return rejected("the project has no game to play");
    }
    let of = Arc::clone(project);
    let tree = tokio::task::spawn_blocking(move || Repo::open(&of.root)?.game_tree());
    let tree = match tree.await {
        Ok(Ok(tree)) => tree,
        Ok(Err(error)) => return rejected(format!("{error:#}")),
        Err(error) => {
            return ReplyResult::Error {
                message: error.to_string(),
            };
        }
    };
    if project.plays.join(&tree).is_dir() {
        project.set_play_build(ready(service, project, &tree).await);
    } else if !service.toolchain.can_build() {
        return rejected("install Rust first, in Settings");
    } else if project.ask_play_build() {
        project.push_play_build(PlayBuild::Building { line: None });
        scheduler::start(service, project);
        project.work.ask_play();
    }
    ReplyResult::Ok(ReplyBody::Done)
}

async fn ready(service: &Service, project: &Arc<LoadedProject>, tree: &str) -> PlayBuild {
    let of = Arc::clone(project);
    let run = tokio::task::spawn_blocking(move || Repo::open(&of.root)?.game_run()).await;
    let run = run.ok().and_then(Result::ok).flatten();
    PlayBuild::Ready {
        program: project.plays.join(tree).join(PROGRAM),
        denied: service.secret_paths.clone(),
        run: run.and_then(|run| run.parse().ok()),
    }
}

/// Builds the program of `main` in the work folder of the workers. No worker runs now.
pub async fn make(service: &Arc<Service>, project: &Arc<LoadedProject>) {
    let _guard = service.work();
    let main = project.work.main.lock().await;
    let of = Arc::clone(project);
    let tree = tokio::task::spawn_blocking(move || check_out_main(&of)).await;
    drop(main);
    match tree.map_err(Into::into).flatten() {
        Ok(tree) => keep(service, project, &tree).await,
        Err(error) => failed(project, &Failure::Engine(error)),
    }
}

/// Returns the version of the game's files.
fn check_out_main(project: &LoadedProject) -> Result<String> {
    let repo = Repo::open(&project.root)?;
    if let Some(parent) = project.work.folder.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let work = repo.work_folder(&project.work.folder)?;
    work.save_task()?;
    work.checkout(&repo.main_commit()?)?;
    repo.game_tree()
}

/// Keeps the program of the version in the work folder. Its files are the ones of `tree`.
pub async fn keep(service: &Arc<Service>, project: &Arc<LoadedProject>, tree: &str) {
    let out = project.plays.join(tree);
    let kept = async {
        if !out.is_dir() {
            std::fs::create_dir_all(&project.plays)?;
            let temp = tempfile::tempdir()?;
            let progress = |line: &str| {
                project.push_play_build(PlayBuild::Building {
                    line: Some(line.trim().to_owned()),
                });
            };
            let engine = worker::engine(service, project, PathBuf::from(temp.path()));
            engine.keep(&out, &progress).await?;
            builds::remove_older(&project.plays, &out, VERSIONS);
        }
        Ok(())
    };
    tokio::select! {
        kept = kept => match kept {
            Ok(()) => project.set_play_build(ready(service, project, tree).await),
            Err(failure) => failed(project, &failure),
        },
        () = service.quit() => {}
    }
}

fn failed(project: &LoadedProject, failure: &Failure) {
    let reason = match failure {
        Failure::Game { output, .. } => output.clone(),
        Failure::Engine(error) => format!("{error:#}"),
    };
    tracing::warn!(
        project = project.id.as_str(),
        reason,
        "no program for the stage"
    );
    project.set_play_build(PlayBuild::Failed { reason });
}
