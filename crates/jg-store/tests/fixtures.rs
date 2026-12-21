use std::fs;
use std::path::{Path, PathBuf};

use jg_domain::asset::export_blockers;
use jg_domain::common::{RelPath, parse_date};
use jg_domain::event::{Event, EventLine};
use jg_domain::snapshot::{LogRef, RunState, replay_start};
use jg_domain::task::Department;
use jg_store::{StoreError, append, load_project, read_chunk, read_lines};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn fixture(name: &str) -> PathBuf {
    fixtures().join(name)
}

#[test]
fn each_fixture_matches_its_expect_file() {
    let mut count = 0;
    for entry in fs::read_dir(fixtures()).unwrap() {
        let root = entry.unwrap().path();
        if root.file_name().unwrap() == "_bin" {
            continue;
        }
        let name = root.file_name().unwrap().to_string_lossy().into_owned();
        let expect: toml::Table = fs::read_to_string(root.join("expect.toml"))
            .unwrap_or_else(|_| panic!("{name} has no expect.toml"))
            .parse()
            .unwrap();
        let snapshot = load_project(&root).unwrap();

        let checks = expect
            .get("check")
            .and_then(|c| c.as_array())
            .cloned()
            .unwrap_or_default();
        assert_eq!(
            snapshot.checks.len(),
            checks.len(),
            "{name}: {:#?}",
            snapshot.checks
        );
        for (got, want) in snapshot.checks.iter().zip(&checks) {
            assert_eq!(got.file.as_str(), want["file"].as_str().unwrap(), "{name}");
            let line = want.get("line").and_then(toml::Value::as_integer);
            assert_eq!(got.line.map(i64::from), line, "{name}: {got}");
            let contains = want["contains"].as_str().unwrap();
            assert!(
                got.problem.contains(contains),
                "{name}: \"{}\" has no \"{contains}\"",
                got.problem
            );
        }

        let blockers: Vec<&str> = export_blockers(&snapshot.assets)
            .iter()
            .map(|a| a.media.as_str())
            .collect();
        let want: Vec<&str> = expect["export_blockers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(blockers, want, "{name}");
        count += 1;
    }
    assert_eq!(count, 9);
}

#[test]
fn export_blockers_have_reasons() {
    use jg_domain::asset::{Badge, BlockerReason};
    let snapshot = load_project(&fixture("export-blocked")).unwrap();
    let reason = |media: &str| {
        let asset = snapshot
            .assets
            .iter()
            .find(|a| a.media.as_str() == media)
            .unwrap();
        (asset.badge, asset.reason.clone())
    };
    assert_eq!(reason("game/sprites/hero.png"), (Badge::Sellable, None));
    assert_eq!(
        reason("game/audio/theme.wav"),
        (Badge::Placeholder, Some(BlockerReason::NotCommercial))
    );
    assert_eq!(
        reason("game/sprites/boss.png"),
        (Badge::Unknown, Some(BlockerReason::RightsUnknown))
    );
    assert_eq!(
        reason("game/audio/jump.wav"),
        (Badge::Unknown, Some(BlockerReason::StaleRecord))
    );
    let hero = snapshot
        .assets
        .iter()
        .find(|a| a.media.as_str() == "art-src/hero.png")
        .unwrap();
    assert!(hero.sidecar.as_ref().unwrap().ok().is_some());
    assert!(hero.rights.as_ref().unwrap().ok().is_some());
}

#[test]
fn read_chunk_refuses_paths_outside_the_root() {
    let root = fixture("export-blocked");
    for path in [
        "../new-project/jamgoblin.toml",
        "/etc/hosts",
        "./jamgoblin.toml",
    ] {
        assert!(
            matches!(
                read_chunk(&root, &RelPath::new(path), 0, 10),
                Err(StoreError::OutsideRoot)
            ),
            "{path}"
        );
    }
    assert!(matches!(
        read_chunk(&root, &RelPath::new("game/missing.png"), 0, 10),
        Err(StoreError::NotFound)
    ));
}

#[test]
fn read_chunk_reads_a_range() {
    let root = fixture("export-blocked");
    let bytes = read_chunk(&root, &RelPath::new("game/sprites/hero.png"), 1, 3).unwrap();
    assert_eq!(bytes, b"PNG");
}

#[test]
fn a_folder_without_config_is_not_a_project() {
    let dir = tempfile::tempdir().unwrap();
    assert!(matches!(
        load_project(dir.path()),
        Err(StoreError::NotAProject)
    ));
}

#[test]
fn build_output_is_not_an_asset() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    fs::copy(
        fixture("new-project").join("jamgoblin.toml"),
        root.join("jamgoblin.toml"),
    )
    .unwrap();
    for path in [
        "game/assets/hero.png",
        "game/target/debug/hero.png",
        "game/mobile/android/app/build/hero.png",
    ] {
        fs::create_dir_all(root.join(path).parent().unwrap()).unwrap();
        fs::write(root.join(path), b"png").unwrap();
    }
    let assets: Vec<_> = load_project(root)
        .unwrap()
        .assets
        .into_iter()
        .map(|asset| asset.media)
        .collect();
    assert_eq!(assets, [RelPath::new("game/assets/hero.png")]);
}

