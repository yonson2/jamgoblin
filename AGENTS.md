# Rules for coding agents

These rules are for agents that work on Jam Goblin itself. The design is in [docs/designs/jam_goblin.md](docs/designs/jam_goblin.md).

## Rules

- Run `just check` before every commit.
- Never commit a key. Keys come from the environment or from `.env`, which git ignores. Never print them.
- UI words come from `words.rs`.
- Take screenshots before and after every UI change (`just shots`).
- Nothing in the app jumps. What comes, goes or changes its place moves with `crates/jg-app/src/views/kit/motion.rs`, and the bar always says who works and what waits for the director. Look at the films (`look -- film-idea`) after a change.
- Art is made only with `tools/art/`, and each file keeps its sidecar.

## Ownership

Any agent can work on any part: art, 3D, animation, UI, app, service and tests (owner, 2026-12-22). Another agent can work in the same folder at the same time, so commit only the files that you changed.

Keep one source of truth for task status in the app model.

## Crates

| Crate | Kind | Job |
| :--- | :--- | :--- |
| `jg-domain` | library | The project format and the event log. Types, parse, write, rules. No I/O. |
| `jg-store` | library | Reads a project folder into a `ProjectSnapshot`. Reads and appends logs. |
| `jg-protocol` | library | Messages between the app and the service. Uses only `jg-domain` types. |
| `jg-service` | binary `jamgoblind` | Opens projects, watches files, records runs, serves the protocol. |
| `jg-drivers` | library | Runs the agent CLIs (Claude Code, Codex) in the run sandbox and turns their output into events. |
| `jg-engine-bevy` | library | The Bevy engine: makes a game from `templates/bevy-2d`, checks it, replays it, takes a screenshot, exports it for the web. Every cargo command runs in the run sandbox. |
| `jg-app` | binary `jamgoblin` | The GPUI desktop app. Talks only to the service, and plays the game on the stage (`jg-stage`). |
| `jg-stage` | library | The stage: starts a game with no window in the run sandbox, asks it for steps and pictures, records takes and plays them again. No GPUI. `jg-fake-game` is a game for its tests. |
| `jg-mcp` | binary `jamgoblin-mcp` | Gives an agent CLI the `jg` tools over stdio (MCP). Forwards each call to the socket of its run. |
| `jg-shots` | binary | Screenshot runner. Drives the debug app and writes `shots/<os>/`. |
| `jg-sandbox` | library | The run sandbox: Seatbelt on macOS, bubblewrap on Linux, a job object on Windows. The only crate with `unsafe`: each block has `#[allow(unsafe_code)]` and a `SAFETY` comment. |

Dependency rule: only `jg-service` depends on `jg-store`. Tests may use it as a dev-dependency. So `jg-app` has no code to read project files, and only the service writes them.

Each step adds to `[workspace.dependencies]` only the crates it uses. Cargo warns about unused entries.

## Commands

