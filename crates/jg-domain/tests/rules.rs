//! Rules across files, derived state, validation and the small shared types.

use std::collections::BTreeMap;

use jg_domain::check::CheckFailure;
use jg_domain::common::{
    ContentHash, Cost, DecisionId, Entry, ItemRef, ProjectData, ProjectId, RelPath, RunId, TaskId,
    is_media,
};
use jg_domain::decision::{DecisionOption, DecisionStatus, parse_decision, write_decision};
use jg_domain::frontmatter::{FrontmatterError, split};
use jg_domain::project::{needed_schema, parse_project_config};
use jg_domain::rules::check;
use jg_domain::task::{Column, board_column, parse_task};

fn task(id: &str, status: &str, depends: &str) -> String {
    format!(
        "+++\nid = \"{id}\"\ntitle = \"T\"\nstatus = \"{status}\"\ndepartment = \"code\"\nmilestone = \"M\"\n\
         {depends}created = 2026-12-16\nupdated = 2026-12-16\n+++\n"
    )
}

fn decision(id: &str, extra: &str) -> String {
    format!(
        "+++\nid = \"{id}\"\ntitle = \"D\"\nkind = \"scope\"\n{extra}\n[[options]]\nlabel = \"A\"\ndescription = \"a\"\n+++\n"
    )
}

const CONFIG: &str = "schema_version = 0\nprocess_pack_version = \"0.1.0\"\nengine = \"bevy\"\n\
    engine_version = \"0.20.1\"\ntitle = \"T\"\ncreated = 2026-12-16\n";

fn data(tasks: &[String], decisions: &[String]) -> ProjectData {
    let entries = |texts: &[String], dir: &str| -> Vec<_> {
        texts
            .iter()
            .enumerate()
            .map(|(n, text)| {
                (
                    RelPath::new(format!(".jamgoblin/{dir}/{n}.md")),
                    text.clone(),
                )
            })
            .collect()
    };
    let config_path = RelPath::new("jamgoblin.toml");
    ProjectData {
        config: Entry {
            parsed: parse_project_config(&config_path, CONFIG),
            path: config_path,
        },
        tasks: entries(tasks, "tasks")
            .into_iter()
            .map(|(path, text)| Entry {
                parsed: parse_task(&path, &text),
                path,
            })
            .collect(),
        decisions: entries(decisions, "decisions")
            .into_iter()
            .map(|(path, text)| Entry {
                parsed: parse_decision(&path, &text),
                path,
            })
            .collect(),
        reviews: Vec::new(),
        sidecars: Vec::new(),
        rights: Vec::new(),
        files: BTreeMap::new(),
    }
}

fn problems(data: &ProjectData) -> Vec<String> {
    check(data)
        .into_iter()
        .map(|failure| failure.to_string())
        .collect()
}

#[test]
fn board_columns_follow_dependencies() {
    let project = data(
        &[
            task("0001", "done", ""),
            task("0002", "open", "depends_on = [\"task:0001\"]\n"),
            task("0003", "open", "depends_on = [\"decision:0001\"]\n"),
            task("0004", "active", ""),
            task("0005", "open", "depends_on = [\"decision:0002\"]\n"),
        ],
        &[
            decision("0001", ""),
            decision(
                "0002",
                "decided_at = 2026-12-16T10:00:00Z\nchoice = \"A\"\n",
            ),
        ],
    );
    let columns: Vec<Column> = project
        .tasks
        .iter()
        .map(|entry| board_column(entry.ok().unwrap(), &project.tasks, &project.decisions))
        .collect();
    assert_eq!(
        columns,
        [
            Column::Done,
            Column::Ready,
            Column::Blocked,
            Column::Active,
            Column::Ready
        ]
    );
    assert!(problems(&project).is_empty(), "{:?}", problems(&project));
}

