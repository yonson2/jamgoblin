# Jam Goblin

Jam Goblin is a free desktop app that helps anyone direct the making of a video game with AI agents: the
code, the art, the music and the game feel. You play the game while a crew of agents makes it, point at
what you want to change, and decide what matters.

- Homepage: https://jamgoblin.dev
- Repository: https://github.com/yonson2/jamgoblin
- Design: [docs/designs/jam_goblin.md](docs/designs/jam_goblin.md)

**Status:** Milestone 2, not ready for other people yet. From one idea, the app makes a 2D game with the agent
tool that you already pay for (Claude Code or Codex). You play each version in the app or in the browser. There
is no installer. Build it from the source.

## Make a game

1. Install [Claude Code](https://docs.claude.com/en/docs/claude-code/setup) and log in, or install
   [Codex](https://developers.openai.com/codex/cli). You log in to Codex again inside the app, in Settings.
2. Run `just dev`.
3. When the app asks, let it install the game tools (Rust, about 1 GB, in Jam Goblin's own folder).
4. Write one idea, read what Pec understood, and click "Make it". The first version takes some minutes.

The agents work in a sandbox on macOS and Linux. **On Windows there is no sandbox yet.**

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
| `just dev` | Builds the app, the service and the agent tools, then starts the app |
| `just probe claude` | Checks the sandbox with the real agent tool. It uses your subscription for one short turn. |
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
