//! The versions of the game: one file for each change of the game on `main`, and the way back and
//! forward between them.

use std::sync::Arc;

use anyhow::{Context as _, Result};
use jg_domain::common::{Entry, RelPath, RunId, TaskId};
use jg_domain::snapshot::{GAME_PREVIEW, ProjectSnapshot};
use jg_domain::version::{
    Version, VersionState, current, go_to, keep as kept, sorted, version_path, version_picture,
    write_version,
};
use jg_protocol::{ReplyBody, ReplyResult};
use time::{OffsetDateTime, UtcOffset};

use crate::git::{FastForward, Repo};
use crate::projects::{LoadedProject, rejected};
use crate::tools::{DONE, find};
use crate::{Service, builds, worker};

const FIRST: &str = "First version";
const OWN: &str = "Your own changes";
const MAX_WHAT: usize = 200;

/// Writes the version that a run made (blocking). `before` and `tree` are the game's files before
/// and after its work went into `main`. The caller holds `Work::head`.
pub fn add(
    project: &LoadedProject,
    before: &str,
    tree: &str,
    task: TaskId,
    run: &RunId,
) -> Result<u32, String> {
    project.write_items(|snapshot| {
        let own = own(snapshot, before);
        let stands_on = own.as_ref().or(current(&snapshot.versions));
        let (_, item) = find(&snapshot.tasks, |item| item.id == task)
            .ok_or_else(|| format!("there is no task {task}"))?;
        let number = own.as_ref().map_or(next(snapshot), |own| own.number + 1);
        let new = Version {
            number,
            name: item.title.clone(),
            what: what(&item.body),
            task: Some(task),
            run: Some(run.clone()),
            tree: tree.to_owned(),
            before: stands_on.map(|version| version.number),
            // There is nothing to go back to before the first one.
            state: if stands_on.is_some() {
                VersionState::New
            } else {
                VersionState::Kept
            },
            made: now(),
            decided: None,
        };
        Ok((files(own.iter().chain([&new])), number))
    })
}

/// A version for files that no run made: the game at its start, or the director's own work. A game
/// with a card starts empty: the demo of the template is not a version of it.
fn own(snapshot: &ProjectSnapshot, tree: &str) -> Option<Version> {
    let current = current(&snapshot.versions);
    if current.is_some_and(|version| version.tree == tree)
        || (current.is_none() && snapshot.card.is_some())
    {
        return None;
    }
    let name = if current.is_none() { FIRST } else { OWN };
    Some(Version {
        number: next(snapshot),
        name: name.to_owned(),
        what: None,
        task: None,
        run: None,
        tree: tree.to_owned(),
        before: current.map(|version| version.number),
        state: VersionState::Kept,
        made: now(),
        decided: None,
    })
}

/// Writes a version for work that no run made, when there is some (blocking). The caller holds
/// `Work::head`.
pub fn add_own(project: &LoadedProject, tree: &str) -> Result<(), String> {
    project.write_items(|snapshot| Ok((files(own(snapshot, tree).iter()), ())))
}

pub async fn keep(project: &Arc<LoadedProject>, number: u32) -> ReplyResult {
    let of = Arc::clone(project);
    let written = blocking(move || {
        of.write_items(|snapshot| {
            in_game(snapshot, number)?;
            Ok((files(&kept(&snapshot.versions, number, now())), ()))
        })
    });
    match written.await {
        Ok(()) => {
            worker::save_records(project, "Keep a version").await;
            ReplyResult::Ok(ReplyBody::Done)
        }
        Err(reason) => rejected(reason),
    }
}

/// Gives the game the files of a version. The app asks for the program after that.
pub async fn go(service: &Arc<Service>, project: &Arc<LoadedProject>, number: u32) -> ReplyResult {
    if project.is_replayed() {
        return rejected("a replayed project is read-only");
    }
    let of = Arc::clone(project);
    if let Err(reason) = blocking(move || move_game(&of, number)).await {
        return rejected(reason);
    }
    project.forget_play_build();
    // Without Rust there is no build, and the stage says so.
    builds::start_web_build(service, project);
    worker::save_records(project, "Update the plan").await;
    ReplyResult::Ok(ReplyBody::Done)
}

