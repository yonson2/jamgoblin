//! The Jam Goblin desktop app. It reads and changes nothing on disk except its own settings:
//! everything comes from `jamgoblind` through `ServiceClient`.

pub mod app_settings;
pub mod assets;
pub mod audio;
pub mod bindings;
pub mod clock;
pub mod ids;
pub mod models;
pub mod preview;
pub mod service_client;
pub mod theme;
pub mod views;
pub mod words;

use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use audio::{Audio, AudioMode};
use gpui_kit::{AppContext as _, TaskExt as _, TitlebarOptions, WindowOptions, point, px};
use jg_protocol::BUILD;
use jg_protocol::paths::{Folders, SocketName, director_token_path, service_socket};

use crate::app_settings::AppSettings;
use crate::clock::AnimationClock;
use crate::models::AppState;
use crate::service_client::{ClientConfig, ServiceClient};
use crate::views::Screen;
use crate::views::kit::LIGHTS;
use crate::views::root::RootView;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub open: Option<PathBuf>,
    pub socket: Option<String>,
    pub home: Option<PathBuf>,
    pub pin_clock_ms: Option<u64>,
    pub audio: AudioMode,
    /// `JAMGOBLIN_TIMING=1`: the process start, to log the time to the first frame.
    pub timing: Option<Instant>,
    pub local_offset: time::UtcOffset,
}

pub fn run(config: AppConfig) {
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);
            theme::init(cx);
            let folders = Folders::new(config.home.clone());
            let socket = match &config.socket {
                Some(name) if cfg!(windows) => SocketName::Pipe(name.clone()),
                Some(path) => SocketName::Unix(PathBuf::from(path)),
                None => service_socket(&folders, BUILD),
            };
            let service_program = std::env::current_exe()
                .ok()
                .and_then(|exe| {
                    exe.parent()
                        .map(|dir| dir.join(format!("jamgoblind{}", std::env::consts::EXE_SUFFIX)))
                })
                .unwrap_or_default();
            let (client, mut events) = ServiceClient::start(ClientConfig {
                director_token: director_token_path(&folders, &socket),
                socket,
                socket_arg: config.socket.clone(),
                service_program,
                // A developer builds the same version again and again.
                versions: (!cfg!(debug_assertions)).then(|| folders.versions.clone()),
            });
            let settings = AppSettings::load(&folders.config);
            let clock = config.pin_clock_ms.map_or_else(
                || AnimationClock::running(config.local_offset),
                AnimationClock::pinned,
            );
            let open = config
                .open
                .clone()
                .or_else(|| settings.recent.first().cloned());
            let first = match config.open {
                Some(_) => Screen::Play,
                None => Screen::Shelf,
            };
            let source = Rc::new(client.clone());
            let state = cx.new(|cx| {
                let mut state = AppState::new(clock, settings, source)
                    .with_client(client, folders.config.clone());
                // The last game opens behind the shelf, so its work goes on.
                state.show(first, cx);
                if let Some(path) = open {
                    state.open(path, cx);
                }
                state
            });
            let events_state = state.clone();
            cx.spawn(async move |cx| {
                while let Some(event) = events.recv().await {
                    events_state.update(cx, |state, cx| state.on_event(event, cx));
                }
            })
            .detach();
            let quit_state = state.clone();
            cx.on_app_quit(move |cx| quit_state.read(cx).pause_all())
                .detach();
            let audio = Audio::new(config.audio);
            let timing = config.timing;
            // The bar of a screen is also the title bar. `RootView` moves the window.
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some(words::APP_NAME.into()),
                    appears_transparent: cfg!(target_os = "macos"),
                    traffic_light_position: Some(point(px(LIGHTS.0), px(LIGHTS.1))),
                }),
                app_owns_titlebar_drag: true,
                ..WindowOptions::default()
            };
            gpui_kit::open_window(options, cx, move |window, cx| {
                if let Some(started) = timing {
                    window.on_next_frame(move |_, _| {
                        eprintln!(
                            "jamgoblin: first frame after {} ms",
                            started.elapsed().as_millis()
                        );
                    });
                }
                let light = |state: &gpui_kit::Entity<AppState>, cx: &mut gpui_kit::App| {
                    let light = state.read(cx).settings.light;
                    theme::set_light(light, cx);
                };
                light(&state, cx);
                let watched = state.clone();
                window
                    .observe_window_appearance(move |_, cx| light(&watched, cx))
                    .detach();
                cx.new(|cx| {
                    let mut root = RootView::new(state, audio, cx);
                    root.bindings = Rc::new(bindings::controls);
                    root
                })
            })
            .detach_and_log_err(cx);
        });
}
