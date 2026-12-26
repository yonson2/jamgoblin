//! The format of a game is fixed. `fixtures/_formats/<version>/` holds one small game of each
//! version for ever, and every field of the format is in it.
//!
//! When a test here fails after a change of a type: raise `SCHEMA_VERSION`, add a step to
//! `jg_domain::migrate`, and store the game of the new version. Never change a stored one.

use std::fs;
use std::path::{Path, PathBuf};

use jg_domain::SCHEMA_VERSION;
use jg_domain::asset::{Commercial, RightsRecord, Sidecar, StampedBy, write_rights, write_sidecar};
use jg_domain::card::{GameCard, write_card};
use jg_domain::common::{ContentHash, DecisionId, ItemRef, RelPath, TaskId};
use jg_domain::decision::{Decision, DecisionKind, DecisionOption, write_decision};
use jg_domain::event::{
    AskAnswer, AskKind, Event, EventLine, Outcome, Role, StateKind, write_line,
};
use jg_domain::note::{Note, Point};
use jg_domain::project::{Engine, ProjectConfig, Shape, Target, write_project_config};
use jg_domain::review::{Finding, Review, ReviewPoint, Verdict, Weight, write_review};
use jg_domain::task::{Department, Task, TaskStatus, write_task};
use jg_domain::version::{Version, VersionState, write_version};
use jg_store::{load_project, moved_files, write_file};
use time::Duration;
use time::macros::{date, datetime};

fn format(version: u32) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../fixtures/_formats/{version}"))
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy(&entry.path(), &to);
        } else {
            fs::copy(entry.path(), to).unwrap();
        }
    }
}

#[test]
fn a_game_of_each_version_opens_and_moves() {
    let now = load_project(&format(SCHEMA_VERSION)).unwrap();
    assert_eq!(now.checks, []);
    assert!(moved_files(&format(SCHEMA_VERSION)).unwrap().is_none());
    for version in 0..SCHEMA_VERSION {
        let game = tempfile::tempdir().unwrap();
        copy(&format(version), game.path());
        assert_eq!(load_project(game.path()).unwrap(), now, "{version}");
        for (path, text) in moved_files(game.path()).unwrap().unwrap() {
            write_file(game.path(), &path, &text).unwrap();
        }
        for path in FILES {
            let read = |root: &Path| fs::read_to_string(root.join(path)).unwrap();
            let stored = read(&format(SCHEMA_VERSION));
            assert_eq!(read(game.path()), stored, "{version}: {path}");
        }
        assert!(moved_files(game.path()).unwrap().is_none());
        assert_eq!(load_project(game.path()).unwrap(), now, "{version}");
    }
}

#[test]
fn a_game_with_a_broken_file_does_not_move() {
    let game = tempfile::tempdir().unwrap();
    copy(&format(0), game.path());
    fs::write(game.path().join(FILES[2]), "no header").unwrap();
    assert!(moved_files(game.path()).unwrap().is_none());
    let snapshot = load_project(game.path()).unwrap();
    assert_eq!(snapshot.checks.len(), 1, "{:?}", snapshot.checks);
}

const FILES: [&str; 8] = [
    "jamgoblin.toml",
    ".jamgoblin/game-card.toml",
    ".jamgoblin/tasks/0002-higher-jumps.md",
    ".jamgoblin/decisions/0001-how-high.md",
    ".jamgoblin/reviews/0002/01-second-opinion.md",
    ".jamgoblin/rights/833e817aac13997f234d1274c1d715cdd396f5a6ef21a0344aaf534ca14d6f21.toml",
    ".jamgoblin/versions/0001.toml",
    "art-src/moss.png.json",
];
const LOG: &str = ".jamgoblin/runs/2026-12-24T18-00-00Z-r-0123456789ab.jsonl";

/// Each value has every field, so a new field does not compile here until somebody thinks of the
/// format.
#[test]
fn this_version_writes_the_stored_files() {
    let written = [
        config(),
        card(),
        task(),
        decision(),
        review(),
        rights(),
        version(),
        sidecar(),
    ];
    let stored = |path: &str| fs::read_to_string(format(SCHEMA_VERSION).join(path)).unwrap();
    for (path, text) in FILES.into_iter().zip(written) {
        assert_eq!(text, stored(path), "{path}");
    }
    let lines = events().into_iter().zip(0..).map(|(event, n)| EventLine {
        v: SCHEMA_VERSION,
        ts: datetime!(2026-12-24 18:00 UTC) + Duration::seconds(n),
        run: "r-0123456789ab".parse().unwrap(),
        seq: u64::try_from(n).unwrap() + 1,
        event,
    });
    let log: String = lines.map(|line| write_line(&line) + "\n").collect();
    assert_eq!(log, stored(LOG));
}

fn config() -> String {
    write_project_config(&ProjectConfig {
        schema_version: SCHEMA_VERSION,
        engine: Engine::Bevy,
        engine_version: "0.20.1".into(),
        targets: vec![Target::Macos, Target::Web],
        shape: Shape::Wide,
        title: "Moss \"Tower\" Knight".into(),
        created: date!(2026 - 12 - 24),
    })
}

fn card() -> String {
    write_card(&GameCard {
        name: "Moss Knight".into(),
        you_are: "A knight made of moss".into(),
        you_do: "Jump from stone to stone".into(),
        you_win: "You reach the top of the tower".into(),
        it_feels: "Calm and green".into(),
        you_play_it: "On a computer, with the arrow keys".into(),
        colours: vec!["#1d1b4c".into(), "#ff8a5c".into()],
    })
}