| Command | What it does |
| :--- | :--- |
| `just dev [args]` | Builds the app, the service and `jamgoblin-mcp`, then starts the app. With `JAMGOBLIN_HOME=<empty folder>` it is a first start |
| `just test` | `cargo test --workspace` |
| `just check` | fmt check, clippy with `-D warnings`, tests, `cargo deny check licenses` |
| `just shots [fixture]` | Builds `jg-app` with the `driver` feature and `jg-service`, then runs `jg-shots`: every screen of every fixture (or one; `first-run` is the app with no game) to `shots/<os>/<fixture>/<screen>.png` |
| `just shots-compare [fixture]` | As `shots`, then writes `shots/<os>/changed.txt`: screens new or changed against `shots-baseline/macos/` (more than 0.1% of pixels off by more than 8). CI macOS only |
| `just shots-accept <run-id>` | Downloads the `shots-macos` artifact of a CI run and copies it over `shots-baseline/macos/`. Only after the owner approves the screens |
| `just template <work>` | Installs the real toolchain in `<work>/home`, makes a game, builds it for the web, then runs the engine check, replay and screenshot (`JG_NO_GPU=1` skips the screenshot), and plays one take two times on the stage. Minutes, the network and about 10 GB. CI: `template.yml` |
| `just web-check <folder> <picture>` | Opens the web build of a new game in headless Chrome (`CHROME=<program>`), presses Play, and fails when the browser does not draw the world. CI: `template.yml` |
| `cargo test -p jg-app --test look` | Draws the small elements (`crates/jg-app/src/views/kit/`) the crew, and each screen in each state with no window, by day and night, to `target/tmp/look-*.png`. With `JG_GAME=<program>` a real game plays there (`game-*.png`), and with `JG_WIDE_GAME=<program>` a wide one (`wide-*.png`). `-- <word>` draws only the pictures with that word in the name. `-- film-idea` and `-- film-screens` draw how the app moves, one small picture every 64 ms, to `target/tmp/film-*.png`. Not on Windows |
| `just probe claude`, `just probe codex <data>/codex` | The sandbox probes with a real agent CLI. Needs a login, and uses the subscription for one short turn |
| `just coverage` | `cargo llvm-cov --fail-under-lines 85 -p jg-domain -p jg-store` |
| `just fixtures` | Runs `tools/fixtures/make_logs.py` and `make_media.py` for every fixture |
| `just fixtures-check` | `cargo test -p jg-store --test fixtures` |

App (`jamgoblin [--open <path>] [--socket <name>]`) environment, read once in `main`:
- `JAMGOBLIN_AUDIO=none` starts the app without an audio device.
- `JAMGOBLIN_HOME`: as for the service. The app keeps `<config>/settings.toml` there.
- `JAMGOBLIN_PIN_CLOCK_MS=<ms>` pins the animation clock and shows times in UTC.
- `JAMGOBLIN_TIMING=1` prints the time to the first frame on stderr.

The app starts `jamgoblind` from its own folder when no service answers, so build both (`just shots` does). The service starts `jamgoblin-mcp` from its own folder too: without it (`cargo build -p jg-mcp`) an agent has no `jg` tools.

## Service

- `jamgoblind [--socket <name>] [--replay <speed>]`. With `--replay`, every opened project plays its logs again (demo mode), and the watcher is off.
- Environment, read once in `main`:
  - `JAMGOBLIN_HOME`: puts every folder (`run`, `config`, `logs`, `data`, `versions`) inside this folder. Tests use a temporary one.
  - `JAMGOBLIN_CLAUDE_PATH`: the `claude` program file, or `none`. Tests use `fixtures/_bin/claude` (`claude.cmd` on Windows).
  - `JAMGOBLIN_CODEX_PATH`: the `codex` program file, or `none`. Tests use `fixtures/_bin/codex` (`codex.cmd` on Windows).
  - `JAMGOBLIN_IDLE_EXIT_SECS`: idle exit after this many seconds with no client (default 60).
  - `JAMGOBLIN_RUSTUP_INIT`: a `rustup-init` program that the toolchain install runs instead of the download. Tests use a fake one.
