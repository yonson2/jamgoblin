//! From an idea to a game, and from a thing in the game to a note, through the screens and with the
//! real service. The agent is the fake one of the service's worker tests. `cargo test --workspace` builds the service. Without it there is
//! no test.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::{Child, Command};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Entity, SharedString, TestAppContext, Window, px, size,
};
use jg_app::app_settings::AppSettings;
use jg_app::audio::{Audio, AudioMode};
use jg_app::clock::AnimationClock;
use jg_app::ids;
use jg_app::models::AppState;
use jg_app::service_client::{ClientConfig, ClientEvent, ServiceClient};
use jg_app::views::Screen;
use jg_app::views::root::RootView;
use jg_app::words;
use jg_protocol::jg_domain::card::CardLine;
use jg_protocol::jg_domain::note::{picture_path, take_path};
use jg_protocol::jg_domain::project::Target;
use jg_protocol::paths::{Folders, director_token_path, service_socket};
use jg_protocol::{PROTOCOL_VERSION, PlayBuild};
use tokio::sync::mpsc::UnboundedReceiver;

struct Service(Child);

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn start(program: &Path, home: &Path) -> Service {
    let agent = home.join("agent");
    let fake = include_str!("../../jg-service/tests/protocol/worker.py");
    let fake = fake.replace("PROTOCOL_VERSION", &PROTOCOL_VERSION.to_string());
    std::fs::write(&agent, fake).unwrap();
    std::fs::set_permissions(&agent, std::fs::Permissions::from_mode(0o755)).unwrap();
    let child = Command::new(program)
        .env("JAMGOBLIN_HOME", home)
        .env("JAMGOBLIN_CLAUDE_PATH", &agent)
        .env("JAMGOBLIN_CODEX_PATH", "none")
        .spawn();
    Service(child.unwrap())
}

/// The app in a test window, connected to its own service.
struct Rig {
    state: Entity<AppState>,
    window: AnyWindowHandle,
    events: UnboundedReceiver<ClientEvent>,
    _service: Service,
}

/// `None` when the service is not built.
fn rig(home: &Path, cx: &mut TestAppContext) -> Option<Rig> {
    let program = Path::new(env!("CARGO_TARGET_TMPDIR")).join("../debug/jamgoblind");
    if !program.exists() {
        eprintln!("skipped: the service is not built");
        return None;
    }
    cx.executor().allow_parking();
    let service = start(&program, home);
    let folders = Folders::new(Some(home.to_owned()));
    let socket = service_socket(&folders, jg_protocol::BUILD);
    let (client, events) = ServiceClient::start(ClientConfig {
        director_token: director_token_path(&folders, &socket),
        socket,
        socket_arg: None,
        service_program: home.join("none"),
        versions: None,
    });
    cx.update(|cx| {
        gpui_kit::init(cx);
        jg_app::theme::init(cx);
    });
    let settings = AppSettings {
        games: Some(home.join("games")),
        ..AppSettings::default()
    };
    let source = Rc::new(client.clone());
    let state = cx.new(|cx| {
        let mut state = AppState::new(AnimationClock::pinned(0), settings, source)
            .with_client(client, folders.config.clone());
        state.show(Screen::Shelf, cx);
        state
    });
    let view = state.clone();
    let window = cx.open_window(size(px(1000.), px(640.)), |window, cx| {
        let root = cx.new(|cx| {
            let mut root = RootView::new(view, Audio::new(AudioMode::Disabled), cx);
            root.bindings = Rc::new(jg_app::bindings::controls);
            root
        });
        gpui_kit::base::Root::new(root, window, cx)
    });
    let mut rig = Rig {
        state,
        window: window.into(),
        events,
        _service: service,
    };
    rig.wait(cx, "the agent tool", |state, _| {
        state.tools.get("claude-code").is_some()
    });
    Some(rig)
}

