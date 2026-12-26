//! UI cases (design file 45). Fixture snapshots go through `ProjectModel::from_snapshot`, with a
//! fixture `DataSource` and a pinned clock.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui_kit::component::theme::Theme;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, SharedString, TestAppContext, px, size};
use jg_app::app_settings::{AppSettings, Light};
use jg_app::audio::{Audio, AudioMode};
use jg_app::clock::AnimationClock;
use jg_app::ids;
use jg_app::models::AppState;
use jg_app::models::project::{NeedsYou, ProjectModel};
use jg_app::service_client::{DataSource, LocalFuture};
use jg_app::views::Screen;
use jg_app::views::director::{Bindings, Controls};
use jg_app::views::play::{Jar, jars};
use jg_app::views::root::RootView;
use jg_protocol::jg_domain::common::{Entry, ProjectId, RelPath, RunId};
use jg_protocol::jg_domain::event::{EventLine, Outcome, Role as RunRole, parse_line};
use jg_protocol::jg_domain::snapshot::{LogRef, RunState, replay_start};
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

#[test]
fn needs_you_lists_decisions_checks_and_blockers() {
    assert_eq!(project("decision-waiting").needs_you().len(), 1);
    assert_eq!(project("check-failed").needs_you().len(), 4);
    assert_eq!(project("export-blocked").needs_you().len(), 3);
    assert_eq!(project("studio-busy").needs_you().len(), 0);
}

#[test]
fn a_replayed_event_starts_a_run() {
    let root = fixture("studio-busy");
    let snapshot = jg_store::load_project(&root).unwrap();
    let art: RunId = "r-art".parse().unwrap();
    let run = snapshot.runs.iter().find(|run| run.run == art).unwrap();
    let log = run.cursor.log.clone();
    let mut model = ProjectModel::from_snapshot(
        ProjectId::from_canonical_path(&root.to_string_lossy()),
        replay_start(&snapshot),
    );
    assert!(model.run(&art).is_none());

    let path = jg_store::log_path(&root, &log).unwrap();
    for (line, index) in jg_store::read_lines(&path, 0, 2).unwrap().iter().zip(0..) {
        model.apply_run_event(&log, Some(index), line);
    }
    let run = &model.run(&art).unwrap().summary;
    assert_eq!(run.state, RunState::Working);
    assert_eq!(run.department, Department::Art);

    model.restart();
    assert!(model.run(&art).is_none());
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
fn open_empty(cx: &mut TestAppContext) -> (AnyWindowHandle, Entity<AppState>) {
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
        state.screen = Screen::Shelf;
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
        "ways-to-try",
    ] {
        let (window, state) = open(cx, name);
        show(cx, window, &state, Screen::Play);
        show(cx, window, &state, Screen::Parts);
        show(cx, window, &state, Screen::Goblins);
    }
}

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
fn the_notes_show_the_log_and_the_streamed_reply(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    show(cx, window, &state, Screen::Play);
    assert_eq!(
        label(cx, window, ids::message(0)).as_deref(),
        Some("You: Start everything that is ready.")
    );
    assert_eq!(
        label(cx, window, ids::message(1)).as_deref(),
        Some("Pec: Started 4 tasks: art, audio, code, and a second opinion on movement.")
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
        Some("Pec: On it")
    );
}

