//! Live mode, compiled with the `dev_tools` feature: `GAME_LIVE=<w>x<h>` starts the game with
//! no window, and the program that started it plays the game in steps. A step is one frame of
//! 1/60 s. The game does nothing between two steps, so the same touches always play the same
//! run.
//!
//! The commands come on stdin, one on each line:
//! - `d <x> <y>`, `m <x> <y>`, `u <x> <y>`: the finger goes down, moves, goes up, in pixels of
//!   the picture. It counts in the next step.
//! - `h <x> <y>`: the mouse moves with no button down.
//! - `kd <key>`, `ku <key>`: a key goes down or up, by its name in `KeyCode`: `ArrowLeft`.
//! - `s`: one step. The answer is its picture.
//! - `f <n>`: `n` steps with no picture.
//! - `play`: loads the game and goes to a new run. The run starts with the next step.
//! - `sound on`, `sound off`: whether the player hears the game. It starts silent.
//! - `pause`: the sounds wait for the next step.
//! - `state`: the answer is the state's hash and its summary (`crate::state_hash`).
//!
//! The answers go to stdout, and the log goes to stderr. The numbers are `u32`, little endian.
//! - A picture: `JGF1`, the step, the width, the height, the number of the run (0 before the
//!   first one), the run's own step (0 outside a run), the length of the things, the things,
//!   then the pixels in rows of BGRA. A thing is a line `<name><TAB><x> <y> <w> <h>`: an entity
//!   with a `Name`, and the box around its sprites in the picture (see [`thing_of`]).
//! - A state: `JGS1`, the length of the text, the text.

use std::{
    fmt::Write as _,
    io::{self, BufRead, Write},
    time::{Duration, Instant},
};

use bevy::{
    app::PluginsState,
    camera::{ImageRenderTarget, NormalizedRenderTarget, RenderTarget, visibility::RenderLayers},
    ecs::schedule::SingleThreadedExecutor,
    input::touch::{TouchInput, TouchPhase},
    picking::{
        input::PointerInputSettings,
        pointer::{Location, PointerAction, PointerButton, PointerId, PointerInput},
    },
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        camera::SortedCameras,
        render_asset::RenderAssets,
        render_resource::{
            Buffer, BufferDescriptor, BufferUsages, CommandEncoderDescriptor, MapMode, PollType,
            TexelCopyBufferInfo, TexelCopyBufferLayout, TextureFormat, TextureUsages,
        },
        renderer::{RenderDevice, RenderQueue},
        texture::GpuImage,
    },
    sprite::Anchor,
    time::TimeUpdateStrategy,
    window::{CursorMoved, WindowEvent},
};

use crate::{
    SCREEN, WIDE,
    audio::Silent,
    canvas::{Canvas, ScreenCamera, WorldCamera, ZOOM},
    dev_tools::{key_event, key_named},
    input::Keys,
    platform::SafeArea,
    rng::GameRng,
    save::Save,
    screens::Screen,
};

const STEP: Duration = Duration::from_nanos(1_000_000_000 / 60);
/// The steps on a new screen before `play` leaves it.
const SETTLE_STEPS: u32 = 10;
/// A first load takes seconds, also on a slow computer.
const LONGEST_LOAD: Duration = Duration::from_secs(60);

/// The size of the picture (`GAME_LIVE`).
pub fn size() -> Option<UVec2> {
    let size = std::env::var("GAME_LIVE").ok()?;
    let (w, h) = size.split_once('x')?;
    let size = UVec2::new(w.parse().ok()?, h.parse().ok()?);
    (size.min_element() > 0).then_some(size)
}

/// The picture that the screen camera draws into.
#[derive(Resource)]
struct Live {
    target: ImageRenderTarget,
    size: UVec2,
}

/// The run in play. Each run has its own seed, so it does not depend on what came before.
#[derive(Resource, Default)]
struct LiveRun {
    seed: u64,
    count: u32,
    step: u32,
}

/// In the render world: the step has no picture, so no camera draws.
#[derive(Resource, Default)]
struct NoPicture(bool);

fn draw_nothing(no_picture: Res<NoPicture>, mut cameras: ResMut<SortedCameras>) {
    if no_picture.0 {
        cameras.0.clear();
    }
}