impl Rig {
    fn wait(
        &mut self,
        cx: &mut TestAppContext,
        what: &str,
        ready: impl Fn(&AppState, &App) -> bool,
    ) {
        let started = Instant::now();
        loop {
            while let Ok(event) = self.events.try_recv() {
                self.state.update(cx, |state, cx| state.on_event(event, cx));
            }
            cx.run_until_parked();
            self.draw(cx);
            if cx.update(|cx| ready(self.state.read(cx), cx)) {
                break;
            }
            let notice = cx.update(|cx| self.state.read(cx).notice.clone());
            assert!(started.elapsed().as_secs() < 30, "{what}: {notice:?}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn draw(&self, cx: &mut TestAppContext) {
        self.on_window(cx, Window::render_frame);
    }

    fn on_window<T>(
        &self,
        cx: &mut TestAppContext,
        act: impl FnOnce(&mut Window, &mut App) -> T,
    ) -> T {
        cx.update_window(self.window, |_, window, cx| act(window, cx))
            .unwrap()
    }

    fn click(&self, cx: &mut TestAppContext, id: &str) {
        self.on_window(cx, |window, cx| {
            window.click(SharedString::from(id.to_owned()), cx);
            window.render_frame(cx);
        });
    }

    fn write(&self, cx: &mut TestAppContext, text: &str) {
        self.on_window(cx, |window, cx| {
            window.input(text, cx);
            window.press("enter", cx);
        });
    }
}

#[gpui_kit::test]
fn an_idea_becomes_a_game_through_the_screens(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let home = folder.path().canonicalize().unwrap();
    let Some(mut rig) = rig(&home, cx) else {
        return;
    };

    let card = |state: &AppState, cx: &gpui_kit::App| {
        let project = state.project.as_ref().filter(|_| state.has_idea())?;
        let project = project.read(cx);
        project
            .card()
            .filter(|_| !project.producer_is_working())
            .cloned()
    };

    rig.click(cx, ids::NEW_JAR);
    rig.click(cx, ids::IDEA);
    rig.write(cx, "A comet brings the mail");
    cx.update(|cx| assert!(!rig.state.read(cx).creating, "nobody chose a place"));
    for place in ["web", "android"] {
        rig.click(cx, &ids::place(place));
    }
    rig.click(cx, ids::TELL_THE_IDEA);
    rig.wait(cx, "the card", |state, cx| card(state, cx).is_some());

    rig.click(cx, &ids::change_line(CardLine::YouWin.as_str()));
    rig.on_window(cx, |window, cx| window.press("secondary-a", cx));
    rig.write(cx, "All the mail is home");
    rig.wait(cx, "the new line", |state, cx| {
        card(state, cx).is_some_and(|card| card.you_win == "All the mail is home")
    });

    let places = |state: &AppState, cx: &gpui_kit::App| {
        let project = state.project.as_ref().unwrap().read(cx);
        project.targets().to_vec()
    };
    cx.update(|cx| {
        assert_eq!(
            places(rig.state.read(cx), cx),
            [Target::Web, Target::Android]
        );
    });
    rig.click(cx, &ids::place("web"));
    rig.wait(cx, "one place less", |state, cx| {
        places(state, cx) == [Target::Android]
    });

    rig.click(cx, ids::MAKE_IT);
    rig.wait(cx, "the first task", |state, cx| {
        let game = state.game().filter(|_| state.screen == Screen::Play);
        game.is_some_and(|game| game.read(cx).first_tasks().len() == 1)
    });
    rig.on_window(cx, |window, _| {
        let first = window.find(SharedString::from(ids::coming(0)));
        assert_eq!(first.label(), Some("The rocket flies"));
        assert!(
            window.try_find(ids::STAGE_START).is_none(),
            "nothing to play"
        );
    });
    assert!(home.join("games/comet-post/game").is_dir());

    rig.click(cx, ids::TO_SHELF);
    rig.wait(cx, "the jar", |state, _| state.shelf.games.len() == 1);
    rig.click(cx, ids::NEW_JAR);
    rig.on_window(cx, |window, _| {
        assert!(window.try_find(ids::CARD).is_none(), "a new idea is empty");
        window.find(ids::IDEA);
    });
}

/// A game that needs no build. `cargo test` builds examples.
fn fake_game() -> PlayBuild {
    PlayBuild::Ready {
        program: Path::new(env!("CARGO_BIN_EXE_jamgoblin")).with_file_name("examples/jg-fake-game"),
        denied: Vec::new(),
        version: None,
    }
}

#[gpui_kit::test]
fn the_director_points_at_a_thing_and_pec_hears_it(cx: &mut TestAppContext) {
    let folder = tempfile::tempdir().unwrap();
    let home = folder.path().canonicalize().unwrap();
    let Some(mut rig) = rig(&home, cx) else {
        return;
    };
    let root = home.join("game");
    let made = Command::new("cp")
        .arg("-R")
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/new-project"))
        .arg(&root)
        .status();
    assert!(made.unwrap().success());
    let open = root.clone();
    rig.state.update(cx, |state, cx| state.open(open, cx));
    rig.wait(cx, "the game", |state, _| state.project.is_some());
    rig.state.update(cx, |state, cx| {
        let project = state.project.clone().unwrap();
        project.update(cx, |project, _| project.play_build = Some(fake_game()));
        state.show(Screen::Play, cx);
    });
    rig.draw(cx);

    let shows = |rig: &mut Rig, cx: &mut TestAppContext, id: &'static str, text: &str| {
        let started = Instant::now();
        loop {
            rig.wait(cx, "a frame", |_, _| true);
            let label = rig.on_window(cx, |window, _| {
                let found = window.try_find(id)?;
                Some(found.label().unwrap_or_default().to_owned())
            });
            if label.as_deref() == Some(text) {
                break;
            }
            assert!(started.elapsed().as_secs() < 30, "{id}: {label:?}");
            std::thread::sleep(Duration::from_millis(16));
        }
    };
    rig.click(cx, ids::STAGE_START);
    shows(&mut rig, cx, ids::STAGE_PLAY, words::PAUSE);
    // A touch on the title starts the run, and the square is there from its first step.
    rig.click(cx, ids::STAGE);
    let started = Instant::now();
    while rig.on_window(cx, |window, _| {
        window.try_find(SharedString::from(ids::thing(0))).is_none()
    }) {
        assert!(started.elapsed().as_secs() < 30, "no thing to point at");
        rig.on_window(cx, |window, cx| {
            window.press("escape", cx);
            window.render_frame(cx);
        });
        if rig.on_window(cx, |window, _| {
            window.find(ids::STAGE_PLAY).label() == Some(words::PLAY)
        }) {
            rig.click(cx, ids::STAGE_PLAY);
        }
        std::thread::sleep(Duration::from_millis(50));
        rig.wait(cx, "a frame", |_, _| true);
        rig.on_window(cx, |window, cx| {
            window.press("n", cx);
            window.render_frame(cx);
        });
    }
    rig.click(cx, &ids::thing(0));
    shows(&mut rig, cx, ids::POINT_MARK, "Square");

    // The keys go into the note now, also N.
    rig.write(cx, "not so fast");
    let chat = |state: &AppState, cx: &App| {
        let project = state.project.as_ref()?.read(cx);
        let mut said = project.chat.as_ref()?.messages.iter();
        said.find_map(|said| Some((said.text.clone(), said.note.clone()?)))
    };
    rig.wait(cx, "the note", |state, cx| chat(state, cx).is_some());
    let (text, note) = cx.update(|cx| chat(rig.state.read(cx), cx)).unwrap();
    assert_eq!(text, "not so fast");
    assert_eq!(note.point.thing.as_deref(), Some("Square"));
    assert!(note.point.step > 0);
    let picture = image::open(root.join(picture_path(&note.id).as_str())).unwrap();
    assert_eq!((picture.width(), picture.height()), note.point.size);
    let take = std::fs::read(root.join(take_path(&note.id).as_str())).unwrap();
    let take: jg_stage::Take = serde_json::from_slice(&take).unwrap();
    assert_eq!(take.steps, note.point.step);
    rig.on_window(cx, |window, _| {
        assert!(
            window.try_find(ids::POINT_MARK).is_none(),
            "the note is sent"
        );
    });
}
