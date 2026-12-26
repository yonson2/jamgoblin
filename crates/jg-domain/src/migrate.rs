//! Moves the files of an older game to the format of this Jam Goblin.
//!
//! Each change of a file of the format, also a new optional field, raises `SCHEMA_VERSION` by one
//! and adds a step. Logs are never written again: `event::parse_line` reads the older lines.

use toml_edit::{DocumentMut, value};

use crate::SCHEMA_VERSION;
use crate::common::RelPath;
use crate::frontmatter::{join, split};
use crate::project::CONFIG;

/// A step can run again on a file that it changed already: a crash can stop a move.
type Step = fn(&RelPath, &mut DocumentMut);

/// The step at `n` moves a file from version `n` to `n + 1`.
const STEPS: [Step; SCHEMA_VERSION as usize] = [to_1];

/// The text of a file of a game of version `from`, in the format of this Jam Goblin. `None` when
/// the file does not parse.
pub fn migrate(from: u32, path: &RelPath, text: &str) -> Option<String> {
    let (header, body) = if path.extension() == Some("md") {
        let (header, body) = split(text).ok()?;
        (header, Some(body))
    } else {
        (text, None)
    };
    let mut file: DocumentMut = header.parse().ok()?;
    for step in STEPS.iter().skip(from as usize) {
        step(path, &mut file);
    }
    if path.as_str() == CONFIG {
        file["schema_version"] = value(i64::from(SCHEMA_VERSION));
    }
    let header = file.to_string();
    Some(match body {
        Some(body) => join(&header, body),
        None => header,
    })
}

/// Nothing used these fields. And no director chose the places of a game that says only `web`:
/// Jam Goblin did not ask yet.
fn to_1(path: &RelPath, file: &mut DocumentMut) {
    let gone: &[&str] = if path.as_str() == CONFIG {
        let targets = file.get("targets").and_then(|targets| targets.as_array());
        let only_web = targets.is_some_and(|targets| {
            targets.len() == 1 && targets.iter().all(|target| target.as_str() == Some("web"))
        });
        if only_web {
            file.remove("targets");
        }
        &["process_pack_version", "artwork"]
    } else if path.is_in(".jamgoblin/tasks") {
        &["reviews"]
    } else if path.is_in(".jamgoblin/reviews") {
        &["reviewer_role"]
    } else {
        &[]
    };
    for field in gone {
        file.remove(field);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_of_version_0_moves() {
        let path = RelPath::new(CONFIG);
        let old = "schema_version = 0\nprocess_pack_version = \"0.1.0\"\nengine = \"bevy\"\n\
                   targets = [\"web\"]\ntitle = \"A\"\nartwork = \"art-src/a.png\"\n";
        let new = "schema_version = 1\nengine = \"bevy\"\ntitle = \"A\"\n";
        assert_eq!(migrate(0, &path, old).as_deref(), Some(new));
        assert_eq!(migrate(1, &path, new).as_deref(), Some(new));
        let chosen = old.replace("\"web\"", "\"web\", \"ios\"");
        let moved = migrate(0, &path, &chosen).unwrap();
        assert!(moved.contains("targets = [\"web\", \"ios\"]\n"), "{moved}");
        assert_eq!(migrate(0, &path, "engine = "), None);

        let path = RelPath::new(".jamgoblin/tasks/0001-a.md");
        let old = "+++\nid = \"0001\"\nreviews = [\"task\"]\n+++\nreviews = [\"mine\"]\n";
        let new = "+++\nid = \"0001\"\n+++\nreviews = [\"mine\"]\n";
        assert_eq!(migrate(0, &path, old).as_deref(), Some(new));
        assert_eq!(migrate(0, &path, "no header"), None);
    }
}
