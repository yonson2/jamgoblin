use std::fs;
use std::path::Path;

use jg_domain::common::RelPath;
use jg_domain::event::{Event, is_live_only, parse_line, split_message, write_line};

fn path() -> RelPath {
    RelPath::new(".jamgoblin/runs/2026-12-16T10-42-07Z-r-art.jsonl")
}

const HEAD: &str = r#"{"v":0,"ts":"2026-12-16T10:42:07Z","run":"r-art","seq":3,"kind":"#;

const KINDS: &[&str] = &[
    r#""run_started","task":"0005","role":"worker","runtime":"claude-code","runtime_version":"2.1.0","model":"claude-sonnet-5-5","effort":"high"}"#,
    r#""text_delta","text":"Hel"}"#,
    r#""message","role":"agent","text":"Hello"}"#,
    r#""tool_call","tool":"Write","summary":"game/player.gd","call_id":"c1"}"#,
    r#""tool_result","call_id":"c1","ok":true,"summary":"Wrote 84 lines"}"#,
    r#""usage","input_tokens":48210,"output_tokens":6120,"cost":"0.41","plan_window":"5h"}"#,
    r#""state","state":"waiting","reason":"needs a choice","decision":"0003"}"#,
    r#""rate_limited","until":"2026-12-16T14:00:00Z","source":"Claude subscription"}"#,
    r#""run_ended","outcome":"done","reason":"finished"}"#,
    r#""unknown","raw":"vendor output"}"#,
];

#[test]
fn each_kind_parses_and_writes_back() {
    for kind in KINDS {
        let text = format!("{HEAD}{kind}");
        let line = parse_line(&path(), 1, &text).unwrap_or_else(|e| panic!("{text}: {e}"));
        assert!(!matches!(line.event, Event::Unknown { .. }) || kind.starts_with(r#""unknown""#));
        assert_eq!(write_line(&line), text);
    }
}

#[test]
fn newer_version_is_unknown() {
    let text = r#"{"v":1,"ts":"2026-12-16T10:42:07Z","run":"r-art","seq":3,"kind":"message","role":"agent","text":"Hi"}"#;
    let line = parse_line(&path(), 1, text).unwrap();
    assert_eq!(
        line.event,
        Event::Unknown {
            raw: text.to_owned()
        }
    );
}

#[test]
fn unknown_kind_is_unknown() {
    let text = format!("{HEAD}\"thinking\",\"text\":\"hm\"}}");
    let line = parse_line(&path(), 1, &text).unwrap();
    assert_eq!(line.event, Event::Unknown { raw: text });
}

#[test]
fn invalid_json_names_the_line() {
    let error = parse_line(&path(), 7, "{not json").unwrap_err();
    assert_eq!(error.line, Some(7));
    assert_eq!(error.file, path());
}

#[test]
fn missing_seq_is_an_error() {
    let text = r#"{"v":0,"ts":"2026-12-16T10:42:07Z","run":"r-art","kind":"message","role":"agent","text":"Hi"}"#;
    let error = parse_line(&path(), 2, text).unwrap_err();
    assert_eq!(error.line, Some(2));
    assert!(error.problem.contains("seq"), "{}", error.problem);
}

#[test]
fn bad_fields_are_errors() {
    for text in [
        r#"{"v":0,"ts":"yesterday","run":"r-art","seq":1,"kind":"message","role":"agent","text":"Hi"}"#,
        r#"{"v":0,"ts":"2026-12-16T10:42:07Z","run":"r art","seq":1,"kind":"message","role":"agent","text":"Hi"}"#,
        r#"{"v":0,"ts":"2026-12-16T10:42:07Z","run":"r-art","seq":1,"kind":"state","state":"asleep"}"#,
        r#"{"v":"zero","ts":"2026-12-16T10:42:07Z","run":"r-art","seq":1,"kind":"message"}"#,
    ] {
        assert!(parse_line(&path(), 1, text).is_err(), "{text}");
    }
}

#[test]
fn text_delta_is_live_only() {
    assert!(is_live_only(&Event::TextDelta { text: "Hel".into() }));
    assert!(!is_live_only(&Event::Message {
        role: "agent".into(),
        text: "Hello".into()
    }));
}

#[test]
fn split_message_joins_back() {
    let text = "Soft clay — it matches the studio.";
    for size in [0, 1, 3, 100] {
        let pieces = split_message(text, size);
        assert_eq!(pieces.concat(), text);
        assert!(
            pieces
                .iter()
                .all(|piece| piece.chars().count() <= size.max(1))
        );
    }
    assert_eq!(split_message("", 4), Vec::<String>::new());
}

#[test]
fn every_fixture_log_line_round_trips() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut checked = 0;
    for fixture in fs::read_dir(root).unwrap() {
        for folder in ["runs", "chat"] {
            let Ok(logs) = fs::read_dir(
                fixture
                    .as_ref()
                    .unwrap()
                    .path()
                    .join(".jamgoblin")
                    .join(folder),
            ) else {
                continue;
            };
            for log in logs {
                let text = fs::read_to_string(log.unwrap().path()).unwrap();
                for (text, n) in text.lines().zip(1..) {
                    let line = parse_line(&path(), n, text).unwrap();
                    assert!(!matches!(line.event, Event::Unknown { .. }), "{text}");
                    assert_eq!(write_line(&line), text);
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 50, "only {checked} lines were checked");
}
