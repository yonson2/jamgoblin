//! The director's notes: what they point at in the game, with the picture that they saw.

use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result};
use jg_domain::event::Event;
use jg_domain::note::{Note, NoteId, picture_path, take_path, time_text};
use jg_domain::snapshot::{LogRef, ProjectSnapshot};
use jg_protocol::NewNote;

use crate::runs;

const PNG: &[u8] = b"\x89PNG\r\n\x1a\n";
const MAX_PICTURE: usize = 8 << 20;
const MAX_TAKE: usize = 2 << 20;
/// The game gives the names of its things, and they go into prompts.
const MAX_THING: usize = 60;

/// What is wrong with a note, in words for the app.
pub fn refuse(new: &NewNote) -> Option<&'static str> {
    if !new.picture.starts_with(PNG) || new.picture.len() > MAX_PICTURE {
        return Some("the note's picture is not a PNG picture of at most 8 MB");
    }
    let take = serde_json::from_str::<serde::de::IgnoredAny>(&new.take);
    if take.is_err() || new.take.len() > MAX_TAKE {
        return Some("the note's take is not a take of at most 2 MB");
    }
    None
}

/// Writes the note's folder (blocking).
pub fn save(root: &Path, new: NewNote) -> Result<Note> {
    let NewNote {
        mut point,
        picture,
        take,
    } = new;
    point.thing = point.thing.as_deref().and_then(thing);
    let id = runs::new_id("n")?;
    let path = root.join(picture_path(&id).as_str());
    let folder = path.parent().context("a note has a folder")?;
    fs::create_dir_all(folder)?;
    fs::write(&path, picture)?;
    fs::write(root.join(take_path(&id).as_str()), take)?;
    Ok(Note { id, point })
}

/// The name of a thing on one short line.
pub fn thing(name: &str) -> Option<String> {
    let line = name.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = line.chars().take(MAX_THING).collect();
    (!short.is_empty()).then_some(short)
}

/// One line for an agent: where the director points.
pub fn about(note: &Note) -> String {
    let point = &note.point;
    let at = format!(
        "pixel {}, {} of a picture of {} by {}, {} into a run",
        point.x,
        point.y,
        point.size.0,
        point.size.1,
        time_text(point.step)
    );
    match &point.thing {
        Some(thing) => format!("\"{thing}\" in the game ({at})"),
        None => format!("a place in the game ({at})"),
    }
}

/// The director's words of a note, and the note, from the chat logs (blocking).
pub fn find(root: &Path, snapshot: &ProjectSnapshot, id: &NoteId) -> Option<(String, Note)> {
    let logs = snapshot.chat.iter().map(|cursor| &cursor.log);
    logs.filter(|log| matches!(log, LogRef::Chat(_)))
        .filter_map(|log| jg_store::log_path(root, log))
        .filter_map(|path| jg_store::read_lines(&path, 0, u32::MAX).ok())
        .flatten()
        .find_map(|line| match line.event {
            Event::Message {
                text,
                note: Some(note),
                ..
            } if note.id == *id => Some((text, note)),
            _ => None,
        })
}

#[cfg(test)]
pub mod tests {
    use jg_domain::note::Point;

    use super::*;

    pub fn new_note(thing: &str) -> NewNote {
        NewNote {
            point: Point {
                thing: Some(thing.to_owned()),
                x: 120,
                y: 400,
                size: (780, 1688),
                step: 14 * 60,
                version: None,
            },
            picture: [PNG, b"picture"].concat(),
            take: "{}".to_owned(),
        }
    }

    #[test]
    fn a_note_has_a_picture_and_a_take() {
        assert_eq!(refuse(&new_note("Knight")), None);
        let mut wrong = new_note("Knight");
        wrong.picture = b"GIF89a".to_vec();
        assert!(refuse(&wrong).unwrap().contains("PNG"));
        let mut wrong = new_note("Knight");
        wrong.take = "{".to_owned();
        assert!(refuse(&wrong).unwrap().contains("take"));

        let root = tempfile::tempdir().unwrap();
        let note = save(root.path(), new_note(" Moss\n knight ")).unwrap();
        assert_eq!(
            about(&note),
            "\"Moss knight\" in the game (pixel 120, 400 of a picture of 780 by 1688, 0:14 into a run)"
        );
        let picture = fs::read(root.path().join(picture_path(&note.id).as_str())).unwrap();
        assert!(picture.ends_with(b"picture"));
        assert_eq!(thing("\n"), None);
        assert_eq!(thing(&"x".repeat(100)).unwrap().len(), MAX_THING);
    }
}