fn move_game(project: &LoadedProject, number: u32) -> Result<(), String> {
    let _head = project.work.head();
    let plain = |error: anyhow::Error| format!("{error:#}");
    let repo = Repo::open(&project.root).map_err(plain)?;
    add_own(project, &repo.game_tree().map_err(plain)?)?;
    repo.commit_records("Update the plan").map_err(plain)?;
    let snapshot = jg_store::load_project(&project.root).map_err(|error| error.to_string())?;
    let version = version(&snapshot, number)?;
    if current(&snapshot.versions).is_some_and(|now| now.number == number) {
        return Err("the game is this version now".to_owned());
    }
    let message = format!("Go to version {number}: {}", version.name);
    let commit = game_of(&repo, version, &message).map_err(plain)?;
    if let FastForward::Blocked(paths) = repo.fast_forward(&commit).map_err(plain)? {
        return Err(format!(
            "Your edits to these files are not saved in the game yet: {}. Save them with git, then \
             try again",
            paths.join(", ")
        ));
    }
    project.write_items(|snapshot| Ok((files(&go_to(&snapshot.versions, number, now())), ())))?;
    project.tidy_rights().map_err(|error| error.to_string())?;
    let picture = project.root.join(version_picture(number).as_str());
    if picture.is_file() {
        let shown = std::fs::copy(picture, project.root.join(GAME_PREVIEW));
        shown.map_err(|error| error.to_string())?;
        project.reload();
    }
    repo.commit_records(&message).map(drop).map_err(plain)
}

/// A commit on top of `main` with the game's files of a version. `main` does not move.
pub fn game_of(repo: &Repo, version: &Version, message: &str) -> Result<String> {
    // The usage-rights records of a file go when the file goes.
    let rights = repo.added_in(version_path(version.number).as_str())?;
    repo.with_game(&version.tree, rights.as_deref(), message)
        .context("the files of this version are gone")
}

pub fn version(snapshot: &ProjectSnapshot, number: u32) -> Result<&Version, String> {
    let versions = snapshot.versions.iter().filter_map(Entry::ok);
    let mut found = versions.filter(|version| version.number == number);
    found
        .next()
        .ok_or_else(|| format!("there is no version {number}"))
}

fn in_game(snapshot: &ProjectSnapshot, number: u32) -> Result<(), String> {
    match version(snapshot, number)?.state {
        VersionState::Left => Err("the game does not have this version any more".to_owned()),
        VersionState::New | VersionState::Kept => Ok(()),
    }
}

/// One more than the highest number in a file name, so a broken file keeps its number.
fn next(snapshot: &ProjectSnapshot) -> u32 {
    let numbers = snapshot.versions.iter().filter_map(|entry| {
        let name = entry.path.file_name().trim_end_matches(".toml");
        name.parse::<u32>().ok()
    });
    numbers.max().unwrap_or(0) + 1
}

fn files<'a>(versions: impl IntoIterator<Item = &'a Version>) -> Vec<(RelPath, String)> {
    let file = |version: &Version| (version_path(version.number), write_version(version));
    versions.into_iter().map(file).collect()
}

/// The worker's last word in its task: what the player gets.
fn what(body: &str) -> Option<String> {
    let (_, text) = body.rsplit_once(&format!("\n- {DONE}"))?;
    let text = text.split("\n\n").next()?;
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut short: String = line.chars().take(MAX_WHAT).collect();
    if short.len() < line.len() {
        short.pop();
        short.push('…');
    }
    (!short.is_empty()).then_some(short)
}

/// The versions for the producer's brief.
pub fn brief(snapshot: &ProjectSnapshot) -> Vec<String> {
    let line = |version: &&Version| {
        let state = match version.state {
            VersionState::New => "in the game, the director did not try it yet",
            VersionState::Kept => "in the game",
            VersionState::Left => "the director went back, it is not in the game",
        };
        format!("{} {}: {state}", version.number, version.name)
    };
    sorted(&snapshot.versions).iter().map(line).collect()
}

/// To the second, as the file has it.
fn now() -> OffsetDateTime {
    let now = OffsetDateTime::now_utc().to_offset(UtcOffset::UTC);
    now.replace_nanosecond(0).unwrap_or(now)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    match tokio::task::spawn_blocking(work).await {
        Ok(result) => result,
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_word_of_the_worker_is_what_the_player_gets() {
        let body = "## Goal\n\nGlide.\n\n## Work log\n\n- Done: first try\n\n- Check passed: a jump\n\n- Done: He glides\n  to the gate.\n\n  More.\n";
        assert_eq!(what(body).as_deref(), Some("He glides to the gate."));
        assert_eq!(what("## Goal\n"), None);
        let long = what(&format!("x\n- Done: {}", "a ".repeat(300))).unwrap();
        assert_eq!(long.chars().count(), MAX_WHAT);
        assert!(long.ends_with('…'));
    }
}