#[test]
fn a_newer_schema_does_not_open() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("jamgoblin.toml"), "schema_version = 3\n").unwrap();
    assert!(matches!(
        load_project(dir.path()),
        Err(StoreError::NewerSchema { needed: 3 })
    ));
}

#[test]
fn replay_start_has_no_runs_and_chat_at_zero() {
    let snapshot = load_project(&fixture("studio-busy")).unwrap();
    assert_ne!(snapshot.runs.len(), 0);
    assert!(snapshot.chat.iter().all(|cursor| cursor.lines > 0));
    let start = replay_start(&snapshot);
    assert_eq!(start.runs.len(), 0);
    assert_ne!(start.chat.len(), 0);
    assert!(start.chat.iter().all(|cursor| cursor.lines == 0));
}

#[test]
fn a_paused_run_keeps_its_open_ask() {
    let snapshot = load_project(&fixture("ask-waiting")).unwrap();
    let run = &snapshot.runs[0];
    assert_eq!(run.state, RunState::Paused);
    let ask = run.ask.as_ref().unwrap();
    assert_eq!(ask.ask, "a1");
    assert_eq!(ask.paths, [RelPath::new(".github/workflows/ci.yml")]);
}

#[test]
fn run_summaries_use_the_task_department() {
    let snapshot = load_project(&fixture("studio-busy")).unwrap();
    let run = |id: &str| snapshot.runs.iter().find(|r| r.run.as_str() == id).unwrap();
    assert_eq!(run("r-art").department, Department::Art);
    assert_eq!(run("r-aud").department, Department::Audio);
    assert_eq!(run("r-cod").department, Department::Code);
    assert_eq!(run("r-qa").department, Department::Qa);
    assert_eq!(run("r-art").state, RunState::Working);
    let chat_runs: Vec<_> = snapshot
        .runs
        .iter()
        .filter(|r| matches!(r.cursor.log, LogRef::Chat(_)))
        .collect();
    assert_eq!(chat_runs.len(), 3);
    assert!(
        chat_runs
            .iter()
            .all(|r| r.department == Department::Producer && r.state == RunState::Done)
    );
}

#[test]
fn run_summaries_read_final_states() {
    let limited = load_project(&fixture("rate-limited")).unwrap();
    for run in &limited.runs {
        assert_eq!(run.state, RunState::Paused);
        assert_eq!(run.until.unwrap().hour(), 14);
    }
    let waiting = load_project(&fixture("decision-waiting")).unwrap();
    let mover = waiting
        .runs
        .iter()
        .find(|r| r.run.as_str() == "r-move")
        .unwrap();
    assert_eq!(mover.state, RunState::Done);
    assert_eq!(mover.cost.as_ref().unwrap().as_str(), "0.41");
    assert!(mover.ended.is_some());
}

#[test]
fn append_skips_live_only_events_and_read_lines_pages() {
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("log.jsonl");
    let source =
        fs::read_to_string(fixture("studio-busy").join(".jamgoblin/chat/2026-12-16.jsonl"))
            .unwrap();
    let lines: Vec<EventLine> = read_lines(
        &fixture("studio-busy").join(".jamgoblin/chat/2026-12-16.jsonl"),
        0,
        100,
    )
    .unwrap();
    assert_eq!(lines.len(), source.lines().count());
    for line in &lines {
        append(&log, line).unwrap();
    }
    let mut delta = lines[0].clone();
    delta.event = Event::TextDelta { text: "Hel".into() };
    append(&log, &delta).unwrap();
    assert_eq!(fs::read_to_string(&log).unwrap(), source);
    let page = read_lines(&log, 2, 3).unwrap();
    assert_eq!(page, lines[2..5]);
    assert!(parse_date("2026-12-16").is_some());
}
