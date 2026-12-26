//! A game with a card and a shelf with games, for the tests of the views.

use std::path::PathBuf;

use jg_app::models::chat::{ChatMessage, ChatModel};
use jg_app::models::project::ProjectModel;
use jg_app::models::shelf::ShelfModel;
use jg_protocol::Glance;
use jg_protocol::jg_domain::card::{GAME_CARD, GameCard};
use jg_protocol::jg_domain::common::{Entry, RelPath};
use jg_protocol::jg_domain::decision::{Decision, DecisionId, DecisionKind, DecisionOption};
use jg_protocol::jg_domain::event::{Event, EventLine, Role};
use jg_protocol::jg_domain::review::{Finding, Review, ReviewPoint, Verdict, Weight};
use jg_protocol::jg_domain::snapshot::{LogCursor, LogRef, RunState};
use jg_protocol::jg_domain::task::{Department, TaskId};
use jg_protocol::jg_domain::version::{Version, VersionState, version_path};

pub const IDEA: &str =
    "A tiny rocket brings the mail to small planets. Slow and cosy. I want to play it on my phone.";

pub fn with_card(mut project: ProjectModel) -> ProjectModel {
    let card = GameCard {
        name: "Comet Post".to_owned(),
        you_are: "A tiny rocket with a mailbag".to_owned(),
        you_do: "Fly in slow curves and drop parcels on small planets".to_owned(),
        you_win: "All parcels are home before the fuel is empty".to_owned(),
        it_feels: "Slow, warm and a bit funny".to_owned(),
        you_play_it: "Upright, with one finger".to_owned(),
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
            at: time::macros::datetime!(2026-12-24 12:00 UTC),
            note: None,
        })
        .collect();
    project.chat = Some(chat);
    project
}

