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
use jg_app::models::project::{CharacterState, DEPARTMENTS, DepartmentStatus, ProjectModel};
use jg_app::service_client::{DataSource, LocalFuture};
use jg_app::studio::character::Character;
use jg_app::views::Screen;
use jg_app::views::root::RootView;
use jg_protocol::jg_domain::common::{ProjectId, RelPath};
use jg_protocol::jg_domain::event::EventLine;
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
            line: "Idle".to_owned()
        }
    );
    let limited = project("rate-limited");
    assert_eq!(
        status(&limited, Department::Code),
        DepartmentStatus {
            character: CharacterState::Waiting,
            line: "Paused until 14:00 UTC: The subscription limit was reached".to_owned()
        }
    );
    let decided = project("decision-waiting");
    assert_eq!(
        status(&decided, Department::Code).character,
        CharacterState::Done
    );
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
    let root_state = state.clone();
    let window = cx.open_window(size(px(1200.), px(800.)), |window, cx| {
        let root = cx.new(|cx| RootView::new(root_state, Audio::new(AudioMode::Disabled), cx));
        gpui_kit::base::Root::new(root, window, cx)
    });
    let window: AnyWindowHandle = window.into();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .unwrap();
    (window, state)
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

#[test]
fn a_pinned_clock_switches_the_loop_at_once() {
    let loops = |_| (12, 12);
    let mut pinned = Character::new(CharacterState::Idle);
    pinned.step(CharacterState::Idle, PINNED_MS, loops, true, false);
    let shown = pinned.step(CharacterState::Working, PINNED_MS, loops, true, false);
    assert_eq!(shown.state, CharacterState::Working);

    // A running clock finishes the loop first: 12 frames at 12 fps is one loop per second.
    let mut running = Character::new(CharacterState::Idle);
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
    let mut still = Character::new(CharacterState::Idle);
    still.step(CharacterState::Idle, 1_000, loops, false, true);
    let shown = still.step(CharacterState::Done, 1_500, loops, false, true);
    assert_eq!((shown.state, shown.frame), (CharacterState::Done, 0));
}

#[test]
fn every_department_has_a_status() {
    let model = project("studio-busy");
    for department in DEPARTMENTS {
        assert_ne!(status(&model, department).line, "");
    }
}
