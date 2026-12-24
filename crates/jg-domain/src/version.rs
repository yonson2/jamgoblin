//! `.jamgoblin/versions/<number>.toml`: one change of the game on `main`.

use serde::{Deserialize, Serialize};
use toml::value::Datetime;

use crate::check::CheckFailure;
use crate::common::{
    DateTime, Entry, RelPath, RunId, TaskId, TomlWriter, datetime_from_toml, field_error,
    format_datetime, parse_toml,
};

word_enum!(
    /// `New`: it is in the game, and the director did not say anything about it yet. `Kept`: it is
    /// in the game. `Left`: the director went back to a version without it.
    VersionState {
        New = "new",
        Kept = "kept",
        Left = "left",
    }
);

/// The file name holds `number`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Version {
    pub number: u32,
    pub name: String,
    /// What the player gets, in the words of the worker.
    pub what: Option<String>,
    /// Without a task and a run, the version is the start of the game or the director's own work.
    pub task: Option<TaskId>,
    pub run: Option<RunId>,
    /// The git tree of the game's files.
    pub tree: String,
    /// The version that this one changed.
    pub before: Option<u32>,
    pub state: VersionState,
    #[serde(with = "time::serde::rfc3339")]
    pub made: DateTime,
    /// When the director kept it or left it.
    #[serde(with = "time::serde::rfc3339::option")]
    pub decided: Option<DateTime>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    name: String,
    what: Option<String>,
    task: Option<TaskId>,
    run: Option<RunId>,
    tree: String,
    before: Option<u32>,
    state: VersionState,
    made: Datetime,
    decided: Option<Datetime>,
}

pub fn version_path(number: u32) -> RelPath {
    RelPath::new(format!(".jamgoblin/versions/{number:04}.toml"))
}

/// The game's picture from the check of a version. It never goes to git.
pub fn version_picture(number: u32) -> RelPath {
    RelPath::new(format!(".jamgoblin/versions/{number:04}.png"))
}

pub fn parse_version(path: &RelPath, text: &str) -> Result<Version, CheckFailure> {
    let file: File = parse_toml(path, text, 1)?;
    let number = path.file_name().trim_end_matches(".toml").parse();
    let number =
        number.map_err(|_| field_error(path, "the file name", "must be a number like 0004"))?;
    let time = |at: &Datetime| {
        datetime_from_toml(at).map_err(|problem| field_error(path, "the time", problem))
    };
    Ok(Version {
        number,
        name: file.name,
        what: file.what,
        task: file.task,
        run: file.run,
        tree: file.tree,
        before: file.before,
        state: file.state,
        made: time(&file.made)?,
        decided: file.decided.as_ref().map(time).transpose()?,
    })
}

pub fn write_version(version: &Version) -> String {
    let task = version.task.map(|task| task.to_string());
    let mut text = TomlWriter::default();
    text.str("name", &version.name)
        .opt_str("what", version.what.as_deref())
        .opt_str("task", task.as_deref())
        .opt_str("run", version.run.as_ref().map(RunId::as_str))
        .str("tree", &version.tree);
    if let Some(before) = version.before {
        text.raw("before", before);
    }
    text.str("state", version.state.as_str())
        .raw("made", format_datetime(version.made));
    if let Some(at) = version.decided {
        text.raw("decided", format_datetime(at));
    }
    text.finish()
}

/// Every version that can be read, the oldest first.
pub fn sorted(versions: &[Entry<Version>]) -> Vec<&Version> {
    let mut all: Vec<_> = versions.iter().filter_map(Entry::ok).collect();
    all.sort_by_key(|version| version.number);
    all
}

/// The version that is in the game now: the newest one that the director did not leave.
pub fn current(versions: &[Entry<Version>]) -> Option<&Version> {
    let mut all = sorted(versions).into_iter().rev();
    all.find(|version| version.state != VersionState::Left)
}

/// A version and every one that it stands on, the newest first.
fn stands_on<'a>(all: &[&'a Version], number: u32) -> Vec<&'a Version> {
    let mut found: Vec<&Version> = Vec::new();
    let mut next = Some(number);
    while let Some(version) = next.and_then(|n| all.iter().find(|version| version.number == n)) {
        // Only an older one, so a wrong file cannot make a circle.
        next = version.before.filter(|before| *before < version.number);
        found.push(version);
    }
    found
}