/// Name, task, the version before, and state.
type Row = (&'static str, Option<u32>, Option<u32>, VersionState);

/// Six versions of `studio-busy`: the director kept the third one, left the fourth one, and did not
/// see the last ones. The numbers count from 1.
pub fn with_versions(mut project: ProjectModel) -> ProjectModel {
    use VersionState::{Kept, Left, New};
    let all = [
        ("First version", None, None, Kept),
        ("Core movement", Some(6), Some(1), Kept),
        ("Code: red cape", Some(4), Some(2), Kept),
        ("Night fog", Some(2), Some(3), Left),
        ("Code: longer glide", Some(4), Some(3), New),
        ("Audio: night music", Some(3), Some(5), New),
    ];
    let version = |(number, (name, task, before, state)): (u32, Row)| Version {
        number,
        name: name.to_owned(),
        what: task.map(|_| "The knight now glides from the first stone to the gate.".to_owned()),
        task: task.map(TaskId),
        run: task.map(|task| format!("r-{task}").parse().unwrap()),
        tree: number.to_string(),
        before,
        state,
        made: time::macros::datetime!(2026-12-24 11:00 UTC),
        decided: (state != New && number > 2)
            .then_some(time::macros::datetime!(2026-12-24 11:30 UTC)),
    };
    let versions = (1..).zip(all).map(version);
    let find = |weight, text: &str| Finding {
        weight,
        text: text.to_owned(),
    };
    let review = |task: u32, verdict, findings| Entry {
        path: RelPath::new(format!(".jamgoblin/reviews/{task:04}/01-second-opinion.md")),
        parsed: Ok(Review {
            task: TaskId(task),
            point: ReviewPoint::Task,
            reviewer_role: "second-opinion".to_owned(),
            runtime: "claude-code".to_owned(),
            model: "m".to_owned(),
            verdict,
            findings,
            body: String::new(),
        }),
    };
    let glide = vec![
        find(Weight::Must, "He glides through the floor."),
        find(Weight::Must, "He never lands."),
        find(Weight::Could, "The cape has no sound."),
    ];
    project.snapshot.reviews = vec![
        review(3, Verdict::Pass, Vec::new()),
        review(4, Verdict::Findings, glide),
    ];
    project.snapshot.versions = versions
        .map(|version| Entry {
            path: version_path(version.number),
            parsed: Ok(version),
        })
        .collect();
    project
}

/// Pec asks about a detail, and each answer is a way that the game can play.
pub fn with_ways(mut project: ProjectModel) -> ProjectModel {
    let way = |label: &str, description: &str, choice: &str| DecisionOption {
        label: label.to_owned(),
        description: description.to_owned(),
        choice: Some(choice.to_owned()),
    };
    let question = Decision {
        id: DecisionId(90),
        title: "How long does the cape stay open?".to_owned(),
        kind: DecisionKind::Taste,
        options: vec![
            way("Short", "He falls fast. Jumps are hard.", "short"),
            way("Long", "He floats over two stones.", "long"),
            way("While you hold", "It closes when you let go.", "hold"),
        ],
        recommendation: Some("Long".to_owned()),
        after: None,
        decided_at: None,
        choice: None,
        body: "## Context\n\nThe jump over the gate needs one answer.".to_owned(),
    };
    project.snapshot.decisions = vec![Entry {
        path: RelPath::new(".jamgoblin/decisions/0090-cape.md"),
        parsed: Ok(question),
    }];
    project
}

/// A second goblin looks at the work of the code goblin.
pub fn with_review(mut project: ProjectModel) -> ProjectModel {
    let works = project.run(&"r-cod".parse().unwrap()).unwrap();
    let mut review = works.clone();
    review.summary.run = "r-rev".parse().unwrap();
    review.summary.cursor.log = LogRef::Run(review.summary.run.clone());
    review.summary.role = Role::Reviewer;
    review.summary.department = Department::Qa;
    review.summary.started += time::Duration::minutes(9);
    let log = review.summary.cursor.log.clone();
    project.runs.push(review);
    project.open_job(Some(log));
    project
}

/// The goblins at work stop with this state and reason.
pub fn with_runs(mut project: ProjectModel, state: RunState, reason: &str) -> ProjectModel {
    for run in &mut project.runs {
        if run.summary.state == RunState::Working {
            run.summary.state = state;
            run.summary.reason = Some(reason.to_owned());
        }
    }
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

/// The code goblin at work: it says things, runs commands, and one of them breaks.
pub fn with_work(mut project: ProjectModel) -> ProjectModel {
    let call = |id: &str, tool: &str, summary: &str, detail: Option<&str>| Event::ToolCall {
        tool: tool.to_owned(),
        summary: summary.to_owned(),
        call_id: id.to_owned(),
        detail: detail.map(str::to_owned),
    };
    let result = |id: &str, ok: bool, summary: &str| Event::ToolResult {
        call_id: id.to_owned(),
        ok,
        summary: summary.to_owned(),
        detail: None,
    };
    let said = |text: &str| Event::Message {
        role: "agent".to_owned(),
        text: text.to_owned(),
        note: None,
    };
    let events = [
        said("I read the movement first. Then I make the glide, and I play it with a **replay**."),
        call("c1", "Read", "game/src/play.rs", None),
        result("c1", true, "214 lines"),
        call(
            "c2",
            "Bash",
            "Test the glide",
            Some("cargo test --features dev_tools glide -- --nocapture"),
        ),
        result(
            "c2",
            false,
            "test glide_is_slow ... FAILED\n\nassertion failed: fall < 2.0\n  left: 4.8\n right: 2.0",
        ),
        said(
            "The knight falls too fast. The glide adds to the gravity, but it must replace it:\n\n\
             - `fall_speed` has a limit while you hold jump\n- the limit ends when he lands",
        ),
        call(
            "c3",
            "Edit",
            "game/src/play.rs",
            Some("- gravity + glide\n+ glide"),
        ),
        result("c3", true, ""),
        call("c4", "checkpoint", "The glide holds the knight", None),
        result("c4", true, "Saved."),
        call("c5", "Bash", "Play the replay of the first level", None),
    ];
    let run = project.run(&"r-cod".parse().unwrap()).unwrap();
    let log = run.summary.cursor.log.clone();
    project.open_job(Some(log));
    let open = project.open_log.as_mut().unwrap();
    let ts = time::macros::datetime!(2026-12-16 10:02 UTC);
    let lines = (1..).zip(events).map(|(seq, event)| EventLine {
        v: 0,
        ts: ts + time::Duration::seconds(20) * i32::try_from(seq).unwrap(),
        run: "r-cod".parse().unwrap(),
        seq,
        event,
    });
    open.set_lines(lines.collect());
    project
}
