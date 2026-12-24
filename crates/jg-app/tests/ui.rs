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
use jg_app::views::Screen;
use jg_app::views::director::{Bindings, Controls, WebBuild};
use jg_app::views::play::{Jar, jars};
use jg_app::views::root::RootView;
use jg_protocol::jg_domain::common::{Entry, ProjectId, RelPath, RunId};
use jg_protocol::jg_domain::event::{EventLine, parse_line};
use jg_protocol::jg_domain::snapshot::{LogRef, replay_start};
use jg_protocol::jg_domain::task::Department;
use jg_protocol::jg_domain::version::{VersionState, version_path};
use jg_protocol::toolchain::{
    InstallStep, Part, PartState, PartStatus, StepState, ToolchainStatus,
};
use time::UtcOffset;

mod common;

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
    bound_window(cx, state, Rc::new(|_, _| Controls::default()))
}

fn bound_window(
    cx: &mut TestAppContext,
    state: &Entity<AppState>,
    bindings: Bindings,
) -> AnyWindowHandle {
    let root_state = state.clone();
    let window = cx.open_window(size(px(1200.), px(800.)), |window, cx| {
        let root = cx.new(|cx| {
            let mut view = RootView::new(root_state, Audio::new(AudioMode::Disabled), cx);
            view.bindings = bindings;
            view
        });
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
fn unavailable_actions_stay_disabled(cx: &mut TestAppContext) {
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

#[gpui_kit::test]
fn requests_link_the_studio_and_worker_to_the_exact_files(cx: &mut TestAppContext) {
    use jg_protocol::jg_domain::event::AskAnswer;
    let (window, state) = open(cx, "ask-waiting");
    assert_eq!(
        label(cx, window, ids::NEEDS_YOU_COUNT.to_owned()).as_deref(),
        Some("1")
    );
    assert!(
        label(cx, window, ids::status(Department::Code))
            .unwrap()
            .contains(jg_app::words::REQUEST)
    );
    show(cx, window, &state, Screen::Department(Department::Code));
    cx.update_window(window, |_, w, cx| {
        assert!(w.try_find("resume-r-cod").is_none());
        w.click("review-r-cod", cx);
    })
    .unwrap();
    assert_eq!(screen(cx, &state), Screen::NeedsYou);
    show(cx, window, &state, Screen::NeedsYou);
    assert_eq!(
        label(cx, window, "request-r-cod-path-0".into()).as_deref(),
        Some(".github/workflows/ci.yml")
    );
    cx.update_window(window, |_, w, _| {
        assert_eq!(w.find("request-r-cod-allow").disabled(), Some(true));
        assert!(w.try_find(ids::NOTHING_NEEDS_YOU).is_none());
    })
    .unwrap();
    let answers = Rc::new(std::cell::RefCell::new(Vec::new()));
    let record = answers.clone();
    let window = bound_window(
        cx,
        &state,
        Rc::new(move |_, _| {
            let record = record.clone();
            Controls {
                answer: Some(Rc::new(move |(run, ask, answer), _| {
                    record.borrow_mut().push((run.to_string(), ask, answer));
                })),
                ..Controls::default()
            }
        }),
    );
    cx.update_window(window, |_, w, cx| {
        w.click("request-r-cod-deny", cx);
        w.click("request-r-cod-allow", cx);
    })
    .unwrap();
    assert_eq!(
        *answers.borrow(),
        [
            ("r-cod".into(), "a1".into(), AskAnswer::Deny),
            ("r-cod".into(), "a1".into(), AskAnswer::AllowOnce)
        ]
    );
}

#[gpui_kit::test]
fn decisions_send_only_the_confirmed_choice(cx: &mut TestAppContext) {
    let (_, state) = open(cx, "decision-waiting");
    let model = project("decision-waiting");
    let decision = model.decisions().find(|d| d.choice.is_none()).unwrap();
    let id = decision.id;
    let sent = Rc::new(std::cell::RefCell::new(Vec::new()));
    let record = sent.clone();
    let window = bound_window(
        cx,
        &state,
        Rc::new(move |_, _| {
            let record = record.clone();
            Controls {
                decide: Some(Rc::new(move |choice, _| record.borrow_mut().push(choice))),
                ..Controls::default()
            }
        }),
    );
    show(cx, window, &state, Screen::NeedsYou);
    cx.update_window(window, |_, w, cx| {
        w.click(SharedString::from(ids::option(id, 1)), cx);
        w.render_frame(cx);
        assert!(sent.borrow().is_empty());
        w.click(SharedString::from(ids::decide(id)), cx);
    })
    .unwrap();
    assert_eq!(*sent.borrow(), [(id, decision.options[1].label.clone())]);
}

#[gpui_kit::test]
fn an_open_question_leads_to_pec_without_a_link_back(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "new-project");
    let mut model = project("new-project");
    let question = model.snapshot.decisions[0].parsed.as_mut().unwrap();
    question.options.clear();
    let id = question.id;
    cx.update(|app| state.update(app, |state, cx| state.set_project(model, cx)));
    show(cx, window, &state, Screen::NeedsYou);
    cx.update_window(window, |_, w, cx| {
        assert!(w.try_find(SharedString::from(ids::decide(id))).is_none());
        w.click(SharedString::from(format!("decision-{id}-chat")), cx);
    })
    .unwrap();
    assert_eq!(screen(cx, &state), Screen::Chat);
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("chat-strip-open-needs-you").is_none());
        assert!(w.try_find(ids::CHAT_INPUT).is_some());
    })
    .unwrap();
}