fn task() -> String {
    write_task(&Task {
        id: TaskId(2),
        title: "Higher jumps".into(),
        status: TaskStatus::Active,
        department: Department::Code,
        milestone: "First playable".into(),
        depends_on: vec![ItemRef::Task(TaskId(1)), ItemRef::Decision(DecisionId(1))],
        thing: Some("Knight".into()),
        note: Some("n-0a1b2c3d4e5f".parse().unwrap()),
        created: date!(2026 - 12 - 24),
        updated: date!(2026 - 12 - 25),
        body: "## Goal\n\nThe knight reaches the next stone.\n".into(),
    })
}

fn decision() -> String {
    let option = |label: &str, description: &str, choice: &str| DecisionOption {
        label: label.into(),
        description: description.into(),
        choice: Some(choice.into()),
    };
    write_decision(&Decision {
        id: DecisionId(1),
        title: "How high does the knight jump?".into(),
        kind: DecisionKind::Taste,
        options: vec![
            option("High", "Two stones", "high"),
            option("Low", "One stone", "low"),
        ],
        recommendation: Some("High".into()),
        after: Some(TaskId(1)),
        decided_at: Some(datetime!(2026-12-24 18:30 UTC)),
        choice: Some("High".into()),
        body: "## Context\n\nThe stones are far apart.\n".into(),
    })
}

fn review() -> String {
    let finding = |weight, text: &str| Finding {
        weight,
        text: text.into(),
    };
    write_review(&Review {
        task: TaskId(2),
        point: ReviewPoint::Task,
        runtime: "claude-code".into(),
        model: "a-model".into(),
        verdict: Verdict::Findings,
        findings: vec![
            finding(Weight::Must, "The knight falls through the second stone"),
            finding(Weight::Could, "The jump has no sound"),
        ],
        body: "## Not checked\n\nThe end of the tower.\n".into(),
    })
}

fn rights() -> String {
    let picture = RelPath::new("art-src/moss.png");
    write_rights(&RightsRecord {
        path: picture.clone(),
        content_hash: hash(),
        sources: vec![picture],
        plan: "Hand made".into(),
        commercial: Commercial::Yes,
        evidence: "The director drew it".into(),
        terms_url: Some("https://example.com/terms".into()),
        stamped_by: StampedBy::Director,
        stamped_at: datetime!(2026-12-24 18:00 UTC),
    })
}

fn version() -> String {
    write_version(&Version {
        number: 1,
        name: "The tower".into(),
        what: Some("A tower of stones".into()),
        task: Some(TaskId(1)),
        run: Some("r-0123456789ab".parse().unwrap()),
        tree: "4b825dc642cb6eb9a060e54bf8d69288fbee4904".into(),
        before: Some(0),
        state: VersionState::Kept,
        made: datetime!(2026-12-24 18:10 UTC),
        decided: Some(datetime!(2026-12-24 18:20 UTC)),
    })
}

fn sidecar() -> String {
    write_sidecar(&Sidecar {
        provider: "hand".into(),
        model: "none".into(),
        prompt: "A knight made of moss".into(),
        cost: Some("0.053".parse().unwrap()),
        created: datetime!(2026-12-24 17:00 UTC),
        task: Some(TaskId(1)),
        sources: vec![RelPath::new("art-src/moss.png")],
        seed: Some("7".into()),
        url: Some("https://example.com/moss".into()),
        content_hash: Some(hash()),
    })
}

fn hash() -> ContentHash {
    let picture = format(SCHEMA_VERSION).join("art-src/moss.png");
    ContentHash::of(&fs::read(picture).unwrap())
}

/// `TextDelta` and `Unknown` are never written.
fn events() -> Vec<Event> {
    vec![
        Event::RunStarted {
            task: Some(TaskId(2)),
            role: Role::Worker,
            runtime: "claude-code".into(),
            runtime_version: "2".into(),
            model: "a-model".into(),
            effort: Some("high".into()),
            session: Some("s-1".into()),
            pack: Some("0.2.0".into()),
        },
        Event::Message {
            role: "director".into(),
            text: "Too low".into(),
            note: Some(Note {
                id: "n-0a1b2c3d4e5f".parse().unwrap(),
                point: Point {
                    thing: Some("Knight".into()),
                    x: 10,
                    y: 20,
                    size: (390, 844),
                    step: 90,
                    version: Some(1),
                },
            }),
        },
        Event::ToolCall {
            tool: "Bash".into(),
            summary: "cargo build".into(),
            call_id: "c1".into(),
            detail: Some("cd game\ncargo build".into()),
        },
        Event::ToolResult {
            call_id: "c1".into(),
            ok: true,
            summary: "Finished".into(),
            detail: Some("Compiling\nFinished".into()),
        },
        Event::Usage {
            input_tokens: 10,
            output_tokens: 2,
            cost: Some("0.01".parse().unwrap()),
            plan_window: Some("5h".into()),
        },
        Event::RateLimited {
            until: Some(datetime!(2026-12-24 19:00 UTC)),
            source: "5-hour limit".into(),
        },
        Event::Ask {
            ask: "a1".into(),
            ask_kind: AskKind::WriteAccess,
            summary: "Write there?".into(),
            paths: vec![RelPath::new(".github/ci.yml")],
        },
        Event::AskAnswered {
            ask: "a1".into(),
            answer: AskAnswer::AllowOnce,
        },
        Event::State {
            state: StateKind::Waiting,
            reason: Some("A question".into()),
            decision: Some(DecisionId(1)),
        },
        Event::RunEnded {
            outcome: Outcome::Done,
            reason: Some("It is done".into()),
        },
    ]
}