- Logs go to `<logs>/jamgoblind.log`, never to stdout.
- Socket: a Unix socket in a 0700 folder, or on Windows a named pipe whose SDDL `D:P(A;;GA;;;OW)` lets only its owner open it.
- If another service answers on the socket, a new one exits with code 0.
- Toolchain (`toolchain.rs`): Jam Goblin's own Rust is in `<data>/toolchain/rustup` and `<data>/toolchain/cargo` (`RUSTUP_HOME`, `CARGO_HOME`), never in the user's `~/.rustup` or `~/.cargo`. Build folders go in `<data>/builds/`. Every Rust command clears the user's `RUSTUP_*`, `CARGO*` and `RUSTC*` variables. Downloads use the system's `curl` (or `wget`), and the service checks the pinned SHA-256. The service checks the toolchain at start and on `CheckToolchain`, and pushes `Toolchain` to every client.
- Ideas: `StartIdea` makes a draft in `<data>/drafts/<id>/` (a project with no Git and no game, and only the tool `describe_game`). Pec writes the game card (`.jamgoblin/game-card.toml`, `jg-domain/src/card.rs`), and `ChangeCard` changes one line with no agent. The director also chooses where people play the game (`targets` in `jamgoblin.toml`, `ChangeTargets`), and no agent ever does. `MakeGame` makes the game, takes the chat with it and tells Pec "Make it". One idea gives one game, never a choice of games. The app opens the draft as its project (`AppState::has_idea`).
- Games: `new_game.rs` makes one from `templates/`, `builds.rs` builds `main` for the web. Opening a project never starts a build, because a build runs the project's own code. In `<data>`: `worktrees/<id>/`, `builds/<id>/`, `exports/<id>/web/<commit>/` (the last two stay) and `locks/<id>.lock` (one service per project).
- Stage (`plays.rs`, `jg-stage`, `templates/bevy-2d/game/src/live.rs`): the app, not the service, runs the game: `GAME_LIVE=<w>x<h>` gives no window, commands on stdin and pictures on stdout. The game moves only when a step is asked, so the same take always ends in the same state. `<data>/plays/<id>/<game tree>/` holds the program and assets of the last 5 versions. `Play` asks for the one of `main`; a missing one is built in the worker's work folder between two runs. In the app, `models/stage.rs` holds the game and `views/stage.rs` shows it. Only a click on Play starts a game, and it pauses when nobody sees it.
- Shape (`Shape` in `jg-domain/src/project.rs`): the places give a new game its shape, and it never changes after that. Upright is 390x844. Wide (a computer and no phone) is 1280x720, and the stage gives it keys and the mouse too (`StageModel::key`). `scaffold` puts the shape into `SCREEN` and picks `replay-hashes.txt` or `replay-hashes-wide.txt`: after a change of the demo or of the replay script, both need new hashes.
- Notes (`notes.rs`): the director stops the game (key N), points at a thing and writes. The app sends the message with the point, the picture and the take (`NewNote`). The chat log holds the point; `.jamgoblin/chat/notes/<id>/` holds `picture.png` and `take.json`, and never goes to git. A task can have the `note` that it answers and the `thing` that it changes. Things are the entities of the game world with a `Name` and a sprite. A part with no name belongs to its nearest parent with one, and the replay of the check fails when a sprite has no name above it either.
- Versions (`versions.rs`, `jg-domain/src/version.rs`): each landing that changes the files of the game writes `.jamgoblin/versions/<number>.toml` (`new`, `kept` or `left`), and its picture beside it (not in git). `KeepVersion` and `GoToVersion` are the director's. Going back or forward is a new commit on `main` with the game's files of that version, so no history is lost. In the app, `models/compare.rs` plays two versions with the same touches.
- Questions (`decision.rs`): an option can have a `choice`, the value of `GAME_CHOICE` that makes the game play this way. `after` is the task that puts the ways in the game: the director is not asked before it is done. In the app, a click on an answer plays it, and "Use this one" sends `Decide`. A take of a way is not kept.
- Behind the scenes (`views/goblins.rs`, `models/log.rs`): the Goblins screen shows every job and its whole log, with `ReadLog` and then the live lines. `tool_call` and `tool_result` have a `detail` with the whole command and answer, without secrets and cut at 6000 characters.
- Awake (`awake.rs`): while a goblin works, a Mac on its charger does not sleep. Not on the battery.
- Stuck work: `ResumeRun` tries again, `LeaveOut` closes the task without its work. `Rest` stops the goblins of every game until the director lets them work again (`<data>/rest`).
- Format (`jg-domain/src/migrate.rs`): one number, `SCHEMA_VERSION`, for every file of a game and for the lines of its logs. **Each** change of a file, also a new optional field, needs a new number, a step, and the game of the new version in `fixtures/_formats/`. `crates/jg-store/tests/formats.rs` fails without them. Never change a stored game. An older game is read in the new format at once, and its files move in one commit when it opens.
- Usage rights (`rights.rs`): `AnswerRights` is the director's own answer about a file that nobody knows the rights of. It never changes the terms of a provider.
- Files in `templates/` are MIT-0, with no GPL header. `jg-engine-bevy` embeds them.
- Git (`git.rs`): every command has `--git-dir` and `--work-tree`, hooks and fsmonitor off, no system config, no inherited `GIT_*` variables, and the director as author and committer.
- At start, right after the bind and before the first accept, the service writes a random director token to `<runtime>/director-<hash of the socket name>.token` (0600). At exit it deletes the file only if the file still holds its own token. `Hello` must carry the token, or the service closes the connection. The app reads it on each connect, and tries again when a service closes without a reply.
- Agents (`agent_socket.rs`, `tools.rs`): each run has its own socket and random session token, and that socket takes only the `jg` tools. The run sandbox denies the service's socket. `jamgoblin-mcp` reads `JAMGOBLIN_SESSION_SOCKET` and `JAMGOBLIN_SESSION_TOKEN`, which the driver sets.
- Agent tool (`agents.rs`): the director's choice is in `<data>/agent-tool`, and nothing changes the vendor without it. Codex has its own `CODEX_HOME` in `<data>/codex`, with its own login (`LogIn`). `crates/jg-drivers/src/codex.toml` is its settings file.
- Producer (`producer.rs`): `SendChat` and `Decide` start a producer turn on the user's own agent CLI. Tests use the fake CLI, which prints a recorded turn (`fixtures/_transcripts/`).
- Workers (`scheduler.rs`, `worker.rs`, `runs.rs`, `merge.rs`): one run at a time per game. The scheduler keeps no state: what a run does next comes from its log. The service checks the work, merges it into `main` and builds the game. In `<data>`: `worktrees/<id>/worker/`, `builds/<id>/worker/` and `games/<id>` (agents may work on this game here). `tests/protocol/worker.rs` runs whole worker runs with a fake CLI and a fake Rust.
- Second opinion (`worker/review.rs`, `jg-domain/src/review.rs`): after the check of a planned task that changes code, a reviewer reads the work and plays the game, in the same work folder, which is read-only for it. The worker repairs each `must` one time; Pec reads each `could` in the brief. It never blocks: a failure or 10 minutes gives `unfinished`. A task from a note gets none (`needs_review`). The record is `.jamgoblin/reviews/<task>/<number>-second-opinion.md`, and the reviewer has its own log. `tools/review-trial/` tries the role on planted faults: do it again after a change of `roles/reviewer.md`.
- Presence (`lifecycle.rs`): new runs start only while an app is connected. `PauseAll` pauses the runs, and the service then exits. A release build of the app starts the service from `<versions>/<build>/`; a debug build starts it from its own folder.
- Frames are a 4-byte little-endian length, then JSON (`jg_protocol::frame`).