#[gpui_kit::test]
fn chat_keeps_a_draft_and_sends_once(cx: &mut TestAppContext) {
    let (_, state) = open(cx, "studio-busy");
    let sent = Rc::new(std::cell::RefCell::new(Vec::new()));
    let record = sent.clone();
    let window = bound_window(
        cx,
        &state,
        Rc::new(move |_, _| {
            let record = record.clone();
            Controls {
                send: Some(Rc::new(move |message, _| record.borrow_mut().push(message))),
                ..Controls::default()
            }
        }),
    );
    show(cx, window, &state, Screen::Chat);
    cx.update_window(window, |_, w, cx| {
        assert_eq!(w.find(ids::CHAT_SEND).disabled(), Some(true));
        w.click(ids::CHAT_INPUT, cx);
        w.input("  Add a moon  ", cx);
    })
    .unwrap();
    show(cx, window, &state, Screen::Studio);
    show(cx, window, &state, Screen::Chat);
    cx.update_window(window, |_, w, cx| {
        w.click(ids::CHAT_SEND, cx);
        w.render_frame(cx);
        assert_eq!(w.find(ids::CHAT_SEND).disabled(), Some(true));
        w.click(ids::CHAT_INPUT, cx);
        w.input("Start at dusk", cx);
        w.press("enter", cx);
    })
    .unwrap();
    assert_eq!(*sent.borrow(), ["Add a moon", "Start at dusk"]);
}

/// A window with two games on the shelf, on `screen`. A project is the idea that waits.
fn open_shelf(
    cx: &mut TestAppContext,
    screen: Screen,
    idea: Option<ProjectModel>,
) -> (AnyWindowHandle, Entity<AppState>) {
    let (_, state) = open_first_run(cx);
    cx.update(|cx| {
        state.update(cx, |state, cx| {
            let (shelf, recent) = common::shelf();
            state.first_run = false;
            state.shelf = shelf;
            state.settings.recent = recent;
            if let Some(idea) = idea {
                state.path = Some("/drafts/one".into());
                state.settings.draft.clone_from(&state.path);
                state.set_project(idea, cx);
            }
            state.show(screen, cx);
        });
    });
    (root_window(cx, &state), state)
}

#[gpui_kit::test]
fn the_shelf_has_a_jar_for_each_game(cx: &mut TestAppContext) {
    let (window, state) = open_shelf(cx, Screen::Shelf, None);
    cx.update_window(window, |_, w, cx| {
        let jar = |index| w.find(SharedString::from(ids::jar(index)));
        assert_eq!(jar(0).label(), Some("Moss Knight. The goblins work on it"));
        assert_eq!(jar(1).label(), Some("Comet Post. New version ready"));
        assert_eq!(w.find(ids::PLAY_NEWEST).label(), Some("Play Comet Post"));
        w.click(ids::TO_SETTINGS, cx);
        w.render_frame(cx);
        // Settings with no game open has a way back.
        w.click(ids::TO_SHELF, cx);
        w.render_frame(cx);
        w.click(ids::NEW_JAR, cx);
    })
    .unwrap();
    assert_eq!(screen(cx, &state), Screen::NewGame);
}