pub(super) fn plugin(app: &mut App) {
    let Some(size) = size() else {
        return;
    };
    let mut image = Image::new_target_texture(size.x, size.y, TextureFormat::Bgra8UnormSrgb, None);
    image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = ImageRenderTarget {
        handle: app.world_mut().resource_mut::<Assets<Image>>().add(image),
        // The UI keeps the logical width of the game's screen at any size.
        scale_factor: size.x as f32 / SCREEN.x as f32,
    };
    let seed = std::env::var("GAME_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1);
    app.insert_resource(Live { target, size })
        .insert_resource(LiveRun { seed, ..default() })
        .insert_resource(Silent)
        // `touch` and `hover` move the pointer. Bevy would put it on a window, and there is none.
        .insert_resource(PointerInputSettings {
            is_touch_enabled: false,
            is_mouse_enabled: false,
        })
        // The stage shows a phone: its round corners cut nothing. A wide screen has none.
        .insert_resource(if WIDE {
            SafeArea::default()
        } else {
            SafeArea {
                top: 28.,
                bottom: 20.,
                ..default()
            }
        })
        .insert_resource(TimeUpdateStrategy::ManualDuration(STEP))
        .add_observer(draw_into_picture)
        .add_systems(OnEnter(Screen::Gameplay), |mut run: ResMut<LiveRun>| {
            run.count += 1;
            run.step = 0;
        })
        .add_systems(Last, count_step)
        .set_runner(play_live);
    for screen in [
        Screen::Loading,
        Screen::Title,
        Screen::Settings,
        Screen::GameOver,
    ] {
        app.add_systems(OnExit(screen), seed_next_run);
    }
}

fn draw_into_picture(add: On<Add<ScreenCamera>>, mut commands: Commands, live: Res<Live>) {
    commands
        .entity(add.entity)
        .insert((RenderTarget::Image(live.target.clone()), IsDefaultUiCamera));
}

/// The fixed clock starts again too: how far it was in its step depends on the time before. A key
/// that is down does not count in the new run: a replay does not have it.
fn seed_next_run(
    run: Res<LiveRun>,
    mut rng: ResMut<GameRng>,
    mut fixed: ResMut<Time<Fixed>>,
    mut keys: ResMut<Keys>,
) {
    *keys = Keys::default();
    *rng = GameRng::new(run.seed.wrapping_add(u64::from(run.count)));
    let left = fixed.overstep();
    fixed.discard_overstep(left);
}

fn count_step(screen: Res<State<Screen>>, mut run: ResMut<LiveRun>) {
    run.step = match screen.get() {
        Screen::Gameplay | Screen::GameOver => run.step + 1,
        _ => 0,
    };
}

/// A finger for the input layer, and a mouse for the UI's buttons.
fn touch(world: &mut World, phase: TouchPhase, at: Vec2, last: &mut Vec2) {
    let target = world.resource::<Live>().target.clone();
    let position = at / target.scale_factor;
    let delta = position - *last;
    *last = position;
    world.write_message(WindowEvent::TouchInput(TouchInput {
        phase,
        position,
        window: Entity::PLACEHOLDER,
        force: None,
        id: 0,
    }));
    let location = Location {
        target: NormalizedRenderTarget::Image(target),
        position,
    };
    let button = match phase {
        TouchPhase::Started => Some(PointerAction::Press(PointerButton::Primary)),
        TouchPhase::Ended => Some(PointerAction::Release(PointerButton::Primary)),
        _ => None,
    };
    for action in [Some(PointerAction::Move { delta }), button]
        .into_iter()
        .flatten()
    {
        world.write_message(PointerInput::new(
            PointerId::Mouse,
            location.clone(),
            action,
        ));
    }
}

/// The mouse with no button down, for a game that aims with it and for the UI.
fn hover(world: &mut World, at: Vec2, last: &mut Vec2) {
    let target = world.resource::<Live>().target.clone();
    let position = at / target.scale_factor;
    let delta = position - *last;
    *last = position;
    world.write_message(WindowEvent::CursorMoved(CursorMoved {
        window: Entity::PLACEHOLDER,
        position,
        delta: Some(delta),
    }));
    let location = Location {
        target: NormalizedRenderTarget::Image(target),
        position,
    };
    world.write_message(PointerInput::new(
        PointerId::Mouse,
        location,
        PointerAction::Move { delta },
    ));
}

/// The entity that names a sprite: the sprite itself, or its nearest parent with a `Name`.
/// So the parts of a thing need no names.
pub(crate) fn thing_of(world: &World, sprite: Entity) -> Option<Entity> {
    let mut entity = sprite;
    while world.get::<Name>(entity).is_none() {
        entity = world.get::<ChildOf>(entity)?.parent();
    }
    Some(entity)
}

/// The things with a sprite, in the order of the world, with their boxes in the picture.
fn things(world: &mut World) -> String {
    let size = world.resource::<Live>().size.as_vec2();
    let fit = world.resource::<Canvas>().fit;
    let pixel = fit.scale * ZOOM;
    let border = ((size - fit.size * fit.scale) / 2.).floor();
    let mut camera = world.query_filtered::<&GlobalTransform, With<WorldCamera>>();
    let Ok(origin) = camera.single(world).map(|at| at.translation().xy()) else {
        return String::new();
    };
    let mut sprites = world.query_filtered::<(
        Entity,
        &GlobalTransform,
        &Sprite,
        Option<&Anchor>,
        &ViewVisibility,
    ), Without<RenderLayers>>();
    let images = world.resource::<Assets<Image>>();
    let mut things: Vec<(Entity, Rect)> = Vec::new();
    for (entity, at, sprite, anchor, seen) in sprites.iter(world) {
        let own = || {
            let rect = sprite.rect.map(|rect| rect.size());
            rect.or_else(|| Some(images.get(&sprite.image)?.size_f32()))
        };
        let Some(own) = sprite.custom_size.or_else(own).filter(|_| seen.get()) else {
            continue;
        };
        let (scale, _, translation) = at.to_scale_rotation_translation();
        let side = own * scale.xy().abs() * pixel;
        let anchor = anchor.copied().unwrap_or_default().as_vec();
        let center = (translation.xy() - origin) * pixel - anchor * side;
        let center = Vec2::new(border.x + center.x, size.y - border.y - center.y);
        let part = Rect::from_center_size(center, side);
        let Some(thing) = thing_of(world, entity) else {
            continue;
        };
        match things.iter_mut().find(|(other, _)| *other == thing) {
            Some((_, whole)) => *whole = whole.union(part),
            None => things.push((thing, part)),
        }
    }
    let mut lines = String::new();
    for (thing, at) in things {
        let name = world.get::<Name>(thing).map_or("", Name::as_str);
        let _ = writeln!(
            lines,
            "{}\t{:.0} {:.0} {:.0} {:.0}",
            name.replace(['\t', '\n'], " "),
            at.min.x,
            at.min.y,
            at.width(),
            at.height()
        );
    }
    lines
}

/// Copies the picture out of the GPU. `None` before the renderer has drawn one.
fn read_picture(
    app: &App,
    live: &Handle<Image>,
    size: UVec2,
    to: &mut Option<Buffer>,
) -> Option<Vec<u8>> {
    let world = app.get_sub_app(RenderApp)?.world();
    let image = world.resource::<RenderAssets<GpuImage>>().get(live)?;
    let device = world.resource::<RenderDevice>();
    let row = size.x * 4;
    let padded = RenderDevice::align_copy_bytes_per_row(row as usize) as u32;
    let buffer = to.get_or_insert_with(|| {
        device.create_buffer(&BufferDescriptor {
            label: Some("live picture"),
            size: u64::from(padded * size.y),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        })
    });
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor::default());
    encoder.copy_texture_to_buffer(
        image.texture.as_image_copy(),
        TexelCopyBufferInfo {
            buffer,
            layout: TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: None,
            },
        },
        image.texture_descriptor.size,
    );
    world.resource::<RenderQueue>().submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(MapMode::Read, |_| {});
    device.poll(PollType::wait_indefinitely()).ok()?;
    let mut pixels = Vec::with_capacity((row * size.y) as usize);
    if let Ok(mapped) = slice.get_mapped_range() {
        for line in mapped.chunks_exact(padded as usize) {
            pixels.extend_from_slice(&line[..row as usize]);
        }
    }
    buffer.unmap();
    Some(pixels)
}

