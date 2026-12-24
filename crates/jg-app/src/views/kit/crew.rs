//! The goblins: still drawings that the app moves (`art-src/brand/crew/NOTES.md`).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use gpui_kit::{Div, Image, ImageFormat, Img, ParentElement as _, Styled as _, div, img, px};
use jg_protocol::jg_domain::task::Department;

use crate::assets::Crew;
use crate::theme::Look;

static PICTURES: LazyLock<HashMap<String, Arc<Image>>> = LazyLock::new(|| {
    Crew::iter()
        .filter_map(|file| {
            let name = file.strip_suffix(".webp")?.to_owned();
            let bytes = Crew::get(&file)?.data.into_owned();
            Some((name, Arc::new(Image::from_bytes(ImageFormat::Webp, bytes))))
        })
        .collect()
});

/// How long a goblin holds each half of its beat.
const BEAT_MS: u64 = 310;
/// The two pictures of a beat have this much room for the turn, above and beside the goblin.
const BEAT_ROOM: f32 = 1.06;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pose {
    Art,
    Audio,
    Code,
    /// The second opinion.
    Check,
    Story,
    PecAsk,
    PecCarry,
    PecJoy,
    PecPeek,
    PecPoint,
    PecSit,
    PecSleep,
    PecStuck,
}

impl Pose {
    pub const ALL: [Self; 13] = [
        Self::Art,
        Self::Audio,
        Self::Code,
        Self::Check,
        Self::Story,
        Self::PecAsk,
        Self::PecCarry,
        Self::PecJoy,
        Self::PecPeek,
        Self::PecPoint,
        Self::PecSit,
        Self::PecSleep,
        Self::PecStuck,
    ];

    /// The goblin that does the work of a department.
    pub fn at_work(department: Department) -> Self {
        match department {
            Department::Producer => Self::PecPoint,
            Department::Art => Self::Art,
            Department::Audio => Self::Audio,
            Department::Code => Self::Code,
            Department::Story => Self::Story,
            Department::Qa => Self::Check,
        }
    }

    fn file(self) -> &'static str {
        match self {
            Self::Art => "art",
            Self::Audio => "audio",
            Self::Code => "code",
            Self::Check => "check",
            Self::Story => "story",
            Self::PecAsk => "pec-ask",
            Self::PecCarry => "pec-carry",
            Self::PecJoy => "pec-joy",
            Self::PecPeek => "pec-peek",
            Self::PecPoint => "pec-point",
            Self::PecSit => "pec-sit",
            Self::PecSleep => "pec-sleep",
            Self::PecStuck => "pec-stuck",
        }
    }
}

fn picture(name: &str, height: f32) -> Img {
    img(Arc::clone(&PICTURES[name])).flex_none().h(px(height))
}

/// `in_game` gives the cream edge: this is from the studio, not from the game.
pub fn crew(pose: Pose, height: f32, in_game: bool) -> Img {
    let edge = if in_game { "-edge" } else { "" };
    picture(&format!("{}{edge}", pose.file()), height)
}

/// The goblin of a department in its two beats. With no time (less movement) it stands still.
pub fn crew_at_work(department: Department, height: f32, in_game: bool, ms: Option<u64>) -> Img {
    let pose = Pose::at_work(department);
    let Some(ms) = ms.filter(|_| department != Department::Producer) else {
        return crew(pose, height, in_game);
    };
    let edge = if in_game { "-edge" } else { "" };
    let beat = if (ms / BEAT_MS).is_multiple_of(2) {
        "a"
    } else {
        "b"
    };
    picture(&format!("{}{edge}-{beat}", pose.file()), height * BEAT_ROOM)
}

/// Pec's face beside what Pec says.
pub fn face(look: &Look) -> Div {
    div()
        .flex_none()
        .size(px(42.))
        .rounded_full()
        .overflow_hidden()
        .border(px(2.5))
        .border_color(look.line)
        .bg(look.wall_2)
        .child(
            img(Arc::clone(&PICTURES["face"]))
                .size_full()
                .rounded_full(),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_pose_has_its_pictures() {
        for pose in Pose::ALL {
            for edge in ["", "-edge"] {
                assert!(PICTURES.contains_key(&format!("{}{edge}", pose.file())));
            }
        }
        for department in ["art", "audio", "code", "check", "story"] {
            for beat in ["-a", "-b", "-edge-a", "-edge-b"] {
                assert!(PICTURES.contains_key(&format!("{department}{beat}")));
            }
        }
        assert!(PICTURES.contains_key("face"));
    }
}