#[gpui_kit::test]
fn a_new_game_needs_only_an_idea(cx: &mut TestAppContext) {
    let (window, state) = open_first_run(cx);
    runtime_status(cx, &state, "codex", Some("1.0"));
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click(ids::MAKE_NEW_GAME, cx);
        w.render_frame(cx);
        assert_eq!(w.find(ids::TELL_THE_IDEA).disabled(), Some(true));
        w.click(ids::IDEA, cx);
        w.input("A moss knight climbs a tower", cx);
        w.render_frame(cx);
        assert_eq!(w.find(ids::TELL_THE_IDEA).disabled(), None);
    })
    .unwrap();
    assert_eq!(screen(cx, &state), Screen::NewGame);
    for runtime in ["claude-code", "codex"] {
        runtime_status(cx, &state, runtime, None);
    }
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find(ids::TELL_THE_IDEA).disabled(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_question_of_pec_shows_with_no_card(cx: &mut TestAppContext) {
    let said = [("director", common::IDEA), ("agent", "Do you steer it?")];
    let idea = common::with_chat(project("new-project"), &said);
    let (window, _) = open_shelf(cx, Screen::NewGame, Some(idea));
    cx.update_window(window, |_, w, _| {
        assert_eq!(w.find(ids::PEC_WORKS).label(), Some("Do you steer it?"));
        assert!(w.try_find(ids::CARD).is_none() && w.try_find(ids::MAKE_IT).is_none());
        w.find(ids::FIX);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_director_changes_the_card_and_the_folder(cx: &mut TestAppContext) {
    let idea = common::with_chat(project("new-project"), &[("director", common::IDEA)]);
    let idea = common::with_card(idea);
    let (window, state) = open_shelf(cx, Screen::NewGame, Some(idea));
    cx.update_window(window, |_, w, cx| {
        assert_eq!(w.find(ids::CARD).label(), Some("Comet Post"));
        assert_eq!(w.find(ids::MAKE_IT).disabled(), None);
        w.click("change-you_win", cx);
        w.render_frame(cx);
        assert_eq!(w.find(ids::MAKE_IT).disabled(), Some(true));
        w.click(ids::LINE_DONE, cx);
        w.render_frame(cx);
        assert_eq!(w.find(ids::MAKE_IT).disabled(), None);
        w.click(ids::CHOOSE_FOLDER, cx);
    })
    .unwrap();
    let folder = fixture("new-project");
    cx.simulate_path_prompt_response(|options| {
        assert!(options.directories && !options.files && !options.multiple);
        Some(vec![folder.clone()])
    });
    cx.run_until_parked();
    let chosen = cx.update(|cx| state.read(cx).settings.games_folder());
    assert_eq!(chosen, folder);
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click(ids::START_AGAIN, cx);
        w.render_frame(cx);
        assert!(w.try_find(ids::CARD).is_none());
        w.find(ids::IDEA);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_first_minutes_show_what_comes(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    cx.update(|cx| {
        state.update(cx, |state, cx| {
            state.set_project(common::with_card(project("studio-busy")), cx);
        });
    });
    show(cx, window, &state, Screen::Play);
    cx.update_window(window, |_, w, _| {
        assert!(w.try_find(ids::STAGE_START).is_none(), "nothing to play");
        assert!(w.try_find(ids::GET_TOOLS).is_none());
        let coming = w.find(SharedString::from(ids::coming(1)));
        assert_eq!(coming.label(), Some("Knight sprite"));
    })
    .unwrap();
    let missing = ToolchainStatus {
        parts: vec![PartStatus {
            part: Part::Rust,
            state: PartState::Missing,
            version: None,
            detail: None,
        }],
        ..ToolchainStatus::default()
    };
    cx.update(|cx| {
        state.update(cx, |state, cx| {
            state.toolchain.status = Some(missing);
            cx.notify();
        });
    });
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click(ids::GET_TOOLS, cx);
    })
    .unwrap();
    assert_eq!(screen(cx, &state), Screen::Settings);
}

#[gpui_kit::test]
fn game_tools_show_progress_and_retry_failures(cx: &mut TestAppContext) {
    use jg_app::service_client::ClientEvent;
    use jg_protocol::PushEvent;
    let (window, state) = open(cx, "studio-busy");
    let push = |cx: &mut TestAppContext, event| {
        cx.update(|cx| {
            state.update(cx, |state, cx| {
                state.on_event(ClientEvent::Push(Box::new(event)), cx);
            });
        });
    };
    let status = |installing, state| {
        PushEvent::Toolchain(ToolchainStatus {
            parts: vec![PartStatus {
                part: Part::Rust,
                state,
                version: None,
                detail: None,
            }],
            installing,
            toolchain_bytes: 2_400_000_000,
            builds_bytes: 615_000_000,
            ..ToolchainStatus::default()
        })
    };
    push(cx, status(true, PartState::Missing));
    push(
        cx,
        PushEvent::InstallProgress {
            step: InstallStep::Download,
            state: StepState::Running,
            line: Some("2 MB".into()),
        },
    );
    show(cx, window, &state, Screen::Settings);
    assert_eq!(
        label(cx, window, ids::DISK_USAGE.into()).as_deref(),
        Some("Tools 2.4 GB · Builds 615 MB")
    );
    assert_eq!(
        label(cx, window, ids::INSTALL_STATUS.into()).as_deref(),
        Some("Downloading Rust · 2 MB")
    );
    cx.update_window(window, |_, w, _| {
        assert!(w.try_find(ids::INSTALL).is_none());
    })
    .unwrap();
    push(
        cx,
        PushEvent::InstallProgress {
            step: InstallStep::Download,
            state: StepState::Failed {
                reason: "Download stopped".into(),
            },
            line: None,
        },
    );
    push(cx, status(false, PartState::Missing));
    show(cx, window, &state, Screen::Settings);
    assert_eq!(
        label(cx, window, ids::INSTALL_STATUS.into()).as_deref(),
        Some("Download stopped")
    );
    cx.update_window(window, |_, w, cx| {
        assert_eq!(
            w.find(ids::INSTALL).label(),
            Some(jg_app::words::RETRY_INSTALL)
        );
        w.click(ids::INSTALL, cx);
    })
    .unwrap();
    show(cx, window, &state, Screen::Settings);
    assert_eq!(
        label(cx, window, ids::INSTALL_STATUS.into()).as_deref(),
        Some("the service is not connected")
    );
}

#[gpui_kit::test]
fn first_run_can_check_ready_tools_again(cx: &mut TestAppContext) {
    let (window, state) = open_first_run(cx);
    cx.update(|cx| {
        state.update(cx, |s, cx| {
            s.toolchain.status = Some(ToolchainStatus {
                parts: vec![PartStatus {
                    part: Part::Rust,
                    state: PartState::Ready,
                    version: None,
                    detail: None,
                }],
                ..ToolchainStatus::default()
            });
            cx.notify();
        });
    });
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert!(w.try_find(ids::INSTALL).is_none());
        w.click(ids::CHECK_TOOLS, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| w.render_frame(cx))
        .unwrap();
    assert_eq!(
        label(cx, window, ids::INSTALL_STATUS.into()).as_deref(),
        Some("the service is not connected")
    );
}

#[gpui_kit::test]
fn worker_buttons_follow_the_current_run(cx: &mut TestAppContext) {
    use jg_protocol::jg_domain::snapshot::RunState;
    let (_, state) = open(cx, "studio-busy");
    let clicks = Rc::new(std::cell::RefCell::new(Vec::new()));
    let record = clicks.clone();
    let window = bound_window(
        cx,
        &state,
        Rc::new(move |state, cx| {
            let project = state.read(cx).project.as_ref().unwrap().read(cx);
            let art = project.department_runs(Department::Art).next().unwrap();
            let stop = record.clone();
            let resume = record.clone();
            let play = record.clone();
            Controls {
                stop: Some(Rc::new(move |id, _| {
                    stop.borrow_mut().push(format!("stop-{id}"));
                })),
                resume: Some(Rc::new(move |id, _| {
                    resume.borrow_mut().push(format!("resume-{id}"));
                })),
                build: if art.summary.state == RunState::Done {
                    WebBuild::Ready(Some(art.summary.run.clone()))
                } else {
                    WebBuild::Building
                },
                play: Some(Rc::new(move |(), _| {
                    play.borrow_mut().push("play".to_owned());
                })),
                ..Controls::default()
            }
        }),
    );
    cx.update_window(window, |_, w, _| {
        assert_eq!(w.find(ids::PLAY_WEB).disabled(), Some(true));
    })
    .unwrap();
    for (status, id) in [
        (RunState::Working, "stop-r-art"),
        (RunState::Paused, "resume-r-art"),
        (RunState::Done, ids::PLAY_WEB),
    ] {
        let mut model = project("studio-busy");
        model
            .runs
            .iter_mut()
            .find(|r| r.summary.department == Department::Art)
            .unwrap()
            .summary
            .state = status;
        cx.update(|app| state.update(app, |state, cx| state.set_project(model, cx)));
        show(cx, window, &state, Screen::Department(Department::Art));
        cx.update_window(window, |_, w, cx| w.click(id, cx))
            .unwrap();
    }
    show(cx, window, &state, Screen::Studio);
    cx.update_window(window, |_, w, cx| w.click(ids::PLAY_WEB, cx))
        .unwrap();
    assert_eq!(
        *clicks.borrow(),
        ["stop-r-art", "resume-r-art", "play", "play"]
    );
}

#[gpui_kit::test]
fn merge_requests_and_retry_failures_use_their_own_run(cx: &mut TestAppContext) {
    use jg_protocol::jg_domain::event::AskKind;
    let (window, state) = open(cx, "ask-waiting");
    for (kind, title) in [
        (AskKind::NewDependencies, jg_app::words::NEW_DEPENDENCIES),
        (AskKind::DeletedFiles, jg_app::words::DELETED_FILES),
    ] {
        let mut model = project("ask-waiting");
        let run = &mut model.runs[0].summary;
        let id = ids::request(&run.run);
        run.ask.as_mut().unwrap().kind = kind;
        cx.update(|app| state.update(app, |state, cx| state.set_project(model, cx)));
        show(cx, window, &state, Screen::NeedsYou);
        assert!(label(cx, window, id).unwrap().contains(title));
    }
    let mut model = project("studio-busy");
    let run = model
        .runs
        .iter_mut()
        .find(|r| r.summary.department == Department::Art)
        .unwrap();
    run.summary.state = jg_protocol::jg_domain::snapshot::RunState::Failed;
    let id = run.summary.run.clone();
    cx.update(|app| state.update(app, |state, cx| state.set_project(model, cx)));
    let window = bound_window(
        cx,
        &state,
        Rc::new(move |_, _| Controls {
            failed_checks: vec![(id.clone(), "Wrong frame count".into())],
            ..Controls::default()
        }),
    );
    show(cx, window, &state, Screen::Studio);
    assert_eq!(
        label(cx, window, ids::status(Department::Art)).as_deref(),
        Some(jg_app::words::CHECK_FAILED_AGAIN)
    );
    show(cx, window, &state, Screen::NeedsYou);
    cx.update_window(window, |_, w, cx| w.click("retry-open-r-art", cx))
        .unwrap();
    assert_eq!(screen(cx, &state), Screen::Department(Department::Art));
}

// The Play screen.

#[gpui_kit::test]
fn play_fills_the_window_and_the_notes_answer(cx: &mut TestAppContext) {
    let (_, state) = open(cx, "ask-waiting");
    let sent = Rc::new(std::cell::RefCell::new(Vec::new()));
    let (messages, answers) = (sent.clone(), sent.clone());
    let window = bound_window(
        cx,
        &state,
        Rc::new(move |_, _| {
            let (messages, answers) = (messages.clone(), answers.clone());
            Controls {
                send: Some(Rc::new(move |text, _| messages.borrow_mut().push(text))),
                answer: Some(Rc::new(move |(run, ask, answer), _| {
                    answers.borrow_mut().push(format!("{run} {ask} {answer:?}"));
                })),
                ..Controls::default()
            }
        }),
    );
    cx.update_window(window, |_, w, cx| {
        w.click(SharedString::from(ids::nav("play")), cx);
        w.render_frame(cx);
        assert!(w.try_find(SharedString::from(ids::nav("chat"))).is_none());
        w.click("request-r-cod-allow", cx);
        w.click(ids::CHAT_INPUT, cx);
        w.input("Add a moon", cx);
        w.press("enter", cx);
    })
    .unwrap();
    assert_eq!(*sent.borrow(), ["r-cod a1 AllowOnce", "Add a moon"]);
    cx.update_window(window, |_, w, cx| w.click(ids::TO_SHELF, cx))
        .unwrap();
    assert_eq!(screen(cx, &state), Screen::Shelf);
}

#[gpui_kit::test]
fn play_says_why_no_game_starts(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "decision-waiting");
    show(cx, window, &state, Screen::Play);
    cx.update_window(window, |_, w, cx| w.click(ids::STAGE_START, cx))
        .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        assert_eq!(
            w.find(ids::STAGE_MESSAGE).label(),
            Some("The goblins could not build the game. the service is not connected")
        );
        w.click(ids::SHOW_ME, cx);
    })
    .unwrap();
    assert_eq!(screen(cx, &state), Screen::NeedsYou);
}

