//! Parse then write gives the same bytes, for every valid file in `fixtures/`.

use std::fs;
use std::path::{Path, PathBuf};

use jg_domain::asset::{parse_rights, parse_sidecar, write_rights, write_sidecar};
use jg_domain::card::{GAME_CARD, parse_card, write_card};
use jg_domain::common::RelPath;
use jg_domain::decision::{parse_decision, write_decision};
use jg_domain::frontmatter::{join, set_field, split};
use jg_domain::project::{parse_project_config, write_project_config};
use jg_domain::review::{parse_review, write_review};
use jg_domain::task::{parse_task, write_task};
use jg_domain::version::{parse_version, write_version};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

fn files(dir: &Path, root: &Path, out: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files(&path, root, out);
        } else {
            out.push(
                path.strip_prefix(root)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/"),
            );
        }
    }
}

/// The files that a fixture's `expect.toml` names as broken.
fn broken(fixture: &Path) -> Vec<String> {
    let Ok(text) = fs::read_to_string(fixture.join("expect.toml")) else {
        return Vec::new();
    };
    let expect: toml::Table = text.parse().unwrap();
    expect
        .get("check")
        .and_then(|checks| checks.as_array())
        .map_or_default(|checks| {
            checks
                .iter()
                .map(|check| check["file"].as_str().unwrap().to_owned())
                .collect()
        })
}

fn round_trip(rel: &str, text: &str) -> Option<String> {
    let path = RelPath::new(rel);
    let ok =
        |r: Result<String, _>| Some(r.unwrap_or_else(|e| panic!("{rel} does not parse: {e:?}")));
    if rel == "jamgoblin.toml" {
        ok(parse_project_config(&path, text).map(|c| write_project_config(&c)))
    } else if rel.starts_with(".jamgoblin/tasks/") {
        ok(parse_task(&path, text).map(|t| write_task(&t)))
    } else if rel == GAME_CARD {
        ok(parse_card(&path, text).map(|c| write_card(&c)))
    } else if rel.starts_with(".jamgoblin/versions/") {
        ok(parse_version(&path, text).map(|v| write_version(&v)))
    } else if rel.starts_with(".jamgoblin/decisions/") {
        ok(parse_decision(&path, text).map(|d| write_decision(&d)))
    } else if rel.starts_with(".jamgoblin/reviews/") {
        ok(parse_review(&path, text).map(|r| write_review(&r)))
    } else if rel.starts_with(".jamgoblin/rights/") {
        ok(parse_rights(&path, text).map(|r| write_rights(&r)))
    } else if Path::new(rel).extension().is_some_and(|ext| ext == "json")
        && (rel.starts_with("art-src/") || rel.starts_with("audio-src/"))
    {
        ok(parse_sidecar(&path, text).map(|s| write_sidecar(&s)))
    } else {
        None
    }
}

#[test]
fn every_fixture_file_round_trips() {
    let mut checked = 0;
    for entry in fs::read_dir(fixtures()).unwrap() {
        let fixture = entry.unwrap().path();
        if fixture.file_name().unwrap() == "_bin" {
            continue;
        }
        let broken = broken(&fixture);
        let mut all = Vec::new();
        files(&fixture, &fixture, &mut all);
        for rel in all.iter().filter(|rel| !broken.contains(rel)) {
            let text = fs::read_to_string(fixture.join(rel)).unwrap_or_default();
            if let Some(written) = round_trip(rel, &text) {
                assert_eq!(written, text, "{} / {rel}", fixture.display());
                checked += 1;
            }
        }
    }
    assert!(checked > 40, "only {checked} files were checked");
}

#[test]
fn set_field_changes_only_that_line() {
    let text =
        fs::read_to_string(fixtures().join("studio-busy/.jamgoblin/tasks/0002-knight-sprite.md"))
            .unwrap();
    let (header, body) = split(&text).unwrap();
    let changed = join(&set_field(header, "status", "done").unwrap(), body);
    let before: Vec<&str> = text.lines().collect();
    let after: Vec<&str> = changed.lines().collect();
    assert_eq!(before.len(), after.len());
    let diff: Vec<_> = before.iter().zip(&after).filter(|(a, b)| a != b).collect();
    assert_eq!(diff, [(&"status = \"active\"", &"status = \"done\"")]);
}

#[test]
fn set_field_adds_a_missing_field() {
    let header = "id = \"0001\"\n";
    assert_eq!(
        set_field(header, "status", "open").unwrap(),
        "id = \"0001\"\nstatus = \"open\"\n"
    );
}