/// The versions that change when the director keeps one: also the new ones that it stands on.
pub fn keep(versions: &[Entry<Version>], number: u32, now: DateTime) -> Vec<Version> {
    let new = stands_on(&sorted(versions), number).into_iter();
    new.filter(|version| version.state == VersionState::New)
        .map(|version| decide(version, VersionState::Kept, now))
        .collect()
}

/// The versions that change when the game goes to one of them, back or forward. The game then has
/// that one and the ones that it stands on, and no other.
pub fn go_to(versions: &[Entry<Version>], number: u32, now: DateTime) -> Vec<Version> {
    let all = sorted(versions);
    let stays = stands_on(&all, number);
    all.iter()
        .filter_map(|version| {
            let state = if stays.iter().any(|other| other.number == version.number) {
                VersionState::Kept
            } else {
                VersionState::Left
            };
            (version.state != state).then(|| decide(version, state, now))
        })
        .collect()
}

fn decide(version: &Version, state: VersionState, now: DateTime) -> Version {
    Version {
        state,
        decided: Some(now),
        ..version.clone()
    }
}

#[cfg(test)]
mod tests {
    use time::macros::datetime;

    use super::*;

    fn version(number: u32, before: Option<u32>, state: VersionState) -> Version {
        Version {
            number,
            name: format!("Version \"{number}\""),
            what: (number > 1).then(|| "He glides\nto the gate".to_owned()),
            task: (number > 1).then_some(TaskId(number)),
            run: (number > 1).then(|| format!("r-{number}").parse().unwrap()),
            tree: "0a1b".to_owned(),
            before,
            state,
            made: datetime!(2026-12-24 10:00 UTC),
            decided: None,
        }
    }

    fn entries(versions: &[Version]) -> Vec<Entry<Version>> {
        let entry = |version: &Version| Entry {
            path: version_path(version.number),
            parsed: Ok(version.clone()),
        };
        versions.iter().map(entry).collect()
    }

    fn changed(versions: Vec<Version>) -> Vec<(u32, VersionState)> {
        let state = |version: Version| (version.number, version.state);
        versions.into_iter().map(state).collect()
    }

    const NOW: DateTime = datetime!(2026-12-24 11:30 UTC);

    #[test]
    fn a_version_is_the_same_after_a_write_and_a_read() {
        let mut kept = version(12, Some(3), VersionState::Kept);
        kept.decided = Some(NOW);
        for version in [version(1, None, VersionState::New), kept] {
            let path = version_path(version.number);
            assert_eq!(parse_version(&path, &write_version(&version)), Ok(version));
        }
        let text = write_version(&version(1, None, VersionState::New));
        assert!(parse_version(&RelPath::new("first.toml"), &text).is_err());
    }

    #[test]
    fn the_director_goes_back_and_forward() {
        use VersionState::{Kept, Left, New};
        let mut all = entries(&[
            version(1, None, Kept),
            version(2, Some(1), New),
            version(3, Some(2), New),
        ]);
        let mut go = |number: u32| {
            let changes = go_to(&all, number, NOW);
            for change in &changes {
                all[change.number as usize - 1].parsed = Ok(change.clone());
            }
            let now = current(&all).unwrap().number;
            (changed(changes), now)
        };
        assert_eq!(go(1), (vec![(2, Left), (3, Left)], 1));
        assert_eq!(go(3), (vec![(2, Kept), (3, Kept)], 3));
        assert_eq!(go(2), (vec![(3, Left)], 2));
        // A new version on top of 2 does not have 3.
        all.extend(entries(&[version(4, Some(2), New)]));
        assert_eq!(current(&all).unwrap().number, 4);
        assert_eq!(
            changed(go_to(&all, 3, NOW)),
            [(3, Kept), (4, Left)],
            "and the other way"
        );
    }

    #[test]
    fn a_kept_version_keeps_what_it_stands_on() {
        use VersionState::{Kept, Left, New};
        let all = entries(&[
            version(1, None, Kept),
            version(2, Some(1), Left),
            version(3, Some(1), New),
            version(4, Some(3), New),
            version(5, Some(4), New),
        ]);
        assert_eq!(changed(keep(&all, 4, NOW)), [(4, Kept), (3, Kept)]);
        assert_eq!(keep(&all, 4, NOW)[0].decided, Some(NOW));
        assert_eq!(keep(&all, 1, NOW), []);
        assert_eq!(keep(&all, 9, NOW), []);
    }
}
