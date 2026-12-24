//! The window views. They read the models and never touch files.

pub mod assets;
pub mod away;
pub mod bar;
pub mod chat;
pub mod compare;
pub mod department;
pub mod director;
mod first_minutes;
pub mod game_parts;
pub mod kit;
pub mod nav;
pub mod needs_you;
pub mod new_game;
pub mod notes;
pub mod parts;
pub mod play;
pub mod point;
pub mod question;
pub mod rights;
pub mod root;
pub mod settings;
pub mod shelf;
pub mod stage;
pub mod tasks;
pub mod waits;

use jg_protocol::jg_domain::task::Department;

use crate::words;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    // These have the whole window, with no sidebar.
    Shelf,
    NewGame,
    Play,
    Parts,
    #[default]
    Studio,
    Chat,
    NeedsYou,
    Tasks,
    Assets,
    Rights,
    Settings,
    Department(Department),
}

impl Screen {
    /// The sidebar entries, in order.
    pub const NAV: [Self; 7] = [
        Self::Studio,
        Self::Chat,
        Self::NeedsYou,
        Self::Tasks,
        Self::Assets,
        Self::Rights,
        Self::Settings,
    ];

    /// The screen id of design file 46.
    pub fn id(self) -> String {
        match self {
            Self::Shelf => "shelf".into(),
            Self::NewGame => "new-game".into(),
            Self::Play => "play".into(),
            Self::Parts => "parts".into(),
            Self::Studio => "studio".into(),
            Self::Chat => "chat".into(),
            Self::NeedsYou => "needs-you".into(),
            Self::Tasks => "tasks".into(),
            Self::Assets => "assets".into(),
            Self::Rights => "rights".into(),
            Self::Settings => "settings".into(),
            Self::Department(department) => format!("department-{}", department.as_str()),
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Shelf => words::YOUR_GAMES,
            Self::NewGame => words::NEW_GAME,
            Self::Play => words::PLAY,
            Self::Parts => words::PARTS,
            Self::Studio => words::STUDIO,
            Self::Chat => words::CHAT,
            Self::NeedsYou => words::NEEDS_YOU_SCREEN,
            Self::Tasks => words::TASKS,
            Self::Assets => words::ASSETS,
            Self::Rights => words::USAGE_RIGHTS,
            Self::Settings => words::SETTINGS,
            Self::Department(department) => department_name(department),
        }
    }
}

pub fn department_name(department: Department) -> &'static str {
    match department {
        Department::Producer => words::PRODUCER,
        Department::Art => words::ART,
        Department::Audio => words::AUDIO,
        Department::Story => words::STORY,
        Department::Code => words::CODE,
        Department::Qa => words::SECOND_OPINION,
    }
}
