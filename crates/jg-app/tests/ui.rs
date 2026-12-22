//! UI cases (design file 45). Fixture snapshots go through `ProjectModel::from_snapshot`, with a
//! fixture `DataSource` and a pinned clock. One case per step-4 part.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, SharedString, TestAppContext, px, size};
use jg_app::app_settings::AppSettings;
use jg_app::audio::{Audio, AudioMode};
use jg_app::clock::AnimationClock;
use jg_app::ids;
use jg_app::models::AppState;
use jg_app::models::project::{
    COLUMNS, CharacterState, DEPARTMENTS, DepartmentStatus, MediaKind, NeedsYou, ProjectModel,
    StatusFlag, badge_word, blocker_words, column_word, media_kind, verdict_line,
};
use jg_app::service_client::{DataSource, LocalFuture};
use jg_app::studio::character::Character;
use jg_app::views::Screen;
use jg_app::views::root::RootView;
use jg_protocol::jg_domain::common::{ProjectId, RelPath, RunId};
use jg_protocol::jg_domain::event::{EventLine, parse_line};
use jg_protocol::jg_domain::snapshot::{LogRef, replay_start};
use jg_protocol::jg_domain::task::Department;
use time::UtcOffset;

const PINNED_MS: u64 = 60_000;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name)
        .canonicalize()
        .unwrap()
}

fn project(name: &str) -> ProjectModel {
    let root = fixture(name);
    let snapshot = jg_store::load_project(&root).unwrap();
    ProjectModel::from_snapshot(
        ProjectId::from_canonical_path(&root.to_string_lossy()),
        snapshot,
    )
}

/// Serves the files of one fixture, as the service would.
struct FixtureSource {
    root: PathBuf,
}

impl DataSource for FixtureSource {
    fn read_blob(&self, _: &ProjectId, path: &RelPath) -> LocalFuture<Result<Vec<u8>, String>> {
        let bytes =
            jg_store::read_chunk(&self.root, path, 0, u64::MAX).map_err(|error| error.to_string());
        Box::pin(async move { bytes })
    }

    fn read_log(
        &self,
        _: &ProjectId,
        log: &LogRef,
        from: u32,
        max: u32,
    ) -> LocalFuture<Result<Vec<EventLine>, String>> {
        let lines = jg_store::log_path(&self.root, log)
            .ok_or_else(|| "no such log".to_owned())
            .and_then(|path| {
                jg_store::read_lines(&path, from, max).map_err(|error| error.to_string())
            });
        Box::pin(async move { lines })
    }
}

fn status(model: &ProjectModel, department: Department) -> DepartmentStatus {
    model.department_status(department, UtcOffset::UTC)
}

fn working(line: &str) -> DepartmentStatus {
    DepartmentStatus {
        character: CharacterState::Working,
        line: line.to_owned(),
        flag: StatusFlag::None,
    }
}

// 4a: service client, models and clock.

#[test]
fn needs_you_lists_decisions_checks_and_blockers() {
    assert_eq!(project("decision-waiting").needs_you().len(), 1);
    assert_eq!(project("check-failed").needs_you().len(), 4);
    assert_eq!(project("export-blocked").needs_you().len(), 3);
    assert_eq!(project("studio-busy").needs_you().len(), 0);
}

#[test]
fn status_lines_follow_the_run_states() {
    let busy = project("studio-busy");
    assert_eq!(
        status(&busy, Department::Art),
        working("Working: Knight sprite")
    );
    assert_eq!(
        status(&busy, Department::Story),
        DepartmentStatus {
            character: CharacterState::Idle,
            line: "Idle".to_owned(),
            flag: StatusFlag::None,
        }
    );
    let limited = project("rate-limited");
    assert_eq!(
        status(&limited, Department::Code),
        DepartmentStatus {
            character: CharacterState::Waiting,
            line: "Paused until 14:00".to_owned(),
            flag: StatusFlag::None,
        }
    );
    let decided = project("decision-waiting");
    assert_eq!(
        status(&decided, Department::Code).character,
        CharacterState::Done
    );
    let art = status(&decided, Department::Art);
    assert_eq!(art.flag, StatusFlag::NeedsYou);
    assert_eq!(art.line, "Needs you: Art style");
    let findings = status(&project("review-findings"), Department::Code);
    assert_eq!(findings.flag, StatusFlag::NeedsYou);
    assert_eq!(findings.line, "Needs you: Shadow swap");
}

