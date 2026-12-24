//! A note: the director stops the game, points at a thing and says what is wrong. The message in
//! the chat log holds the note. Its folder, `.jamgoblin/chat/notes/<id>/`, holds the picture that
//! the director saw and the take that leads to it.

use serde::{Deserialize, Serialize};

use crate::common::{RelPath, RunId};

/// The steps of a game in one second.
pub const STEPS: u32 = 60;

/// Letters, digits and `-`, like the id of a run.
pub type NoteId = RunId;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: NoteId,
    pub point: Point,
}

/// Where the director points.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    /// The name of the thing there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thing: Option<String>,
    /// In pixels of the picture.
    pub x: u32,
    pub y: u32,
    pub size: (u32, u32),
    /// The step of the run: 60 for each second.
    pub step: u32,
    /// The version of the game: the run that changed it last. The first version has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<RunId>,
}

pub fn picture_path(id: &NoteId) -> RelPath {
    RelPath::new(format!(".jamgoblin/chat/notes/{id}/picture.png"))
}

pub fn take_path(id: &NoteId) -> RelPath {
    RelPath::new(format!(".jamgoblin/chat/notes/{id}/take.json"))
}

/// The time of a step in the run, for example `0:14`.
pub fn time_text(step: u32) -> String {
    let seconds = step / STEPS;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_time_of_a_step() {
        let texts = [0, 59, 60, 14 * 60 + 59, 61 * 60].map(time_text);
        assert_eq!(texts, ["0:00", "0:00", "0:01", "0:14", "1:01"]);
    }
}
