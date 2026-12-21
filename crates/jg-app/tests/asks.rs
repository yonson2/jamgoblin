//! `ProjectModel::open_asks`: the runs that wait on the director.

use std::path::Path;

use jg_app::models::project::ProjectModel;
use jg_protocol::jg_domain::common::{ProjectId, RelPath};
use jg_protocol::jg_domain::event::parse_line;

fn ask_waiting() -> ProjectModel {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/ask-waiting")
        .canonicalize()
        .unwrap();
    ProjectModel::from_snapshot(
        ProjectId::from_canonical_path(&root.to_string_lossy()),
        jg_store::load_project(&root).unwrap(),
    )
}

#[test]
fn the_fixture_has_one_open_ask() {
    let model = ask_waiting();
    let runs = model.open_asks();
    assert_eq!(runs.len(), 1);
    let ask = runs[0].summary.ask.as_ref().unwrap();
    assert_eq!(ask.summary, "Add a web build step to the CI workflow");
    assert_eq!(ask.paths, [RelPath::new(".github/workflows/ci.yml")]);
}

#[test]
fn a_live_answer_closes_the_ask() {
    let mut model = ask_waiting();
    let log = model.runs[0].summary.cursor.log.clone();
    let text = r#"{"v":0,"ts":"2026-12-16T12:05:00Z","run":"r-cod","seq":8,"kind":"ask_answered","ask":"a1","answer":"allow_once"}"#;
    let line = parse_line(&RelPath::new("log.jsonl"), 8, text).unwrap();
    model.apply_run_event(&log, Some(7), &line);
    assert_eq!(model.open_asks().len(), 0);
}