#[test]
fn the_jars_are_the_versions() {
    let busy = project("studio-busy");
    let names = |jars: Vec<Jar>| -> Vec<(String, Option<u32>, bool)> {
        jars.into_iter()
            .map(|jar| (jar.name, jar.number, jar.in_play))
            .collect()
    };
    let first = ("First version".to_owned(), Some(1), true);
    let working = |name: &str| (name.to_owned(), None, false);
    assert_eq!(
        names(jars(&busy, None))[..2],
        [first, working("Knight sprite")]
    );

    let mut done = common::with_versions(project("studio-busy"));
    let shelf = jars(&done, Some(5));
    assert!(shelf[1].left, "the director went back from it");
    let shelf = names(shelf);
    let jar = |name: &str, number, in_play| (name.to_owned(), Some(number), in_play);
    assert_eq!(
        shelf[..4],
        [
            jar("Red cape", 3, false),
            jar("Night fog", 4, false),
            jar("Longer glide", 5, true),
            jar("Night music", 6, false),
        ],
        "the shelf shows the last four"
    );

    for entry in &mut done.snapshot.versions {
        if let Ok(version) = &mut entry.parsed
            && version.number > 1
        {
            version.state = VersionState::Left;
        }
    }
    assert_eq!(
        jars(&done, None)[0].number,
        Some(1),
        "the game now is always there"
    );
}

