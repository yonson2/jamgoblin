//! A game with a card and a shelf with games, for the tests of the views.

use std::path::PathBuf;

use jg_app::models::chat::{ChatMessage, ChatModel};
use jg_app::models::project::ProjectModel;
use jg_app::models::shelf::ShelfModel;
use jg_protocol::Glance;
use jg_protocol::jg_domain::card::{GAME_CARD, GameCard};
use jg_protocol::jg_domain::common::{Entry, RelPath};
use jg_protocol::jg_domain::snapshot::{LogCursor, LogRef};
use jg_protocol::jg_domain::task::Department;

pub const IDEA: &str =
    "A tiny rocket brings the mail to small planets. Slow and cosy. I want to play it on my phone.";

pub fn with_card(mut project: ProjectModel) -> ProjectModel {
    let card = GameCard {
        name: "Comet Post".to_owned(),
        you_are: "A tiny rocket with a mailbag".to_owned(),
        you_do: "Fly in slow curves and drop parcels on small planets".to_owned(),
        you_win: "All parcels are home before the fuel is empty".to_owned(),
        it_feels: "Slow, warm and a bit funny".to_owned(),
        you_play_it: "On a phone, with one finger".to_owned(),
        colours: ["#2a1f80", "#7a62e0", "#ff9d7a", "#ffd9c9"]
            .map(str::to_owned)
            .to_vec(),
    };
    project.snapshot.card = Some(Entry {
        path: RelPath::new(GAME_CARD),
        parsed: Ok(card),
    });
    project
}

/// `said` has `director` or `agent`, and the words.
pub fn with_chat(mut project: ProjectModel, said: &[(&str, &str)]) -> ProjectModel {
    let log = LogRef::Chat(time::macros::date!(2026 - 12 - 24));
    let mut chat = ChatModel::new(LogCursor { log, lines: 0 });
    chat.messages = said
        .iter()
        .map(|(role, text)| ChatMessage {
            role: (*role).to_owned(),
            text: (*text).to_owned(),
            note: None,
        })
        .collect();
    project.chat = Some(chat);
    project
}

/// Two games: the goblins work on the first one, and the second one has a new version.
pub fn shelf() -> (ShelfModel, Vec<PathBuf>) {
    let games = ["/games/moss-knight", "/games/comet-post"]
        .map(PathBuf::from)
        .to_vec();
    let glance = |title: &str, colours: [&str; 4], versions, works_on| Glance {
        title: title.to_owned(),
        colours: colours.map(str::to_owned).to_vec(),
        picture: Vec::new(),
        versions,
        works_on,
        waits: 0,
    };
    let mut shelf = ShelfModel::default();
    let glances = [
        glance(
            "Moss Knight",
            ["#212f6b", "#357a5a", "#6fae1d", "#ffe08a"],
            0,
            Some((Department::Code, "Longer glide".to_owned())),
        ),
        glance(
            "Comet Post",
            ["#2a1f80", "#7a62e0", "#ff9d7a", "#ffd9c9"],
            2,
            None,
        ),
    ];
    for (path, glance) in games.iter().zip(glances) {
        shelf.set(path, Some(glance), &games);
    }
    (shelf, games)
}