#[test]
fn a_replayed_state_event_changes_the_status_line() {
    let root = fixture("studio-busy");
    let snapshot = jg_store::load_project(&root).unwrap();
    let log = snapshot
        .runs
        .iter()
        .find(|run| run.run.as_str() == "r-art")
        .unwrap()
        .cursor
        .log
        .clone();
    let mut model = ProjectModel::from_snapshot(
        ProjectId::from_canonical_path(&root.to_string_lossy()),
        replay_start(&snapshot),
    );
    assert_eq!(
        status(&model, Department::Art).character,
        CharacterState::Idle
    );

    let path = jg_store::log_path(&root, &log).unwrap();
    for (line, index) in jg_store::read_lines(&path, 0, 2).unwrap().iter().zip(0..) {
        model.apply_run_event(&log, Some(index), line);
    }
    assert_eq!(
        status(&model, Department::Art),
        working("Working: Knight sprite")
    );

    model.restart();
    assert_eq!(
        status(&model, Department::Art).character,
        CharacterState::Idle
    );
}

#[test]
fn a_pinned_clock_stands_still_and_shows_utc() {
    let clock = AnimationClock::pinned(PINNED_MS);
    assert_eq!(clock.ms(), PINNED_MS);
    assert!(clock.is_pinned());
    assert_eq!(clock.offset(), UtcOffset::UTC);
}

/// A window showing `name`, with a fixture data source and a pinned clock.
fn open(cx: &mut TestAppContext, name: &str) -> (AnyWindowHandle, Entity<AppState>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        jg_app::theme::init(cx);
    });
    let source = Rc::new(FixtureSource {
        root: fixture(name),
    });
    let model = project(name);
    let state = cx.new(|cx| {
        let mut state = AppState::new(
            AnimationClock::pinned(PINNED_MS),
            AppSettings::default(),
            source,
        );
        state.set_project(model, cx);
        state
    });
    (root_window(cx, &state), state)
}

/// A window with no project, as the app starts with no `--open` and no recent project.
fn open_first_run(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppState>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        jg_app::theme::init(cx);
    });
    let source = Rc::new(FixtureSource {
        root: fixture("studio-busy"),
    });
    let state = cx.new(|_| {
        let mut state = AppState::new(
            AnimationClock::pinned(PINNED_MS),
            AppSettings::default(),
            source,
        );
        state.first_run = true;
        state
    });
    (root_window(cx, &state), state)
}

fn root_window(cx: &mut TestAppContext, state: &Entity<AppState>) -> AnyWindowHandle {
    let root_state = state.clone();
    let window = cx.open_window(size(px(1200.), px(800.)), |window, cx| {
        let root = cx.new(|cx| RootView::new(root_state, Audio::new(AudioMode::Disabled), cx));
        gpui_kit::base::Root::new(root, window, cx)
    });
    let window: AnyWindowHandle = window.into();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    window
}

fn screen(cx: &mut TestAppContext, state: &Entity<AppState>) -> Screen {
    cx.update(|cx| state.read(cx).screen)
}

#[gpui_kit::test]
fn every_fixture_renders(cx: &mut TestAppContext) {
    for name in [
        "new-project",
        "decision-waiting",
        "studio-busy",
        "check-failed",
        "export-blocked",
        "rate-limited",
    ] {
        open(cx, name);
    }
}

// 4b: navigation and the studio.