#[gpui_kit::test]
fn nobody_reads_a_message_without_an_agent_tool(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    show(cx, window, &state, Screen::Play);
    cx.update_window(window, |_, w, cx| {
        w.click(ids::CHAT_INPUT, cx);
        w.input("Add a moon", cx);
        w.render_frame(cx);
        assert_eq!(w.find(ids::CHAT_SEND).disabled(), Some(true));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_refused_message_goes_back_to_the_pocket(cx: &mut TestAppContext) {
    let (first, state) = open(cx, "studio-busy");
    cx.update_window(first, |_, window, _| window.remove_window())
        .unwrap();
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
    show(cx, window, &state, Screen::Play);
    // No service answers in this test.
    cx.update(|cx| state.update(cx, |state, cx| state.send_chat("Add a moon".into(), cx)));
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        assert!(w.try_find(ids::NOTICE).is_some());
        w.click(ids::CHAT_SEND, cx);
    })
    .unwrap();
    assert_eq!(*sent.borrow(), ["Add a moon"]);
}

#[gpui_kit::test]
fn settings_show_the_agent_tool_status(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    show(cx, window, &state, Screen::Settings);
    assert_eq!(
        label(cx, window, ids::tool("codex")).as_deref(),
        Some("Codex: Checking…")
    );
    let id = ids::tool("claude-code");
    assert_eq!(
        label(cx, window, id.clone()).as_deref(),
        Some("Claude Code: Checking…")
    );
    for (installed, version, expected) in [
        (true, Some("2.1.0"), "Claude Code: Ready. Click to use it."),
        (
            false,
            None,
            "Claude Code: Not on this computer. See how to install it.",
        ),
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
fn the_look_and_the_sound_are_saved(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    let config = tempfile::tempdir().unwrap();
    let folder = config.path().to_owned();
    cx.update(|cx| state.update(cx, |state, _| state.config_folder = Some(folder)));
    show(cx, window, &state, Screen::Play);
    show(cx, window, &state, Screen::Settings);
    for (name, word) in [
        ("light", "night"),
        ("sound", "off"),
        ("goblins", "hide"),
        ("movement", "less"),
    ] {
        cx.update_window(window, |_, w, cx| {
            w.click(SharedString::from(ids::setting(name, word)), cx);
            w.render_frame(cx);
        })
        .unwrap();
    }
    let saved = AppSettings::load(config.path());
    assert_eq!(saved, cx.update(|cx| state.read(cx).settings.clone()));
    assert_eq!(saved.light, Light::Night);
    assert!(saved.quiet && saved.hides_goblins && saved.reduce_motion);
    assert!(cx.update(|cx| Theme::global(cx).mode.is_dark()));
    // The way back goes to the screen before.
    cx.update_window(window, |_, w, cx| w.click(ids::SETTINGS_BACK, cx))
        .unwrap();
    assert_eq!(screen(cx, &state), Screen::Play);
}

// The tools.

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
fn settings_say_when_no_agent_tool_is_found(cx: &mut TestAppContext) {
    let (window, state) = open_empty(cx);
    show(cx, window, &state, Screen::Settings);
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
fn the_pocket_keeps_a_draft_and_sends_once(cx: &mut TestAppContext) {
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
    show(cx, window, &state, Screen::Play);
    cx.update_window(window, |_, w, cx| {
        assert_eq!(w.find(ids::CHAT_SEND).disabled(), Some(true));
        w.click(ids::CHAT_INPUT, cx);
        w.input("  Add a moon  ", cx);
    })
    .unwrap();
    show(cx, window, &state, Screen::Settings);
    show(cx, window, &state, Screen::Play);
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
    let (_, state) = open_empty(cx);
    cx.update(|cx| {
        state.update(cx, |state, cx| {
            let (shelf, recent) = common::shelf();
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
        w.click(ids::SETTINGS_BACK, cx);
        w.render_frame(cx);
        w.click(ids::NEW_JAR, cx);
    })
    .unwrap();
    assert_eq!(screen(cx, &state), Screen::NewGame);
}

#[gpui_kit::test]
fn a_new_game_needs_an_idea_and_a_place(cx: &mut TestAppContext) {
    let (window, state) = open_empty(cx);
    runtime_status(cx, &state, "codex", Some("1.0"));
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click(ids::NEW_JAR, cx);
        w.render_frame(cx);
        assert_eq!(w.find(ids::TELL_THE_IDEA).disabled(), Some(true));
        w.click(ids::IDEA, cx);
        w.input("A moss knight climbs a tower", cx);
        w.render_frame(cx);
        assert_eq!(w.find(ids::TELL_THE_IDEA).disabled(), Some(true));
        // The places give the game its shape.
        let computer = ids::place(std::env::consts::OS);
        for (place, shape) in [
            (ids::place("web"), jg_app::words::IS_UPRIGHT),
            (computer, jg_app::words::IS_WIDE),
            (ids::place("android"), jg_app::words::IS_UPRIGHT),
        ] {
            w.click(SharedString::from(place), cx);
            w.render_frame(cx);
            assert_eq!(w.find(ids::SHAPE).label(), Some(shape));
        }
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
fn ready_tools_can_be_checked_again(cx: &mut TestAppContext) {
    let (window, state) = open_empty(cx);
    show(cx, window, &state, Screen::Settings);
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
    show(cx, window, &state, Screen::Play);
    cx.update_window(window, |_, w, cx| {
        w.click("request-r-cod-deny", cx);
        w.click("request-r-cod-allow", cx);
        w.click(ids::CHAT_INPUT, cx);
        w.input("Add a moon", cx);
        w.press("enter", cx);
    })
    .unwrap();
    assert_eq!(
        *sent.borrow(),
        ["r-cod a1 Deny", "r-cod a1 AllowOnce", "Add a moon"]
    );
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
        w.click(ids::LET_CODE_LOOK, cx);
        w.render_frame(cx);
        assert!(w.try_find(ids::STAGE_MESSAGE).is_none(), "Code looks at it");
    })
    .unwrap();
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
        [first, working("Now: Knight sprite")]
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

// Questions, parts, and what stands still.

/// What the controls sent, one line for each click.
type Sent = Rc<std::cell::RefCell<Vec<String>>>;

/// The app on `screen`, with controls that write down what the director does.
fn listens(
    cx: &mut TestAppContext,
    model: ProjectModel,
    to: Screen,
) -> (AnyWindowHandle, Entity<AppState>, Sent) {
    let (_, state) = open_empty(cx);
    state.update(cx, |state, cx| {
        state.set_project(model, cx);
        state.show(to, cx);
    });
    let sent = Sent::default();
    let log = sent.clone();
    let bindings: Bindings = Rc::new(move |state, cx| {
        let [chat, decide, stop, resume, leave_out] = std::array::from_fn(|_| log.clone());
        Controls {
            send: Some(Rc::new(move |text, _| chat.borrow_mut().push(text))),
            decide: Some(Rc::new(move |(id, answer), _| {
                decide.borrow_mut().push(format!("{id} {answer}"));
            })),
            stop: Some(Rc::new(move |run, _| {
                stop.borrow_mut().push(format!("stop {run}"));
            })),
            resume: Some(Rc::new(move |run, _| {
                resume.borrow_mut().push(format!("again {run}"));
            })),
            leave_out: Some(Rc::new(move |task, _| {
                leave_out.borrow_mut().push(format!("without {task}"));
            })),
            ..jg_app::bindings::controls(state, cx)
        }
    });
    (bound_window(cx, &state, bindings), state, sent)
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, id: impl Into<SharedString>) {
    let id = id.into();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.click(id, cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| w.render_frame(cx))
        .unwrap();
}

fn there(cx: &mut TestAppContext, window: AnyWindowHandle, id: impl Into<SharedString>) -> bool {
    let id = id.into();
    cx.update_window(window, |_, w, cx| {
        w.render_frame(cx);
        w.try_find(id).is_some()
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_director_tries_an_answer_and_then_uses_it(cx: &mut TestAppContext) {
    let model = common::with_ways(project("studio-busy"));
    let id = model.question().unwrap().id;
    let (window, _, sent) = listens(cx, model, Screen::Play);
    let use_it = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, w, _| {
            w.find(SharedString::from(ids::decide(id))).disabled()
        })
        .unwrap()
    };
    assert_eq!(use_it(cx), Some(true), "no answer yet");
    assert!(!there(cx, window, ids::STAGE_MESSAGE));
    click(cx, window, ids::option(id, 1));
    // It plays at once. No service here, so there is no program.
    assert!(there(cx, window, ids::STAGE_MESSAGE));
    assert!(sent.borrow().is_empty(), "to try is not to decide");
    assert_eq!(use_it(cx), None);
    click(cx, window, ids::option(id, 2));
    click(cx, window, ids::decide(id));
    assert_eq!(*sent.borrow(), [format!("{id} While you hold")]);
}

#[gpui_kit::test]
fn work_that_is_stuck_can_go_on_or_stay_out(cx: &mut TestAppContext) {
    let mut model = common::with_runs(project("studio-busy"), RunState::Failed, "no `glide`");
    // One goblin is stuck.
    let failed = model.failed_runs();
    let first = failed[0].0.clone();
    model
        .runs
        .retain(|run| run.summary.run == first || run.summary.state != RunState::Failed);
    let task = model.run(&first).unwrap().summary.task.unwrap();
    let (window, _, sent) = listens(cx, model, Screen::Play);
    assert!(there(cx, window, ids::STUCK));
    click(cx, window, ids::TRY_WORK_AGAIN);
    click(cx, window, ids::LEAVE_OUT);
    let expected = [format!("again {first}"), format!("without {task}")];
    assert_eq!(*sent.borrow(), expected);
}

#[gpui_kit::test]
fn the_jar_of_a_goblin_at_work_stops_it(cx: &mut TestAppContext) {
    let model = project("studio-busy");
    let jars = jars(&model, None);
    let index = jars.iter().position(|jar| jar.run.is_some()).unwrap();
    let run = jars[index].run.clone().unwrap();
    let task = model.run(&run).unwrap().summary.task.unwrap();
    let (window, state, sent) = listens(cx, model, Screen::Play);
    assert!(!there(cx, window, ids::WORK));
    click(cx, window, ids::version(index));
    assert_eq!(
        label(cx, window, ids::WORK.to_owned()),
        Some(format!(
            "Pec: **{}.** A goblin works on it now.",
            jars[index].name.trim_start_matches("Now: ")
        ))
    );
    click(cx, window, ids::version(index));
    assert!(!there(cx, window, ids::WORK), "another click hides it");
    click(cx, window, ids::version(index));
    click(cx, window, ids::STOP_WORK);

    // The service stops it. The director can start it again or leave it out.
    state.update(cx, |state, cx| {
        let project = state.project.clone().unwrap();
        project.update(cx, |project, _| {
            let stopped = project.runs.iter_mut().find(|it| it.summary.run == run);
            let summary = &mut stopped.unwrap().summary;
            summary.state = RunState::Paused;
            summary.outcome = Some(Outcome::Cancelled);
        });
        cx.notify();
    });
    assert!(!there(cx, window, ids::WORK));
    click(cx, window, ids::START_NOW);
    click(cx, window, ids::LEAVE_OUT);
    let expected = [
        format!("stop {run}"),
        format!("again {run}"),
        format!("without {task}"),
    ];
    assert_eq!(*sent.borrow(), expected);
}

#[gpui_kit::test]
fn the_notes_say_why_nobody_works(cx: &mut TestAppContext) {
    let (window, state, sent) = listens(cx, project("rate-limited"), Screen::Play);
    assert_eq!(
        label(cx, window, ids::ASLEEP.to_owned()).as_deref(),
        Some(
            "Pec: **Nobody works now.** The subscription limit was reached. \
             The goblins start again at 14:00."
        )
    );
    click(cx, window, ids::START_NOW);
    assert_eq!(sent.borrow().len(), 1);
    assert!(sent.borrow()[0].starts_with("again r-"));

    // The director let them rest. That says more than the limit.
    let event = jg_protocol::PushEvent::AgentTools {
        uses: Some("codex".to_owned()),
        logins: std::collections::BTreeMap::new(),
        rests: true,
    };
    state.update(cx, |state, cx| {
        state.on_event(
            jg_app::service_client::ClientEvent::Push(Box::new(event)),
            cx,
        );
    });
    assert!(there(cx, window, ids::WAKE) && !there(cx, window, ids::START_NOW));
    // No service here, so the app says that it could not. The director closes the notice.
    click(cx, window, ids::WAKE);
    assert!(there(cx, window, ids::NOTICE));
    click(cx, window, ids::NOTICE_CLOSE);
    assert!(!there(cx, window, ids::NOTICE));
}

#[gpui_kit::test]
fn pec_repairs_the_broken_files(cx: &mut TestAppContext) {
    let model = project("check-failed");
    let checks = |item: &NeedsYou<'_>| matches!(item, NeedsYou::Check(_));
    let count = model.needs_you().iter().filter(|it| checks(it)).count();
    let (window, _, sent) = listens(cx, model, Screen::Play);
    click(cx, window, ids::REPAIR);
    let sent = sent.borrow();
    assert_eq!(sent[0].matches("\n- ").count(), count, "{sent:?}");
}

#[gpui_kit::test]
fn the_parts_ask_about_the_usage_rights(cx: &mut TestAppContext) {
    let (window, state, _) = listens(cx, project("export-blocked"), Screen::Play);
    click(cx, window, ids::TAB_PARTS);
    assert_eq!(screen(cx, &state), Screen::Parts);
    let bar = |cx: &mut TestAppContext| label(cx, window, ids::RIGHTS_BAR.to_owned()).unwrap();
    assert_eq!(bar(cx), "2 parts have no answer about their rights.");
    click(
        cx,
        window,
        ids::part_question(&RelPath::new("game/sprites/boss.png")),
    );
    assert_eq!(bar(cx), "boss.png: may you use it in a game that you sell?");
    click(cx, window, ids::RIGHTS_YES);
    assert!(
        there(cx, window, ids::NOTICE),
        "no service takes the answer"
    );
    assert!(!there(cx, window, ids::RIGHTS_YES));

    let (window, _, _) = listens(cx, project("new-project"), Screen::Parts);
    assert!(!there(cx, window, ids::RIGHTS_BAR), "nothing to ask");
}

#[gpui_kit::test]
fn a_sound_with_no_device_says_so(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "export-blocked");
    show(cx, window, &state, Screen::Parts);
    let sound = RelPath::new("game/audio/jump.wav");
    click(cx, window, ids::play(&sound));
    assert_eq!(
        label(cx, window, ids::sound_status(&sound)).as_deref(),
        Some(jg_app::words::NO_AUDIO_DEVICE)
    );
}

#[gpui_kit::test]
fn the_director_sees_what_a_goblin_does(cx: &mut TestAppContext) {
    let (window, state, sent) =
        listens(cx, common::with_work(project("studio-busy")), Screen::Play);
    click(cx, window, ids::TAB_GOBLINS);
    assert_eq!(screen(cx, &state), Screen::Goblins);
    // What Pec asked for is row 0.
    let step = |cx: &mut TestAppContext, index| label(cx, window, ids::step(index));
    assert_eq!(step(cx, 2).as_deref(), Some("Reads game/src/play.rs"));
    assert!(!there(cx, window, ids::step_detail(3)));
    click(cx, window, ids::step(3));
    let detail = label(cx, window, ids::step_detail(3)).unwrap();
    assert!(detail.starts_with("cargo test --features dev_tools glide"));
    assert!(detail.contains("left: 4.8"));
    click(cx, window, ids::step(3));
    assert!(!there(cx, window, ids::step_detail(3)));

    click(cx, window, ids::STOP_WORK);
    assert_eq!(*sent.borrow(), ["stop r-cod"]);
}

#[gpui_kit::test]
fn a_click_on_who_works_opens_the_log_of_the_work(cx: &mut TestAppContext) {
    let (window, state) = open(cx, "studio-busy");
    show(cx, window, &state, Screen::Play);
    click(cx, window, ids::WHO_WORKS);
    assert_eq!(screen(cx, &state), Screen::Goblins);
    let open = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let project = state.read(cx).project.clone().unwrap();
            let open = project.read(cx).open_log.clone().unwrap();
            (
                open.log.clone(),
                open.loaded,
                open.steps(UtcOffset::UTC).len(),
            )
        })
    };
    let (log, loaded, steps) = open(cx);
    assert!(matches!(log, LogRef::Run(_)) && loaded && steps > 0);

    // The newest job is the chat of the day.
    click(cx, window, ids::job(0));
    let (log, loaded, steps) = open(cx);
    assert!(matches!(log, LogRef::Chat(_)) && loaded && steps > 0);

    // A line that comes now is there at once.
    let line = parse_line(
        &RelPath::new("test.jsonl"),
        1,
        r#"{"v":0,"ts":"2026-12-16T11:00:00Z","run":"r-new","seq":1,"kind":"message","role":"director","text":"Hello"}"#,
    );
    cx.update(|cx| {
        let project = state.read(cx).project.clone().unwrap();
        project.update(cx, |model, _| {
            model.apply_run_event(&log, Some(99), &line.unwrap());
        });
    });
    assert_eq!(open(cx).2, steps + 1);
}

#[test]
fn the_second_goblin_says_what_it_found() {
    let found = project("review-findings");
    let busy = common::with_review(project("studio-busy"));
    let who = busy.at_work().map(|run| run.role);
    assert_eq!(who, Some(RunRole::Reviewer), "the worker waits for it");
    let said = |number| found.second_opinion(found.version(number).unwrap());
    assert_eq!(said(1), None);
    assert_eq!(
        said(2).as_deref(),
        Some(
            "A second goblin found 2 problems. They went back for repair. 1 small thing is for later."
        )
    );
}
