//! From an idea to a game, through the screens and with the real service. The agent is the fake one
//! of the service's worker tests. `cargo test --workspace` builds the service. Without it there is
//! no test.
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::process::{Child, Command};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, SharedString, TestAppContext, px, size};
use jg_app::app_settings::AppSettings;
use jg_app::audio::{Audio, AudioMode};
use jg_app::clock::AnimationClock;
use jg_app::ids;
use jg_app::models::AppState;
use jg_app::service_client::{ClientConfig, ServiceClient};
use jg_app::views::Screen;
use jg_app::views::root::RootView;
use jg_protocol::PROTOCOL_VERSION;
use jg_protocol::jg_domain::card::CardLine;
use jg_protocol::paths::{Folders, director_token_path, service_socket};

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

#[gpui_kit::test]
#[expect(
    clippy::too_many_lines,
    reason = "one story, from the shelf to the game"
)]
fn an_idea_becomes_a_game_through_the_screens(cx: &mut TestAppContext) {
    let program = Path::new(env!("CARGO_TARGET_TMPDIR")).join("../debug/jamgoblind");
    if !program.exists() {
        eprintln!("skipped: the service is not built");
        return;
    }
    cx.executor().allow_parking();
    let folder = tempfile::tempdir().unwrap();
    let home = folder.path().canonicalize().unwrap();
    let _service = start(&program, &home);
    let folders = Folders::new(Some(home.clone()));
    let socket = service_socket(&folders, jg_protocol::BUILD);
    let (client, mut events) = ServiceClient::start(ClientConfig {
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
        let root = cx.new(|cx| RootView::new(view, Audio::new(AudioMode::Disabled), cx));
        gpui_kit::base::Root::new(root, window, cx)
    });
    let window = window.into();
    let mut wait =
        |cx: &mut TestAppContext, what: &str, ready: &dyn Fn(&AppState, &gpui_kit::App) -> bool| {
            let started = Instant::now();
            loop {
                while let Ok(event) = events.try_recv() {
                    state.update(cx, |state, cx| state.on_event(event, cx));
                }
                cx.run_until_parked();
                if cx.update(|cx| ready(state.read(cx), cx)) {
                    break;
                }
                let notice = cx.update(|cx| state.read(cx).notice.clone());
                assert!(started.elapsed().as_secs() < 30, "{what}: {notice:?}");
                std::thread::sleep(Duration::from_millis(20));
            }
            cx.update_window(window, |_, window, cx| window.render_frame(cx))
                .unwrap();
        };
    let click = |cx: &mut TestAppContext, id: &str| {
        cx.update_window(window, |_, window, cx| {
            window.click(SharedString::from(id.to_owned()), cx);
            window.render_frame(cx);
        })
        .unwrap();
    };
    let write = |cx: &mut TestAppContext, text: &str| {
        cx.update_window(window, |_, window, cx| {
            window.input(text, cx);
            window.press("enter", cx);
        })
        .unwrap();
    };
    let card = |state: &AppState, cx: &gpui_kit::App| {
        let project = state.project.as_ref().filter(|_| state.has_idea())?;
        let project = project.read(cx);
        project
            .card()
            .filter(|_| !project.producer_is_working())
            .cloned()
    };

    wait(cx, "the agent tool", &|state, _| {
        state.tools.get("claude-code").is_some()
    });
    click(cx, ids::NEW_JAR);
    click(cx, ids::IDEA);
    write(cx, "A comet brings the mail");
    wait(cx, "the card", &|state, cx| card(state, cx).is_some());

    click(cx, &ids::change_line(CardLine::YouWin.as_str()));
    cx.update_window(window, |_, window, cx| window.press("cmd-a", cx))
        .unwrap();
    write(cx, "All the mail is home");
    wait(cx, "the new line", &|state, cx| {
        card(state, cx).is_some_and(|card| card.you_win == "All the mail is home")
    });

    click(cx, ids::MAKE_IT);
    wait(cx, "the first task", &|state, cx| {
        let game = state.game().filter(|_| state.screen == Screen::Play);
        game.is_some_and(|game| game.read(cx).first_tasks().len() == 1)
    });
    cx.update_window(window, |_, window, _| {
        let first = window.find(SharedString::from(ids::coming(0)));
        assert_eq!(first.label(), Some("The rocket flies"));
        assert!(
            window.try_find(ids::STAGE_START).is_none(),
            "nothing to play"
        );
    })
    .unwrap();
    assert!(home.join("games/comet-post/game").is_dir());

    click(cx, ids::TO_SHELF);
    wait(cx, "the jar", &|state, _| state.shelf.games.len() == 1);
    click(cx, ids::NEW_JAR);
    cx.update_window(window, |_, window, _| {
        assert!(window.try_find(ids::CARD).is_none(), "a new idea is empty");
        window.find(ids::IDEA);
    })
    .unwrap();
}