#[test]
fn rules_find_duplicates_missing_items_and_early_starts() {
    let project = data(
        &[
            task("0001", "open", ""),
            task("0001", "open", ""),
            task(
                "0002",
                "active",
                "depends_on = [\"decision:0001\", \"decision:0009\"]\n",
            ),
        ],
        &[decision("0001", ""), decision("0001", "")],
    );
    let found = problems(&project);
    assert_eq!(found.len(), 4, "{found:#?}");
    assert!(found.iter().any(|p| p.contains("task number 0001")));
    assert!(found.iter().any(|p| p.contains("decision number 0001")));
    assert!(
        found
            .iter()
            .any(|p| p.contains("decision:0009, which does not exist"))
    );
    assert!(
        found
            .iter()
            .any(|p| p.contains("is active, but decision:0001 is not finished"))
    );
}

#[test]
fn rules_find_orphan_rights_records() {
    use jg_domain::asset::parse_rights;
    let mut project = data(&[], &[]);
    let path = RelPath::new(".jamgoblin/rights/abc.toml");
    let text = "path = \"game/gone.png\"\ncontent_hash = \"abc\"\nplan = \"p\"\ncommercial = \"yes\"\n\
                evidence = \"e\"\nstamped_by = \"director\"\nstamped_at = 2026-12-16T10:00:00Z\n";
    project.rights.push(Entry {
        parsed: parse_rights(&path, text),
        path,
    });
    assert_eq!(
        problems(&project),
        [".jamgoblin/rights/abc.toml: is the rights record of game/gone.png, which does not exist"]
    );
}

#[test]
fn decisions_are_validated() {
    let path = RelPath::new("d.md");
    let parse = |extra: &str| parse_decision(&path, &decision("0003", extra));
    assert_eq!(parse("").unwrap().status(), DecisionStatus::Waiting);
    let decided = parse("decided_at = 2026-12-16T10:00:00Z\nchoice = \"A\"\n").unwrap();
    assert_eq!(decided.status(), DecisionStatus::Decided);
    for (extra, field) in [
        ("choice = \"A\"\n", "choice"),
        (
            "decided_at = 2026-12-16T10:00:00Z\nchoice = \"B\"\n",
            "choice",
        ),
        ("recommendation = \"B\"\n", "recommendation"),
        ("decided_at = 2026-12-16\nchoice = \"A\"\n", "decided_at"),
    ] {
        let error = parse(extra).unwrap_err();
        assert!(error.problem.starts_with(field), "{extra}: {error}");
    }
}

#[test]
fn the_director_can_try_every_way_or_none() {
    let path = RelPath::new("d.md");
    let decision = decision("0003", "after = \"0001\"\n");
    let mut decision = parse_decision(&path, &decision).unwrap();
    assert!(!decision.is_tried());
    decision.options.push(DecisionOption {
        label: "B".to_owned(),
        ..decision.options[0].clone()
    });
    let mut with_ways = |ways: [Option<&str>; 2]| {
        for (option, way) in decision.options.iter_mut().zip(ways) {
            option.choice = way.map(str::to_owned);
        }
        parse_decision(&path, &write_decision(&decision))
    };
    let long = "x".repeat(41);
    for bad in ["jump", "", "Jump", "a b", long.as_str()] {
        assert!(with_ways([Some("jump"), Some(bad)]).is_err(), "{bad}");
    }
    assert!(with_ways([Some("jump"), None]).is_err());
    let decision = with_ways([Some("jump"), Some("hit-it")]).unwrap();
    assert!(decision.is_tried());
    assert_eq!(decision.options[1].choice.as_deref(), Some("hit-it"));

    let with = |status: &str| {
        let project = data(&[task("0001", status, "")], &[]);
        decision.is_asked(&project.tasks)
    };
    assert!(with("done"));
    assert!(!with("active"), "the ways are not in the game yet");
    assert!(
        decision.is_asked(&[]),
        "a task that is gone holds nothing up"
    );
}