#[gpui_kit::test]
fn the_sidebar_opens_every_screen(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    for target in Screen::NAV.into_iter().rev() {
        cx.update_window(window, |_, window, cx| {
            window.click(SharedString::from(ids::nav(&target.id())), cx);
        })
        .unwrap();
        assert_eq!(screen(cx, &state), target);
    }
}

#[gpui_kit::test]
fn the_needs_you_count_matches_the_model(cx: &mut TestAppContext) {
    for name in ["decision-waiting", "check-failed", "export-blocked"] {
        let (window, _) = open(cx, name);
        let expected = project(name).needs_you().len().to_string();
        cx.update_window(window, |_, window, _| {
            assert_eq!(
                window.find(ids::NEEDS_YOU_COUNT).label(),
                Some(expected.as_str())
            );
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn the_studio_shows_each_status_line(cx: &mut TestAppContext) {
    for name in ["studio-busy", "rate-limited", "decision-waiting"] {
        let (window, _) = open(cx, name);
        let model = project(name);
        cx.update_window(window, |_, window, _| {
            for department in DEPARTMENTS {
                let expected = status(&model, department).line;
                assert_eq!(
                    window
                        .find(SharedString::from(ids::status(department)))
                        .label(),
                    Some(expected.as_str())
                );
            }
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn a_studio_spot_opens_its_department(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    cx.update_window(window, |_, window, cx| {
        window.click(SharedString::from(ids::spot(Department::Art)), cx);
    })
    .unwrap();
    assert_eq!(screen(cx, &state), Screen::Department(Department::Art));
}

#[gpui_kit::test]
fn studio_nameplates_open_the_same_department_as_the_character(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    for department in DEPARTMENTS {
        cx.update_window(window, |_, window, cx| {
            window.click(SharedString::from(ids::status(department)), cx);
        })
        .unwrap();
        assert_eq!(screen(cx, &state), Screen::Department(department));
        cx.update_window(window, |_, window, cx| {
            window.click(SharedString::from(ids::nav(&Screen::Studio.id())), cx);
        })
        .unwrap();
    }
}

#[gpui_kit::test]
fn studio_shortcuts_open_chat_and_pending_decisions(cx: &mut TestAppContext) {
    for (id, target) in [
        (ids::TALK_TO_PEC, Screen::Chat),
        (ids::STUDIO_ALERT, Screen::NeedsYou),
    ] {
        let (window, state) = open(cx, "decision-waiting");
        cx.update_window(window, |_, window, cx| window.click(id, cx))
            .unwrap();
        assert_eq!(screen(cx, &state), target);
    }
}

#[gpui_kit::test]
fn studio_spots_support_keyboard_activation(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    let id = SharedString::from(ids::spot(Department::Art));
    cx.update_window(window, |_, window, cx| {
        for _ in 0..=Screen::NAV.len() + DEPARTMENTS.len() {
            window.press("tab", cx);
            if window.find(id.clone()).focused() == Some(true) {
                break;
            }
        }
        assert_eq!(window.find(id).focused(), Some(true));
        window.press("enter", cx);
    })
    .unwrap();
    assert_eq!(screen(cx, &state), Screen::Department(Department::Art));
}

#[test]
fn a_pinned_clock_switches_the_loop_at_once() {
    let loops = |_| (12, 12);
    let mut pinned = Character::new(CharacterState::Idle, 0);
    pinned.step(CharacterState::Idle, PINNED_MS, loops, true, false);
    let shown = pinned.step(CharacterState::Working, PINNED_MS, loops, true, false);
    assert_eq!(shown.state, CharacterState::Working);

    // A running clock finishes the loop first: 12 frames at 12 fps is one loop per second.
    let mut running = Character::new(CharacterState::Idle, 0);
    running.step(CharacterState::Idle, 1_000, loops, false, false);
    assert_eq!(
        running
            .step(CharacterState::Working, 1_500, loops, false, false)
            .state,
        CharacterState::Idle
    );
    assert_eq!(
        running
            .step(CharacterState::Working, 2_000, loops, false, false)
            .state,
        CharacterState::Working
    );

    // Reduce motion: frame 0, and the switch is immediate.
    let mut still = Character::new(CharacterState::Idle, 0);
    still.step(CharacterState::Idle, 1_000, loops, false, true);
    let shown = still.step(CharacterState::Done, 1_500, loops, false, true);
    assert_eq!((shown.state, shown.frame), (CharacterState::Done, 0));
}

#[test]
fn studio_motion_is_staggered_and_freezes_at_the_first_pose() {
    let loops = |_| (12, 12);
    let mut left = Character::new(CharacterState::Idle, 0);
    let mut right = Character::new(CharacterState::Idle, 5);
    let working = CharacterState::Working;
    let a = left.step(working, PINNED_MS, loops, true, false);
    let b = right.step(working, PINNED_MS, loops, true, false);
    assert_ne!(a.frame, b.frame);
    assert_eq!(b, right.step(working, PINNED_MS, loops, true, false));
    for actor in [&mut left, &mut right] {
        let still = actor.step(working, PINNED_MS + 300, loops, false, true);
        assert_eq!((still.frame, still.blink), (0, false));
    }
}

#[test]
fn a_blink_cycle_comes_every_3_to_5_loops() {
    let loops = |_| (12, 12);
    let mut character = Character::new(CharacterState::Idle, 0);
    let blinks: Vec<u64> = (0..36)
        .filter(|&cycle| {
            character
                .step(CharacterState::Idle, cycle * 1_000, loops, false, false)
                .blink
        })
        .collect();
    assert_eq!(blinks.len(), 9);
    for pair in blinks.windows(2) {
        assert!((3..=5).contains(&(pair[1] - pair[0])), "{blinks:?}");
    }
    // Reduce motion never blinks.
    let mut still = Character::new(CharacterState::Idle, 0);
    assert!(
        !still
            .step(CharacterState::Idle, 0, loops, false, true)
            .blink
    );
}

#[test]
fn every_department_has_a_status() {
    let model = project("studio-busy");
    for department in DEPARTMENTS {
        assert_ne!(status(&model, department).line, "");
    }
}

// 4c: the department screen.

fn show(cx: &mut TestAppContext, window: AnyWindowHandle, state: &Entity<AppState>, to: Screen) {
    cx.update(|cx| state.update(cx, |state, cx| state.show(to, cx)));
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

fn label(cx: &mut TestAppContext, window: AnyWindowHandle, id: String) -> Option<String> {
    cx.update_window(window, |_, window, _| {
        window
            .try_find(SharedString::from(id))
            .and_then(|found| found.label().map(str::to_owned))
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_department_shows_its_tasks_runs_and_history(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    show(cx, window, &state, Screen::Department(Department::Art));
    let model = project("studio-busy");
    let mut art_tasks = 0;
    for task in model.tasks() {
        let found = label(cx, window, ids::task(task.id));
        if task.department == Department::Art {
            art_tasks += 1;
            let column = column_word(model.task_column(task));
            assert_eq!(found, Some(format!("{}: {column}", task.title)));
        } else {
            assert_eq!(found, None, "{} is not an Art task", task.title);
        }
    }
    assert!(art_tasks > 0);
    let run = "r-art".parse::<RunId>().unwrap();
    assert_eq!(
        label(cx, window, ids::run(&run)).as_deref(),
        Some("Knight sprite: Working")
    );
    assert_eq!(
        label(cx, window, "department-status".into()).as_deref(),
        Some("Working: Knight sprite")
    );

    // Opening the department read the run's history.
    let history = cx.update(|cx| {
        let project = state.read(cx).project.clone().unwrap();
        project.read(cx).run(&run).unwrap().history.clone()
    });
    assert!(history.is_some_and(|said| !said.is_empty()));
}

#[gpui_kit::test]
fn streamed_text_shows_in_the_run(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    show(cx, window, &state, Screen::Department(Department::Art));
    let run = "r-art".parse::<RunId>().unwrap();
    let delta = parse_line(
        &RelPath::new("test.jsonl"),
        1,
        r#"{"v":0,"ts":"2026-12-16T10:05:00Z","run":"r-art","seq":99,"kind":"text_delta","text":"Rendering the knight"}"#,
    )
    .unwrap();
    let text = cx.update(|cx| {
        let project = state.read(cx).project.clone().unwrap();
        let log = project
            .read(cx)
            .run(&run)
            .unwrap()
            .summary
            .cursor
            .log
            .clone();
        project.update(cx, |model, cx| {
            model.apply_run_event(&log, None, &delta);
            cx.notify();
        });
        project.read(cx).run(&run).unwrap().markdown()
    });
    assert!(text.ends_with("Rendering the knight"));
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
}

#[gpui_kit::test]
fn a_department_lists_its_files_with_badges(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "export-blocked");
    show(cx, window, &state, Screen::Department(Department::Art));
    let model = project("export-blocked");
    let images = model
        .snapshot
        .assets
        .iter()
        .filter(|asset| media_kind(asset.media.as_str()) == Some(MediaKind::Image));
    let mut seen = 0;
    for asset in images {
        seen += 1;
        assert_eq!(
            label(cx, window, ids::asset(&asset.media)),
            Some(format!(
                "{}: {}",
                asset.media,
                if asset.media.is_in("game") {
                    badge_word(asset.badge)
                } else {
                    jg_app::words::SOURCE_ONLY
                }
            ))
        );
    }
    assert_eq!(seen, 6, "3 in game/ and their 3 sources");
    let sound = RelPath::new("game/audio/jump.wav");
    assert_eq!(label(cx, window, ids::asset(&sound)), None);
}

// 4d: the producer chat.

#[gpui_kit::test]
fn the_chat_shows_the_log_and_the_streamed_reply(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    show(cx, window, &state, Screen::Chat);
    assert_eq!(
        label(cx, window, ids::message(0)).as_deref(),
        Some("You: Start everything that is ready.")
    );
    assert_eq!(
        label(cx, window, ids::message(1)).as_deref(),
        Some("Producer: Started 4 tasks: art, audio, code, and a second opinion on movement.")
    );
    assert_eq!(label(cx, window, ids::CHAT_STREAMING.into()), None);

    let delta = parse_line(
        &RelPath::new("test.jsonl"),
        1,
        r#"{"v":0,"ts":"2026-12-16T10:09:00Z","run":"c-1002","seq":2,"kind":"text_delta","text":"On it"}"#,
    )
    .unwrap();
    cx.update(|cx| {
        let project = state.read(cx).project.clone().unwrap();
        let log = project.read(cx).chat.as_ref().unwrap().cursor.log.clone();
        project.update(cx, |model, cx| {
            model.apply_run_event(&log, None, &delta);
            cx.notify();
        });
    });
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    assert_eq!(
        label(cx, window, ids::CHAT_STREAMING.into()).as_deref(),
        Some("Producer: On it")
    );
}

/// The actions that need agents (design file 42), with the screen that holds each.
#[gpui_kit::test]
fn the_m1_actions_are_disabled(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    show(cx, window, &state, Screen::Chat);
    cx.update_window(window, |_, window, _| {
        let send = window.find(ids::CHAT_SEND);
        assert_eq!(send.label(), Some(jg_app::words::SEND));
        assert_eq!(send.disabled(), Some(true));
        assert_eq!(send.description(), Some(jg_app::words::NEEDS_AGENTS));
    })
    .unwrap();

    let (window, state) = open(cx, "decision-waiting");
    show(cx, window, &state, Screen::NeedsYou);
    let waiting = project("decision-waiting")
        .decisions()
        .find(|decision| decision.choice.is_none())
        .unwrap()
        .id;
    cx.update_window(window, |_, window, _| {
        let decide = window.find(SharedString::from(ids::decide(waiting)));
        assert_eq!(decide.label(), Some(jg_app::words::DECIDE));
        assert_eq!(decide.disabled(), Some(true));
        assert_eq!(decide.description(), Some(jg_app::words::NEEDS_AGENTS));
    })
    .unwrap();

    let (window, state) = open(cx, "review-findings");
    show(cx, window, &state, Screen::Tasks);
    let reviewed = project("review-findings").tasks().next().unwrap().id;
    cx.update_window(window, |_, window, _| {
        let approve = window.find(SharedString::from(ids::approve(reviewed)));
        assert_eq!(approve.label(), Some(jg_app::words::OPEN_NEEDS_YOU));
    })
    .unwrap();

    let (window, _) = open_first_run(cx);
    cx.update_window(window, |_, window, _| {
        let make = window.find(ids::MAKE_NEW_GAME);
        assert_eq!(make.label(), Some(jg_app::words::MAKE_NEW_GAME));
        assert_eq!(make.disabled(), Some(true));
        assert_eq!(make.description(), Some(jg_app::words::NEEDS_AGENTS));
    })
    .unwrap();
}

// 4e: needs you.

#[gpui_kit::test]
fn needs_you_shows_every_item_in_plain_words(cx: &mut TestAppContext) {
    for name in [
        "decision-waiting",
        "check-failed",
        "export-blocked",
        "review-findings",
    ] {
        let (window, state) = open(cx, name);
        show(cx, window, &state, Screen::NeedsYou);
        let model = project(name);
        let mut checks = 0;
        for item in model.needs_you() {
            let (id, expected, action) = match item {
                NeedsYou::Decision(decision) => {
                    (ids::decision(decision.id), decision.title.clone(), None)
                }
                NeedsYou::Approval(task) => (
                    ids::approval(task.id),
                    format!(
                        "{}: {}",
                        task.title,
                        verdict_line(
                            model.verdict(task.id).unwrap(),
                            model.findings(task.id).len()
                        )
                    ),
                    Some(jg_app::words::APPROVE_NEXT),
                ),
                NeedsYou::Check(check) => {
                    checks += 1;
                    (
                        ids::check(checks - 1),
                        format!("{}: {}", check_place(check), sentence(&check.problem)),
                        Some(if check.file.as_str().starts_with(".jamgoblin/rights/") {
                            jg_app::words::CHECK_ACTION_RECORD
                        } else if check.file.as_str().starts_with(".jamgoblin/tasks/") {
                            jg_app::words::CHECK_ACTION_TASK
                        } else {
                            jg_app::words::CHECK_ACTION
                        }),
                    )
                }
                NeedsYou::Blocked(asset) => {
                    let (why, action) = blocker_words(asset.reason.as_ref().unwrap());
                    (
                        ids::blocked(&asset.media),
                        format!("{}: {why}", asset.media),
                        Some(action),
                    )
                }
            };
            cx.update_window(window, |_, window, _| {
                let found = window.find(SharedString::from(id));
                assert_eq!(found.label(), Some(expected.as_str()));
                assert_eq!(found.description(), action);
            })
            .unwrap();
        }
    }
}

fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

fn check_place(check: &jg_protocol::jg_domain::check::CheckFailure) -> String {
    match check.line {
        Some(line) => format!("{} (line {line})", check.file),
        None => check.file.to_string(),
    }
}

#[gpui_kit::test]
fn needs_you_says_when_nothing_waits(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    show(cx, window, &state, Screen::NeedsYou);
    assert_eq!(
        label(cx, window, ids::NOTHING_NEEDS_YOU.into()).as_deref(),
        Some(jg_app::words::NOTHING_NEEDS_YOU)
    );
    let (window, state) = open(cx, "decision-waiting");
    show(cx, window, &state, Screen::NeedsYou);
    assert_eq!(label(cx, window, ids::NOTHING_NEEDS_YOU.into()), None);
}

// 4f: the tasks board.

#[gpui_kit::test]
fn the_board_puts_each_task_in_its_column(cx: &mut TestAppContext) {
    for name in ["studio-busy", "decision-waiting", "review-findings"] {
        let (window, state) = open(cx, name);
        show(cx, window, &state, Screen::Tasks);
        let model = project(name);
        for column in COLUMNS {
            let word = column_word(column);
            let tasks = model.column(column);
            assert_eq!(
                label(cx, window, ids::column(&word.to_lowercase())),
                Some(format!("{word}: {}", tasks.len()))
            );
            for task in tasks {
                assert_eq!(
                    label(cx, window, ids::task(task.id)),
                    Some(format!("{}: {word}", task.title))
                );
            }
        }
    }
}

// 4g: assets and audio.

#[gpui_kit::test]
fn the_assets_show_every_file_with_its_badge(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "export-blocked");
    show(cx, window, &state, Screen::Assets);
    let model = project("export-blocked");
    assert_eq!(model.snapshot.assets.len(), 10);
    for asset in &model.snapshot.assets {
        assert_eq!(
            label(cx, window, ids::asset(&asset.media)),
            Some(format!(
                "{}: {}",
                asset.media,
                if asset.media.is_in("game") {
                    badge_word(asset.badge)
                } else {
                    jg_app::words::SOURCE_ONLY
                }
            ))
        );
    }
}

#[gpui_kit::test]
fn the_easel_follows_the_snapshot_and_reports_a_failed_save(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "export-blocked");
    show(cx, window, &state, Screen::Assets);
    let old = RelPath::new("art-src/hero.png");
    let new = RelPath::new("game/sprites/hero.png");
    let clear = format!("{}, {old}", jg_app::words::CLEAR_EASEL);
    let select = format!("{}, {new}", jg_app::words::SHOW_ON_EASEL);
    assert_eq!(label(cx, window, ids::easel(&old)).as_ref(), Some(&clear));
    assert_eq!(label(cx, window, ids::easel(&new)).as_ref(), Some(&select));
    // The test data source has no service client to save the change.
    cx.update_window(window, |_, window, cx| {
        window.click(SharedString::from(ids::easel(&new)), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    assert!(
        label(cx, window, "easel-error".into())
            .unwrap()
            .starts_with(jg_app::words::EASEL_FAILED)
    );
    assert_eq!(label(cx, window, ids::easel(&old)), Some(clear));
    assert_eq!(label(cx, window, ids::easel(&new)), Some(select));
}

#[gpui_kit::test]
fn playing_a_sound_with_no_device_says_so(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "export-blocked");
    show(cx, window, &state, Screen::Assets);
    let sound = RelPath::new("game/audio/jump.wav");
    assert_eq!(label(cx, window, ids::sound_status(&sound)), None);
    cx.update_window(window, |_, window, cx| {
        let down = gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.), px(-1000.)));
        let tile = RelPath::new("game/sprites/hero.png");
        window.scroll(SharedString::from(ids::asset(&tile)), down, cx);
        window.render_frame(cx);
        window.click(SharedString::from(ids::play(&sound)), cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    assert_eq!(
        label(cx, window, ids::sound_status(&sound)).as_deref(),
        Some(jg_app::words::NO_AUDIO_DEVICE)
    );
}

// 4h: usage rights.

#[gpui_kit::test]
fn usage_rights_list_the_game_files_and_the_summary(cx: &mut TestAppContext) {
    for (name, summary) in [
        ("export-blocked", "Blocked: 3 files"),
        ("studio-busy", "No files in the game yet"),
    ] {
        let (window, state) = open(cx, name);
        show(cx, window, &state, Screen::Rights);
        assert_eq!(
            label(cx, window, ids::RIGHTS_SUMMARY.into()).as_deref(),
            Some(summary)
        );
        let model = project(name);
        for asset in &model.snapshot.assets {
            let expected = asset
                .media
                .is_in("game")
                .then(|| format!("{}: {}", asset.media, badge_word(asset.badge)));
            assert_eq!(label(cx, window, ids::rights(&asset.media)), expected);
        }
    }
}

// 4i: settings.

#[gpui_kit::test]
fn settings_show_the_agent_tool_status(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    show(cx, window, &state, Screen::Settings);
    assert_eq!(
        label(cx, window, ids::tool("codex")).as_deref(),
        Some("Codex: Checking…")
    );
    assert_eq!(
        label(cx, window, ids::tool("api-keys")).as_deref(),
        Some("API key or OpenRouter: Coming in a later version")
    );
    let id = ids::tool("claude-code");
    assert_eq!(
        label(cx, window, id.clone()).as_deref(),
        Some("Claude Code: Checking…")
    );
    for (installed, version, expected) in [
        (true, Some("2.1.0"), "Claude Code: Installed 2.1.0"),
        (true, None, "Claude Code: Installed, version unknown"),
        (false, None, "Claude Code: Not installed"),
    ] {
        let push = jg_protocol::PushEvent::RuntimeStatus {
            runtime: "claude-code".to_owned(),
            installed,
            version: version.map(str::to_owned),
        };
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                state.on_event(
                    jg_app::service_client::ClientEvent::Push(Box::new(push)),
                    cx,
                );
            });
        });
        cx.update_window(window, |_, window, cx| window.render_frame(cx))
            .unwrap();
        assert_eq!(label(cx, window, id.clone()).as_deref(), Some(expected));
    }
}

#[gpui_kit::test]
fn reduce_motion_is_saved(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    let config = tempfile::tempdir().unwrap();
    let folder = config.path().to_owned();
    cx.update(|cx| state.update(cx, |state, _| state.config_folder = Some(folder)));
    show(cx, window, &state, Screen::Settings);
    cx.update_window(window, |_, window, cx| {
        window.click(ids::REDUCE_MOTION, cx);
    })
    .unwrap();
    assert!(cx.update(|cx| state.read(cx).settings.reduce_motion));
    assert!(AppSettings::load(config.path()).reduce_motion);
}

// 4j: first run.

fn runtime_status(
    cx: &mut TestAppContext,
    state: &Entity<AppState>,
    runtime: &str,
    version: Option<&str>,
) {
    let push = jg_protocol::PushEvent::RuntimeStatus {
        runtime: runtime.to_owned(),
        installed: version.is_some(),
        version: version.map(str::to_owned),
    };
    cx.update(|cx| {
        state.update(cx, |state, cx| {
            state.on_event(
                jg_app::service_client::ClientEvent::Push(Box::new(push)),
                cx,
            );
        });
    });
}

#[gpui_kit::test]
fn first_run_shows_the_welcome_and_the_tool_check(cx: &mut TestAppContext) {
    let (window, state) = open_first_run(cx);
    runtime_status(cx, &state, "claude-code", None);
    runtime_status(cx, &state, "codex", Some("0.178.0"));
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    for (id, expected) in [
        ("claude-code", "Claude Code: Not installed"),
        ("codex", "Codex: Installed 0.178.0"),
    ] {
        assert_eq!(label(cx, window, ids::tool(id)).as_deref(), Some(expected));
    }
    cx.update_window(window, |_, window, _| {
        // The API key row is in Settings only.
        assert!(window.try_find(ids::tool("api-keys")).is_none());
        // One agent tool is enough.
        assert!(window.try_find(ids::NEEDS_AGENT_TOOL).is_none());
        assert!(window.try_find(ids::nav("studio")).is_none());
    })
    .unwrap();
}

#[gpui_kit::test]
fn first_run_says_when_no_agent_tool_is_found(cx: &mut TestAppContext) {
    let (window, state) = open_first_run(cx);
    runtime_status(cx, &state, "claude-code", None);
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    // Codex is still being checked.
    assert_eq!(label(cx, window, ids::NEEDS_AGENT_TOOL.to_owned()), None);
    runtime_status(cx, &state, "codex", None);
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    assert_eq!(
        label(cx, window, ids::NEEDS_AGENT_TOOL.to_owned()).as_deref(),
        Some(jg_app::words::NEEDS_AGENT_TOOL)
    );
}