## GPUI source

- `gpui-kit = "=1.0.0"` from crates.io (Apache-2.0). Its default features use `gpui 0.3.0` from crates.io (`registry+https://github.com/rust-lang/crates.io-index` in `Cargo.lock`), not a Zed git revision.
- `gpui_kit::*` re-exports all of `gpui`. The components are under `gpui_kit::component` and come from `gpui-component 1.0.0` and `gpui-base 1.0.0`, re-exported by GPUI Kit.

## GPUI Kit signatures (checked in step 1)

- Start: `gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(|cx| { gpui_kit::init(cx); ... })`.
- Window: `gpui_kit::open_window(WindowOptions, cx, |window, cx| cx.new(..))` returns `Task<Result<(AnyWindowHandle, Entity<V>)>>`. `.detach_and_log_err(cx)` needs `gpui_kit::TaskExt` in scope.
- Label: `gpui_kit::component::label::Label::new(text)`.
- Streaming Markdown: `TextView::markdown(id, text)`. Add text with `set_text` or `push_str`. `stream_fade(bool)` fades in new text.
- Theme (`gpui_kit::component::theme`): `ThemeRegistry::global_mut(cx).load_themes_from_str(json)` loads a theme set (JSON, schema in `gpui-component/src/theme/schema.rs`). `Theme::global_mut(cx).apply_config(&config)` applies one. `Theme::change(mode, window, cx)` switches light and dark. Read tokens with `Theme::global(cx)`.
- Images: `img(source)` takes any `Into<ImageSource>`. For embedded or in-memory bytes, use `Arc::new(Image::from_bytes(ImageFormat::Png, bytes))`. An `ImageSource::Image` is decoded once and cached. Keep decoded frames with `image_cache(retain_all(id))` on a parent element. Free one with `cx.drop_image(image, Some(window))`.
- Headless UI tests: `#[gpui_kit::test]` with the dev-dependency feature `test-support`, and `gpui_kit::test::TestWindowExt` (`find`, `try_find`, `click`, `hover`, `press`, `input`). With `test-support`, `gpui_kit::*` also exports GPUI's `test` macro, so test modules import Kit types by name, not with a glob.

