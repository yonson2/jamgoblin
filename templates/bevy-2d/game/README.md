# The game

A 2D game in Rust and [Bevy](https://bevy.org) 0.20. `src/demo/` holds the demo that the game
starts from.

| To | Run in this folder |
|---|---|
| play on the desktop | `cargo run --features dev_tools` |
| test | `cargo test` |
| build for the web | `cargo build --release --target wasm32-unknown-unknown --features web`, then `wasm-bindgen --target web` |

Jam Goblin runs these for you, with its own Rust. To run them by hand, install Rust from
[rustup.rs](https://rustup.rs).

- `Cargo.toml` holds the game's name and id, under `[package.metadata.app]`.
- `replay-hashes.txt` pins the replay check: the same seed must play the same game at every
  frame rate. A change to the rules changes these hashes.
- `src/dev_tools.rs` lists the variables that make a screenshot or start a scene.
- `web/index.html` is the page of the web build.
