# Jam Goblin

Jam Goblin is a free desktop app that helps anyone direct the making of a video game with AI agents: the
code, the art, the music and the game feel. You talk to a studio of agents; they do the work and ask you to
decide what matters.

- Homepage: https://jamgoblin.dev
- Repository: https://github.com/yonson2/jamgoblin
- Design: [docs/designs/jam_goblin.md](docs/designs/jam_goblin.md)

**Status:** Milestone 1. The app will run on seed data only (the fixtures in [fixtures/](fixtures/)). It starts no agents and makes no network calls.

## Requirements

- Rust, the version in [rust-toolchain.toml](rust-toolchain.toml) (rustup installs it)
- [just](https://github.com/casey/just), [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) and
  [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov)
- On Linux, the GPUI build packages:
  `gcc g++ clang libfontconfig-dev libwayland-dev libxkbcommon-x11-dev libx11-xcb-dev libssl-dev libzstd-dev libasound2-dev libvulkan1`,
  and a Vulkan driver to show windows

For art work only:
- Python 3.11 or later with Pillow
- Blender 5.3 or later
- Git LFS
- the `gh` CLI
- the keys `OPENROUTER_API_KEY` and `FAL_KEY` in `.env` (see [.env.example](.env.example))

## Commands

| Command | What it does |
|---|---|
| `just test` | Runs every test |
| `just check` | Format check, clippy with warnings as errors, the tests, and the licence check. Run it before every commit. |
| `just shots` | Builds the app with the GPUI Kit driver and saves screenshots to `shots/<os>/` (macOS and Windows) |
| `just coverage` | Line coverage of `jg-domain` and `jg-store`, 85% minimum |
| `just fixtures` | Regenerates the fixture logs and media (Python 3.11 and Pillow) |
| `just fixtures-check` | Loads every fixture and compares it with its `expect.toml` |

## Licence

Jam Goblin is licensed under GPL-3.0-or-later ([LICENSE](LICENSE)). The games that you make with Jam Goblin
are yours. The GPL does not cover them. Files that Jam Goblin copies into your game come from
[templates/](templates/) and use the MIT-0 licence.
