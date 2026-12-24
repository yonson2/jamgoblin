//! The window views. They read the models and never touch files.

pub mod away;
pub mod bar;
pub mod compare;
pub mod director;
mod first_minutes;
pub mod game_parts;
pub mod kit;
pub mod new_game;
pub mod notes;
pub mod play;
pub mod point;
pub mod question;
pub mod root;
pub mod settings;
pub mod shelf;
pub mod stage;
mod status;
pub mod waits;

use jg_protocol::jg_domain::task::Department;

use crate::words;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Shelf,
    NewGame,
    Play,
    Parts,
    Settings,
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
