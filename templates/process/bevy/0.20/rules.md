# Bevy rules

## The same game from the same seed

The replay check plays the game with fixed seeds at 30, 60 and 120 frames per second. All three must end
in the same state, and the state must match `game/replay-hashes.txt`.

- **bevy-1.** Gameplay runs in `FixedUpdate`, in system sets with an explicit order. `Update` only draws. With
  `dev_tools`, two fixed systems that touch the same data in no order stop the game at start.
- **bevy-2.** Every random number of the gameplay comes from a `GameRng` stream (`src/rng.rs`), as `u64`. A new
  purpose gets a new stream.
- **bevy-3.** Float functions come from `bevy::math::ops` (`ops::sin(x)`, not `x.sin()`). Clippy refuses the
  others.
- **bevy-4.** When the order of entities matters, sort them by place (`rng::by_place`), never by entity id.
- **bevy-5.** A state change lands with the next frame, and one frame can hold several fixed steps. What must stop
  at once checks a resource, as `Run::over` does.
- **bevy-6.** `state_hash` covers everything that the gameplay changes. When the rules of the game change on
  purpose, update `replay-hashes.txt` in the same task and say why. When the hashes change and you did not mean
  it, that is a bug: find it.

## The shape of the code

- **bevy-7.** Each module has one `pub(super) fn plugin(app: &mut App)`. Nothing outside reaches into its systems.
- **bevy-8.** Entities and UI are `bsn!` scenes. Widgets are in `src/theme/widget.rs`. Where you use the
  `children![]` macro, write square brackets.
- **bevy-9.** An entity of a screen has `DespawnOnExit<Screen>(..)`.
- **bevy-10.** Gameplay sends sounds and haptics as messages (`Sfx`, `Haptic`). It never touches the audio.
- **bevy-11.** Images, music and sounds load through `load_resource` on the loading screen (`src/asset_tracking.rs`).
  World images load with `Canvas::load`, so the sampling is right.
- **bevy-12.** Gameplay uses world units, never the screen's pixels. `Canvas` converts.
- **bevy-13.** A number in a system is a named constant beside it, with its unit.
- **bevy-14.** A new screen or state gets a scene in `DevScene` (`src/dev_tools.rs`). Without one, nobody can make a
  screenshot of it.
- **bevy-15.** The game also runs in a browser. Do not use threads, files or the system clock from `std`: they fail
  there. Saves go through `src/save.rs`.
