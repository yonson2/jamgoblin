//! The chat of `ProjectModel` when run events arrive from a live producer.

use std::path::Path;

use jg_app::models::project::ProjectModel;
use jg_protocol::jg_domain::common::{ProjectId, RelPath};
use jg_protocol::jg_domain::event::{EventLine, parse_line};
use jg_protocol::jg_domain::snapshot::LogRef;
use time::macros::date;

fn line(run: &str, seq: u32, event: &str) -> EventLine {
    let text =
        format!(r#"{{"v":0,"ts":"2026-12-22T10:00:00Z","run":"{run}","seq":{seq},{event}}}"#);
    parse_line(&RelPath::new("log"), 1, &text).unwrap()
}

#[test]
fn a_game_with_no_chat_shows_its_first_messages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/new-project")
        .canonicalize()
        .unwrap();
    let id = ProjectId::from_canonical_path(&root.to_string_lossy());
    let mut model = ProjectModel::from_snapshot(id, jg_store::load_project(&root).unwrap());
    let today = LogRef::Chat(date!(2026 - 12 - 22));
    let said = |model: &ProjectModel| {
        let chat = model.chat.as_ref().unwrap();
        let messages: Vec<_> = chat.messages.iter().map(|m| m.text.clone()).collect();
        (messages, chat.streaming.clone())
    };

    let hello = line(
        "c-1",
        1,
        r#""kind":"message","role":"director","text":"Hello""#,
    );
    model.apply_run_event(&today, Some(0), &hello);
    assert!(model.producer_is_working());
    let piece = line("c-1", 2, r#""kind":"text_delta","text":"Hi""#);
    model.apply_run_event(&today, None, &piece);
    assert_eq!(said(&model), (vec!["Hello".into()], "Hi".into()));

    let answer = line("c-1", 2, r#""kind":"message","role":"agent","text":"Hi!""#);
    model.apply_run_event(&today, Some(1), &answer);
    let ended = line("c-1", 3, r#""kind":"run_ended","outcome":"done""#);
    model.apply_run_event(&today, Some(2), &ended);
    assert!(!model.producer_is_working());
    assert_eq!(
        said(&model),
        (vec!["Hello".into(), "Hi!".into()], String::new())
    );

    // A late line of an older log changes nothing.
    let old = LogRef::Chat(date!(2026 - 12 - 21));
    model.apply_run_event(&old, Some(9), &hello);
    assert_eq!(said(&model).0.len(), 2);
}

#[test]
fn a_new_day_keeps_the_talk() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/new-project")
        .canonicalize()
        .unwrap();
    let id = ProjectId::from_canonical_path(&root.to_string_lossy());
    let mut model = ProjectModel::from_snapshot(id, jg_store::load_project(&root).unwrap());
    for (day, text) in [
        (date!(2026 - 12 - 22), "Good night"),
        (date!(2026 - 12 - 23), "Good morning"),
    ] {
        let event = format!(r#""kind":"message","role":"director","text":"{text}""#);
        let said = line("c-1", 1, &event);
        model.apply_run_event(&LogRef::Chat(day), Some(0), &said);
    }
    let chat = model.chat.as_ref().unwrap();
    let said: Vec<_> = chat.said().map(|said| said.text.as_str()).collect();
    assert_eq!(said, ["Good night", "Good morning"]);
}