#[gpui_kit::test]
fn the_director_sees_what_came_while_they_were_away(cx: &mut TestAppContext) {
    let model = common::with_versions(project("studio-busy"));
    let also: Vec<u32> = model.also_leave(3, 5).iter().map(|v| v.number).collect();
    assert_eq!(also, [6], "the music stands on the glide");
    let (window, state) = open(cx, "studio-busy");
    state.update(cx, |state, cx| {
        state.set_project(model, cx);
        state.show(Screen::Play, cx);
    });
    let there = |cx: &mut TestAppContext, id: &str| {
        let id = SharedString::from(id.to_owned());
        cx.update_window(window, |_, w, cx| {
            w.render_frame(cx);
            w.try_find(id).is_some()
        })
        .unwrap()
    };
    let click = |cx: &mut TestAppContext, id: &str| {
        let id = SharedString::from(id.to_owned());
        cx.update_window(window, |_, w, cx| w.click(id, cx))
            .unwrap();
        cx.run_until_parked();
    };
    assert!(there(cx, &ids::away("card", 5)) && there(cx, &ids::away("card", 6)));
    assert!(!there(cx, &ids::away("card", 4)), "it is not new");
    click(cx, ids::PLAY_THE_GAME);
    assert!(!there(cx, ids::AWAY));
    assert!(there(cx, ids::NEW_VERSION) && there(cx, ids::SEE_CHANGE));

    // No service here, so there is no program. The director can still play the new version.
    click(cx, ids::SEE_CHANGE);
    assert!(there(cx, ids::COMPARE) && there(cx, ids::KEEP_IT));
    assert!(there(cx, ids::STAGE_MESSAGE), "it says why");
    click(cx, ids::COMPARE_CLOSE);
    assert!(!there(cx, ids::COMPARE) && there(cx, ids::STAGE));

    // Only what is newer than the last visit shows again.
    let go = |cx: &mut TestAppContext, screen| {
        state.update(cx, |state, cx| state.show(screen, cx));
        cx.run_until_parked();
        cx.update_window(window, |_, w, cx| w.render_frame(cx))
            .unwrap();
    };
    go(cx, Screen::Settings);
    go(cx, Screen::Play);
    assert!(!there(cx, ids::AWAY));
    go(cx, Screen::Settings);
    state.update(cx, |state, cx| {
        let project = state.project.clone().unwrap();
        project.update(cx, |project, _| {
            let mut next = project.version(6).unwrap().clone();
            (next.number, next.before) = (7, Some(6));
            project.snapshot.versions.push(Entry {
                path: version_path(7),
                parsed: Ok(next),
            });
        });
    });
    go(cx, Screen::Play);
    assert!(there(cx, &ids::away("card", 7)) && !there(cx, &ids::away("card", 6)));
}