## GPUI Kit driver

- Feature `driver = ["gpui-kit/driver"]` in `jg-app`. It works in debug builds only.
- Environment: `GPUI_KIT_DRIVER=stdin` (or `socket:<path>`, Unix only), `GPUI_KIT_DRIVER_SIZE=WxH`, `GPUI_KIT_DRIVER_FOREGROUND=1`.
- Protocol: one command per line on stdin. Each command gets one JSON line on stdout, `{"ok":true,...}` or an error. Skip stdout lines that do not start with `{`.
- Commands: `windows`, `target`, `find`, `move`, `click`, `down`, `up`, `drag`, `scroll`, `key`, `type`, `wait <ms>`, `frame [n]`, `screenshot <file.png>`, `record start|stop`, `resize`, `appearance light|dark`, `foreground on|off`, `quit`.
- Selectors: `id:`, `label:`, `role:`, with `within=` and `nth=`.
- There is no "wait for idle" command. Use `frame N`.
- Inside quotes, a backslash escapes the next character.
- `jg-shots` uses the stdin transport, because the socket transport is Unix only.
- `screenshot` calls `render_to_image` on the real window. GPUI 0.3 implements it on macOS (Metal) and Windows (D3D11), not on Linux X11 or Wayland windows. So CI takes shots on macOS and Windows only. On Linux the driver answers `render_to_image not implemented for this platform`.
- The CI runners limit the window to their screen: a 1200x800 request gives 1024x720 on Windows and 1024x653 on macOS. So `jg-shots` uses 1000x640 everywhere, and local and CI shots have the same size.
- Headless test windows (`#[gpui_kit::test]`, `current_headless_renderer`) render to images on macOS (Metal) and Linux (wgpu), not on Windows.

## Linux

Packages (Ubuntu 24.04):

```
gcc g++ clang libfontconfig-dev libwayland-dev libwebkit2gtk-4.1-dev libxkbcommon-x11-dev libx11-xcb-dev libssl-dev libzstd-dev libasound2-dev libudev-dev vulkan-validationlayers libvulkan1 bubblewrap
```

Ubuntu 24.04 AppArmor blocks bubblewrap for normal users. CI turns that off with `sysctl kernel.apparmor_restrict_unprivileged_userns=0`. With `JG_SANDBOX_REQUIRED=1` (set in CI), the `jg-sandbox` probe test fails when the sandbox does not work. Without it, the test is skipped.

CI adds `mesa-vulkan-drivers` and `xvfb`, runs under `xvfb-run -a`, and uses lavapipe with `VK_DRIVER_FILES=/usr/share/vulkan/icd.d/lvp_icd.json`.