#[test]
fn bad_headers_name_the_problem() {
    let path = RelPath::new("t.md");
    assert_eq!(split("no header").unwrap_err(), FrontmatterError::NoStart);
    assert_eq!(split("+++\nid = 1\n").unwrap_err(), FrontmatterError::NoEnd);
    let error = parse_task(&path, "+++\nid = \"5\"\n+++\n").unwrap_err();
    assert_eq!(error.line, Some(2));
    assert!(error.problem.contains("4 digits"), "{}", error.problem);
    let error = parse_task(
        &path,
        &task("0001", "open", "").replace("created = 2026-12-16", "created = 2026-12-16T10:00:00Z"),
    )
    .unwrap_err();
    assert!(error.problem.starts_with("created"), "{error}");
    let error = parse_task(&path, "+++\nid = \"0001\"\n").unwrap_err();
    assert_eq!(error.line, Some(1));
}

#[test]
fn project_config_versions() {
    let path = RelPath::new("jamgoblin.toml");
    assert_eq!(needed_schema(CONFIG), None);
    assert_eq!(needed_schema("schema_version = 2\n"), Some(2));
    let error = parse_project_config(&path, "schema_version = 2\n").unwrap_err();
    assert!(error.problem.contains("schema version 2"), "{error}");
    let error = parse_project_config(&path, &CONFIG.replace("2026-12-16", "2026-12-16T10:00:00Z"))
        .unwrap_err();
    assert!(error.problem.starts_with("created"), "{error}");
    let error = parse_project_config(&path, &CONFIG.replace("bevy", "godot")).unwrap_err();
    assert!(error.problem.contains("made for Godot"), "{error}");
}

#[test]
fn small_types_parse_and_print() {
    assert_eq!("0005".parse::<TaskId>().unwrap().to_string(), "0005");
    assert_eq!("12345".parse::<DecisionId>().unwrap().to_string(), "12345");
    assert!("5".parse::<TaskId>().is_err());
    assert!("99999999999".parse::<TaskId>().is_err());
    assert_eq!(
        "task:0005".parse::<ItemRef>().unwrap(),
        ItemRef::Task(TaskId(5))
    );
    assert!("story:0005".parse::<ItemRef>().is_err());
    assert_eq!("r-art".parse::<RunId>().unwrap().as_str(), "r-art");
    assert!("".parse::<RunId>().is_err());
    assert!("r_art".parse::<RunId>().is_err());

    let cost = |text: &str| text.parse::<Cost>().unwrap();
    assert_eq!(cost("0.41").add(&cost("0.12")).as_str(), "0.53");
    assert_eq!(cost("0.5").add(&cost("1.5")).to_string(), "2");
    assert_eq!(cost("3").add(&cost("0.000000001")).as_str(), "3.000000001");
    for bad in ["", ".5", "1.", "1.2.3", "-1", "0.0000000001", "abc"] {
        assert!(bad.parse::<Cost>().is_err(), "{bad}");
    }

    let hash = ContentHash::of(b"");
    assert_eq!(
        hash.as_str(),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(hash.to_string().len(), 64);
    let id = ProjectId::from_canonical_path("/games/moss-knight");
    assert_eq!(id.as_str().len(), 16);
    assert_eq!(id, ProjectId::from_canonical_path("/games/moss-knight"));

    let path = RelPath::new("art-src\\knight\\idle.PNG");
    assert_eq!(path.as_str(), "art-src/knight/idle.PNG");
    assert_eq!(path.file_name(), "idle.PNG");
    assert!(path.is_in("art-src"));
    assert!(!RelPath::new("art-src2/a.png").is_in("art-src"));
    assert!(is_media(&path));
    assert!(!is_media(&RelPath::new("game/main.tscn")));

    let failure = CheckFailure::new(&RelPath::new("a.md"), Some(3), "broken");
    assert_eq!(failure.to_string(), "a.md:3: broken");
    assert_eq!(
        CheckFailure::new(&RelPath::new("a.md"), None, "broken").to_string(),
        "a.md: broken"
    );
}
