mod asset_tracking;
mod audio;
mod canvas;
mod demo;
#[cfg(feature = "dev_tools")]
mod dev_tools;
mod haptics;
mod input;
#[cfg(target_os = "ios")]
mod ios_scene;
#[cfg(feature = "dev_tools")]
mod live;
mod platform;
mod rng;
mod save;
mod screens;
mod share;
mod strings;
mod theme;

use bevy::{ecs::schedule::ScheduleLabel, prelude::*, window::WindowResolution};

// `dev_tools.rs` and `live.rs` read the state of the game here.
#[cfg(feature = "dev_tools")]
use demo::state_hash;
use screens::Pause;

/// The screen that the game is made for, in logical pixels: the desktop window has this size. It is a
/// phone in portrait, or a wide screen of a computer.
const SCREEN: UVec2 = UVec2::new(390, 844);
/// The game is wider than it is high, and people play it with keys and the mouse.
const WIDE: bool = SCREEN.x > SCREEN.y;

/// The game app, shared by the desktop binary and the mobile library.
pub fn app() -> App {
    let mut app = App::new();
    let plugins = DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: strings::strings().game_name.into(),
            resolution: WindowResolution::new(SCREEN.x, SCREEN.y),
            // In a browser the game draws into the page's canvas (`web/index.html`).
            #[cfg(target_arch = "wasm32")]
            canvas: Some("#game".into()),
            #[cfg(target_arch = "wasm32")]
            fit_canvas_to_parent: true,
            // A sized window on iOS draws a surface larger than the screen.
            #[cfg(target_os = "ios")]
            mode: bevy::window::WindowMode::BorderlessFullscreen(MonitorSelection::Primary),
            // Swipes in from the screen edges reach the game first.
            #[cfg(target_os = "ios")]
            preferred_screen_edges_deferring_system_gestures: bevy::window::ScreenEdge::All,
            #[cfg(target_os = "ios")]
            prefers_status_bar_hidden: true,
            #[cfg(target_os = "ios")]
            prefers_home_indicator_hidden: true,
            ..default()
        }),
        ..default()
    });
    // A web server answers each missing `.meta` file with an error.
    #[cfg(target_arch = "wasm32")]
    let plugins = plugins.set(AssetPlugin {
        meta_check: bevy::asset::AssetMetaCheck::Never,
        ..default()
    });
    // The Android emulator's Vulkan driver crashes on debug object names.
    #[cfg(target_os = "android")]
    let plugins = {
        use bevy::render::settings::{InstanceFlags, WgpuSettings};
        let mut wgpu = WgpuSettings::default();
        wgpu.instance_flags.remove(InstanceFlags::DEBUG);
        plugins.set(bevy::render::RenderPlugin {
            render_creation: wgpu.into(),
            ..default()
        })
    };
    // winit's iOS event loop warns about three times a frame, also in release builds.
    #[cfg(target_os = "ios")]
    let plugins = plugins.set(bevy::log::LogPlugin {
        filter: format!(
            "{},winit::platform_impl::ios::app_state=error",
            bevy::log::DEFAULT_FILTER
        ),
        ..default()
    });
    // A shot run draws into an image and opens no window; a replay run draws nothing, so
    // it needs no GPU and CI runs it.
    #[cfg(feature = "dev_tools")]
    let plugins = if dev_tools::is_replay_run() {
        plugins
            .disable::<bevy::winit::WinitPlugin>()
            .set(bevy::render::RenderPlugin {
                render_creation: bevy::render::settings::WgpuSettings {
                    backends: None,
                    ..default()
                }
                .into(),
                ..default()
            })
    } else if dev_tools::is_shot_run() {
        plugins.disable::<bevy::winit::WinitPlugin>()
    } else if live::size().is_some() {
        // With pipelined rendering, a step's picture would come one step later.
        plugins
            .disable::<bevy::winit::WinitPlugin>()
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>()
    } else {
        plugins
    };
    app.add_plugins(plugins);
    app.insert_resource(ClearColor(theme::palette::BACKGROUND));
    for schedule in [Update.intern(), FixedUpdate.intern()] {
        app.configure_sets(
            schedule,
            (
                AppSystems::TickTimers,
                AppSystems::RecordInput,
                AppSystems::Update,
            )
                .chain(),
        );
        app.configure_sets(schedule, PausableSystems.run_if(in_state(Pause::Running)));
    }
    app.add_plugins((
        asset_tracking::plugin,
        audio::plugin,
        canvas::plugin,
        demo::plugin,
        haptics::plugin,
        input::plugin,
        platform::plugin,
        rng::plugin,
        save::plugin,
        share::plugin,
        theme::plugin,
        screens::plugin,
    ));
    #[cfg(target_os = "ios")]
    app.add_plugins(ios_scene::plugin);
    #[cfg(feature = "dev_tools")]
    app.add_plugins((dev_tools::plugin, live::plugin));
    app
}

/// The order of the app's systems in `Update` and in `FixedUpdate`: timers tick, then input
/// is read, then the rest reacts to it in the same step. Gameplay runs in `FixedUpdate`;
/// `Update` keeps what only draws.
#[derive(SystemSet, Debug, Clone, Copy, Eq, PartialEq, Hash)]
enum AppSystems {
    TickTimers,
    RecordInput,
    Update,
}

/// Gameplay systems: they run only while a run plays (`Pause::Running`), so they stop while
/// paused and outside `Screen::Gameplay`.
#[derive(SystemSet, Debug, Clone, Copy, Eq, PartialEq, Hash)]
struct PausableSystems;