/// Loads the game and sets the state that starts a run. `false`: a file does not load, so the
/// first screen would stay forever.
#[must_use]
fn start_run(app: &mut App) -> bool {
    let start = Instant::now();
    while *app.world().resource::<State<Screen>>().get() == Screen::Loading {
        if start.elapsed() > LONGEST_LOAD {
            error!(
                "GAME_LIVE: the game does not load. Is BEVY_ASSET_ROOT the folder with `assets`?"
            );
            return false;
        }
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    // A screen spawns some steps after its state starts. Left earlier, it would stay.
    for _ in 0..SETTLE_STEPS {
        app.update();
    }
    app.world_mut()
        .resource_mut::<NextState<Screen>>()
        .set(Screen::Gameplay);
    true
}

fn set_sound(world: &mut World, on: bool) {
    if on {
        world.remove_resource::<Silent>();
    } else {
        world.insert_resource(Silent);
    }
    // The audio plugin reads the setting at each change.
    world.resource_mut::<Save>().set_changed();
}

fn pause_sounds(world: &mut World, pause: bool) {
    let mut sinks = world.query::<&AudioSink>();
    for sink in sinks.iter(world) {
        if pause {
            sink.pause();
        } else {
            sink.play();
        }
    }
}

fn play_live(mut app: App) -> AppExit {
    while app.plugins_state() == PluginsState::Adding {
        bevy::tasks::tick_global_task_pools_on_main_thread();
    }
    app.finish();
    app.cleanup();
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .init_resource::<NoPicture>()
            .add_systems(Render, draw_nothing.in_set(RenderSystems::Prepare));
    }
    // A game this small is two times as fast on one thread, and its systems run in one order.
    for (_, schedule) in app.world_mut().resource_mut::<Schedules>().iter_mut() {
        schedule.set_executor(SingleThreadedExecutor::new());
    }
    let live = app.world().resource::<Live>();
    let (target, size) = (live.target.handle.clone(), live.size);
    let mut buffer = None;
    let (mut step, mut last, mut paused) = (0_u32, Vec2::ZERO, false);
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else {
            break;
        };
        let mut words = line.split_whitespace();
        let command = words.next().unwrap_or_default();
        if let "kd" | "ku" = command {
            match words.next().and_then(key_named) {
                Some(key) => {
                    app.world_mut()
                        .write_message(key_event(key, command == "kd"));
                }
                None => warn!("GAME_LIVE: no key in {line:?}"),
            }
            continue;
        }
        let mut number = || {
            words
                .next()
                .and_then(|n| n.parse::<f32>().ok())
                .unwrap_or(0.)
        };
        match command {
            "d" | "m" | "u" => {
                let phase = match command {
                    "d" => TouchPhase::Started,
                    "m" => TouchPhase::Moved,
                    _ => TouchPhase::Ended,
                };
                let at = Vec2::new(number(), number());
                touch(app.world_mut(), phase, at, &mut last);
            }
            "h" => {
                let at = Vec2::new(number(), number());
                hover(app.world_mut(), at, &mut last);
            }
            "s" | "f" => {
                if std::mem::take(&mut paused) {
                    pause_sounds(app.world_mut(), false);
                }
                let steps = if command == "s" { 1 } else { number() as u32 };
                if let Some(render) = app.get_sub_app_mut(RenderApp) {
                    render.insert_resource(NoPicture(command == "f"));
                }
                for _ in 0..steps {
                    app.update();
                    step += 1;
                    if let Some(exit) = app.should_exit() {
                        return exit;
                    }
                }
                if command == "f" {
                    continue;
                }
                let pixels = read_picture(&app, &target, size, &mut buffer)
                    .filter(|pixels| !pixels.is_empty())
                    .unwrap_or_else(|| vec![0; (size.x * size.y * 4) as usize]);
                let things = things(app.world_mut());
                let run = app.world().resource::<LiveRun>();
                let numbers = [step, size.x, size.y, run.count, run.step];
                if answer(b"JGF1", &numbers, &things, &pixels).is_err() {
                    break;
                }
            }
            "play" => {
                if !start_run(&mut app) {
                    return AppExit::error();
                }
            }
            "sound" => set_sound(app.world_mut(), line.ends_with("on")),
            "pause" => {
                paused = true;
                pause_sounds(app.world_mut(), true);
            }
            "state" => {
                let (hash, summary) = crate::state_hash(app.world_mut());
                let text = format!("{hash:016x} {summary}");
                if answer(b"JGS1", &[], &text, &[]).is_err() {
                    break;
                }
            }
            _ => warn!("GAME_LIVE: no command {line:?}"),
        }
    }
    AppExit::Success
}

/// One write under one lock, so a `println!` in the game never lands inside an answer.
fn answer(mark: &[u8; 4], numbers: &[u32], text: &str, pixels: &[u8]) -> io::Result<()> {
    let mut head = mark.to_vec();
    for number in numbers.iter().copied().chain([text.len() as u32]) {
        head.extend_from_slice(&number.to_le_bytes());
    }
    head.extend_from_slice(text.as_bytes());
    let mut out = io::stdout().lock();
    out.write_all(&head)?;
    out.write_all(pixels)?;
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_belongs_to_its_nearest_parent_with_a_name() {
        let mut world = World::new();
        let snail = world.spawn(Name::new("Snail")).id();
        let body = world.spawn(ChildOf(snail)).id();
        let eye = world.spawn(ChildOf(body)).id();
        let hat = world.spawn((Name::new("Hat"), ChildOf(body))).id();
        let stray = world.spawn_empty().id();
        assert_eq!(thing_of(&world, eye), Some(snail));
        assert_eq!(thing_of(&world, hat), Some(hat));
        assert_eq!(thing_of(&world, stray), None);
    }
}
