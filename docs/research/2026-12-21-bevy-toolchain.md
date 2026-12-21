# Bevy toolchain and template research (2026-12-21)

Research for the Milestone 2 plan ([m2_plan.md](../designs/m2_plan.md)) after the engine decision (Rust and Bevy, owner, 2026-12-21). Part A is a read-only survey of the owner's template. Part B is the toolchain research by a research agent, with sources. These are working notes. [V] means checked in a primary source on 2026-12-21; [U] means not verified.

## Part A. The owner's template (`yonson2/bevy_new_mobile_game_2d`, v2026.12.5, commit cfefd43)

- **Crate:** root crate `game` (edition 2024). `[package.metadata.app] name, id` feed `build.rs`, the justfile, Gradle and Xcode. Workspace member `mobile/` (Android cdylib). Bevy 0.20.1, `default-features = false`, features `2d, ui, audio, libm`. Features `dev_tools`, `dev = [dev_tools, bevy/dynamic_linking]`. Profiles `dev`, `ci`, `release` (thin LTO). No `rust-toolchain.toml`. `clippy.toml` bans `f32` transcendental methods and some `fastrand` calls.
- **Check (`just check`):** `cargo fmt --check`; `tools/check-repo.sh` (issues, ledger, doc limits); clippy with and without `dev_tools`, `-D warnings`; `cargo test`; `tools/replay.sh`. Tests use `MinimalPlugins` with injected window events and manual time: no GPU, no window. CI: Ubuntu only, `--locked --profile ci`.
- **Screenshot:** `--features dev_tools` with `GAME_SHOT=<png>` and `GAME_SHOT_SCENE`: WinitPlugin off, the camera renders to an offscreen image (default 1080x2400), then `Screenshot` saves it and the app exits. It needs a real GPU through wgpu. The template's docs say the Claude Code and Codex sandboxes hide the GPU. CI takes no shots.
- **Replay:** a scripted list of touches in `replay_script()` (`src/dev_tools.rs`), injected in `FixedFirst`. After 1500 fixed steps the game logs `GAME_STATE step 1500: <hash>` and exits. No renderer (`WgpuSettings { backends: None }`), so no GPU. `tools/replay.sh` runs seeds 1 to 3 at 30, 60 and 120 fps, compares the frame rates, and compares the hashes with `tools/replay-hashes.txt`. `state_hash` uses `std::hash::DefaultHasher`, whose algorithm may change between Rust releases. The game's own exit code is hidden by the script.
- **Web export:** none. No bundler, no `index.html`, no `webgl2` feature, no wasm branch in `save.rs`. Not verified: entropy for `fastrand` on wasm.
- **Phones:** iOS: a committed Xcode project; a build phase runs `build_rust_deps.sh`, which forces `CARGO_TARGET_DIR=$ROOT/target`. Identity and team come from the justfile. Android: Gradle 9.9.4, AGP 9.5.3, SDK 36, minSdk 31, NDK 26.1, Java 17, `cargo ndk -t arm64-v8a`. The release key comes from environment variables. Simulator and emulator recipes exist; agents never use the owner's phone.
- **Desktop export:** none (`cargo run` only).
- **Process (generic, replaced by Jam Goblin):** `AGENTS.md` (11 rules), `docs/fresh-read.md`, `docs/assets.md`, `issues/` (`open/`, `active/`, `done/`), `tracker/` (Astro), `tools/` (Python: issues, ledger, image, PixelLab, ElevenLabs, review pages).
- **Moving the crate into `game/`:** paths inside the crate stay correct if `assets/` and `mobile/` move with it. The tools assume `ROOT = tools/..`, so they do not move. Every game's binary is `game`. CI workflows must stay at the repository root.
- **Needs a person:** the gates and owner-run issues, review pages, keys (`OPENROUTER_API_KEY`, `PIXELLAB_TOKEN`, `ELEVENLABS_TOKEN`), iOS team and device, the Android upload key, simulator and emulator set-up, and the GPU for shots.

## Part B. Toolchain research


Legend: [V] = I checked it in a primary source today. [U] = not verified, or my inference.

---

### B1. Bevy releases, cadence, and migration guides

#### Latest release
- [V] **Bevy 0.20.1** is the latest release. It went to crates.io on 2026-10-28 (GitHub release v0.20.1 is dated 2026-10-28). Bevy 0.20.0 came out on 2026-10-08.
  - https://crates.io/api/v1/crates/bevy (versions list)
  - https://bevy.org/news/bevy-0-20/ (posted 2026-10-08)
  - https://github.com/bevyengine/bevy/releases
- [V] The crates.io `rust-version` for bevy 0.20.x is **1.97.1**. The Bevy main branch Cargo.toml has `rust-version = "1.100.0"`. The Bevy setup page says the MSRV is "the latest stable release". https://bevy.org/learn/quick-start/getting-started/setup/
- [V] Current stable Rust is **1.100.1** (rustc build 2026-11-25, channel manifest dated 2026-11-27). https://static.rust-lang.org/dist/channel-rust-stable.toml
- [V] A 0.20.2 milestone is open (8 closed, 2 open). https://github.com/bevyengine/bevy/milestones

#### Releases in 2025 and 2026 (dates from bevy.org/news and crates.io) [V]
| Version | RC1 | Release |
|---|---|---|
| 0.16 | | 2025-04-24 |
| 0.17 | | 2025-09-30 |
| 0.18 | 2025-12-17 | 2026-01-13 (0.18.1: 2026-03-04) |
| 0.19 | 2026-05-13 | 2026-06-19 (0.19.1: 2026-08-13) |
| 0.20 | 2026-09-15 | 2026-10-08 (0.20.1: 2026-10-28) |

- In 2026 there were **3 minor (breaking) releases**: January, June, and October. The gaps were about 5 months and about 3.6 months.
- [V] The official policy is a ~3-month dev cycle plus a rolling RC process: weekly RCs, and the release about 3-5 weeks after rc.1. https://bevy.org/learn/contribute/project-information/release-process/
- The cycles are really 3.5 to 5 months long.

#### Next release
- [V] The **0.21** milestone is open (58 closed, 31 open issues, no due date). No 0.21 RC is on crates.io today.
- [U] **0.21 is expected in about Feb-Mar 2027.** This is an inference from the cadence and the absence of an RC. RC1 would come 3-5 weeks before the release. 0.21 will probably need Rust >= 1.100, because main has `rust-version = 1.100.0`.
- [V] 0.20 "What's next" lists: `.bsn` asset files, assets as entities, a remote inspector, more powerful required components, mutually exclusive components, and HDR output. https://bevy.org/news/bevy-0-20/

#### Migration guides
- [V] Web URL pattern: `https://bevy.org/learn/migration-guides/<A>-<B>-to-<C>-<D>/`. Example: https://bevy.org/learn/migration-guides/0-19-to-0-20/ (bevyengine.org now 301-redirects to bevy.org).
- [V] Machine-readable Markdown is in the **bevy-website** repo: `content/learn/migration-guides/<A>.<B>-to-<C>.<D>.md`. It covers every pair from 0.4-to-0.5 up to 0.19-to-0.20.
  - Raw URL: https://raw.githubusercontent.com/bevyengine/bevy-website/main/content/learn/migration-guides/0.19-to-0.20.md (HTTP 200)
  - Format: Zola Markdown with TOML front matter (`+++ title = "0.19 to 0.20" ... +++`), a summary list of the top changes, then one `### <title>` section per change. Each section has a `{{ heading_metadata(prs=[25318]) }}` shortcode, then before/after Rust code blocks.
  - 0.19-to-0.20.md is about 80 KB with 75 `###` sections. 0.18-to-0.19.md is about 93 KB.
  - The shortcodes are easy to remove. An agent can grep by type or function name.
- [V] Drafts for the **next** release are in the bevy repo, `_release-content/migration-guides/*.md`: 84 files today, one per breaking PR. They have YAML front matter (`title`, `pull_requests: [...]`). The folder was renamed from `release-content/` to `_release-content/`. At release time `tools/export-content` merges them into the website. https://github.com/bevyengine/bevy/tree/main/_release-content
  - So Jam Goblin can read upcoming breaking changes before a release.
- [V] bevy.org has no `llms.txt` (404).

---

### B2. rustup unattended install

#### Versions
- [V] rustup stable is **1.29.4** (the tag commit is dated 2026-12-15). https://static.rust-lang.org/rustup/release-stable.toml

#### rustup-init flags
Source: https://github.com/rust-lang/rustup/blob/main/src/cli/setup_mode.rs [V]
```
-v/--verbose  -q/--quiet  -y/--yes (no prompt)
--default-host <tuple>
--default-toolchain <stable|nightly|1.100.1|none>
--profile <minimal|default|complete>
-c/--component a,b   (comma list)
-t/--target a,b      (comma list)
--no-update-default-toolchain
--no-modify-path
```
- The flags are the same on Windows (`rustup-init.exe`) and Unix.

#### Unix (macOS and Linux)
Example. Pin the toolchain, and pass the targets at install time:
```sh
export RUSTUP_HOME="$JG_DATA/rustup" CARGO_HOME="$JG_DATA/cargo"
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- \
  -y --no-modify-path --profile minimal --default-toolchain 1.100.1 \
  -t wasm32-unknown-unknown,aarch64-apple-ios,aarch64-apple-ios-sim,aarch64-linux-android
```
- [V] `rustup-init.sh` fails without a TTY unless you pass `-y` ("Unable to run interactively. Run with -y...").
- [V] The script **does not verify a checksum** of the rustup-init binary that it downloads. It only uses `curl --proto '=https' --tlsv1.2`.
  - Better: download the binary directly and check it against the `.sha256` file:
    - `https://static.rust-lang.org/rustup/dist/<host-tuple>/rustup-init[.exe]`
    - `...rustup-init.sha256`
  - Or pin a version: `https://static.rust-lang.org/rustup/archive/<ver>/<host>/rustup-init[.exe]`. Ship the expected sha256 inside Jam Goblin.
  - The `RUSTUP_VERSION` env var pins the version for the script and for self update.
  - Sources: https://rust-lang.github.io/rustup/installation/other.html and https://rust-lang.github.io/rustup/environment-variables.html
- [V] Example of a sha256 file: `curl https://static.rust-lang.org/rustup/dist/aarch64-apple-darwin/rustup-init.sha256` returns `<hex> *./rustup-init`.

#### Windows
```
rustup-init.exe -y --no-modify-path --profile minimal --default-toolchain 1.100.1 --default-host x86_64-pc-windows-msvc -t wasm32-unknown-unknown,aarch64-linux-android
```
- [V] `rustup-init.exe` is **not code-signed**. The issue for this is still open: https://github.com/rust-lang/rustup/issues/1568
- [U] SmartScreen should not prompt when the app downloads and runs the file, because there is no Mark-of-the-Web. Test this.

#### Custom RUSTUP_HOME and CARGO_HOME
- [V] Set both env vars before rustup-init runs. Pass the same values to **every** later cargo or rustc call. The proxies in `$CARGO_HOME/bin` read `RUSTUP_HOME`.
- With `--no-modify-path`, Jam Goblin must put `$CARGO_HOME/bin` on PATH itself, for each child process.
- [V] Other useful env vars (from the rustup source):
  - `RUSTUP_INIT_SKIP_PATH_CHECK=yes` skips the warning about another rustc or cargo already on PATH.
  - `RUSTUP_INIT_SKIP_EXISTENCE_CHECKS=yes` skips both the PATH check and the settings-file check.
  - `RUSTUP_AUTO_INSTALL=0` stops automatic toolchain installs from `rust-toolchain.toml`. Use it to keep installs under the app's control.
  - `RUSTUP_DIST_SERVER` and `RUSTUP_UPDATE_ROOT` set a mirror.
  - `RUSTUP_PERMIT_COPY_RENAME` is for overlay filesystems on Linux.
  - `RUSTUP_TERM_PROGRESS_WHEN=never` and `RUSTUP_TERM_COLOR=never` give clean logs.
- [U] Unix uninstall: delete RUSTUP_HOME and CARGO_HOME. `rustup self uninstall -y` also works.

#### Integrity of toolchain downloads
- [V] rustup checks the sha256 of each component against the channel manifest (`channel-rust-<x>.toml`).
- [V] The manifests also have `.asc` (GPG) and `.sha256` files on static.rust-lang.org. rustup does **not** enforce GPG signatures. Tracking issue: https://github.com/rust-lang/rustup/issues/2027 (open). Old signature issues #2462 and #3185 are still open.
- [U] The real trust anchor is TLS to static.rust-lang.org plus the manifest hashes.

#### Targets
- [V] All of these are `available = true` in the stable 1.100.1 manifest:
  - wasm32-unknown-unknown
  - aarch64-apple-ios, aarch64-apple-ios-sim (x86_64-apple-ios is for Intel simulators)
  - aarch64-linux-android, armv7-linux-androideabi, x86_64-linux-android
  - x86_64-pc-windows-gnullvm
- Add targets later with `rustup target add <t>`. Or pass `-t` at install.
- Host targets come with the toolchain: x86_64-pc-windows-msvc, aarch64-pc-windows-msvc, x86_64-unknown-linux-gnu, aarch64-apple-darwin.
- [V] Since Rust 1.90, x86_64-apple-darwin is Tier 2 with host tools. https://blog.rust-lang.org/2025/09/18/Rust-1.90.0/
- [U] Cross-building desktop binaries between OSes (for example Windows exe from macOS) needs extra tools (xwin, a mingw toolchain, osxcross). Plan native builds per OS.

---

### B3. Windows: Visual Studio prerequisites

#### What rustup-init does
Source: `src/cli/self_update/windows.rs` [V]
- It runs only if **no** Visual Studio install is found at all. If any VS install exists, the plan is "Manual".
- It offers 3 choices:
  1. "Quick install via the **Visual Studio Community** installer (free for individuals, academic uses, and open source)"
  2. Manual install
  3. Skip (for the GNU ABI)
- For choice 1, it downloads `https://aka.ms/vs/18/stable/vs_community.exe` (VS 2026 Community, **not** Build Tools) and runs:
  ```
  vs_setup.exe --wait --focusedUi --addProductLang En-us \
    --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64   (ARM64 host: ...VC.Tools.ARM64)
    [--add Microsoft.VisualStudio.Component.Windows11SDK.28000   if no Windows SDK libs found]
  ```
- `--focusedUi` means a **GUI is shown**. This path is not silent.
- Exit code handling:
  - 3010 (reboot required) continues.
  - 1641 (rebooting now) stops and asks the user to re-run.
  - Other codes give an error, unless MSVC and the SDK are found anyway.
- **With `-y`, rustup skips this whole step.** It logs "installing msvc toolchain without its prerequisites" and installs the toolchain without a linker.
- `-q` also skips the auto-install and only prints the manual message.
- `RUSTUP_INIT_SKIP_MSVC_CHECK` (any value) skips the check.

#### So Jam Goblin must install the C++ tools itself for a silent install. [U: command per Microsoft's documented installer params, not tested]
```
vs_BuildTools.exe --quiet --wait --norestart --nocache --addProductLang En-us \
  --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 \
  --add Microsoft.VisualStudio.Component.Windows11SDK.28000
```
- Bootstrapper URL: `https://aka.ms/vs/18/stable/vs_buildtools.exe` (Build Tools) or `vs_community.exe`.
- This needs **elevation** (UAC). Exit code 740 means "elevation required".
- The download is large: [U] about 2-4 GB for VC tools plus the SDK.
- Exit codes are listed in rustup's VsInstallError table, from Microsoft's command-line parameter docs: https://learn.microsoft.com/en-us/visualstudio/install/use-command-line-parameters-to-install-visual-studio
- [V] WinGet alternative (from the rustup docs):
  ```
  winget install --id Microsoft.VisualStudio.Community --override "--wait --passive --add ... --addProductLang En-us"
  ```
  Use the `BuildTools` id instead "if you already have a Visual Studio license". https://rust-lang.github.io/rustup/installation/windows-msvc.html
- [V] Bevy asks for the "Desktop development with C++" workload, or as a minimum: latest MSVC, latest Windows SDK, and "C++ CMake tools for Windows". https://bevy.org/learn/quick-start/getting-started/setup/
  - [U] CMake is probably not needed for a default Bevy build. It may be needed for some crates that build C code.

#### Licence [V for quotes, U for interpretation]
- Rustup docs: Community is "free for individuals, academic and open source use, but not for other uses". Build Tools "requires you already have a license to the Community, Professional or Enterprise edition".
- Microsoft licensing guidance: Build Tools are licensed as a **supplement** to Visual Studio. Anyone allowed to use VS Community can use Build Tools.
- Community allows **any individual developer** to make free or paid apps. Organisations may use it with up to 5 users, if they are non-enterprise. Enterprise means more than 250 PCs or more than $1M annual revenue.
  - https://www.microsoft.com/licensing/guidance/Visual-Studio
  - https://visualstudio.microsoft.com/license-terms/
- Since Aug 2022, Build Tools may also compile **open-source C/C++ dependencies** without a VS licence. This does not cover the user's own closed-source code. https://devblogs.microsoft.com/cppblog/updates-to-visual-studio-build-tools-license-for-c-and-cpp-open-source-projects/
- [U] Interpretation for Jam Goblin users (individuals making commercial games): they are covered by the Community terms. The app must not accept the licence for them. Show the Microsoft licence and get an explicit "I agree".
  - Users at larger companies need their own VS licence. Say so in the setup UI.
  - Jam Goblin must not redistribute MSVC or the SDK. It must only start Microsoft's installer.
  - **Have a lawyer confirm this.** I did not read the current VS 2026 EULA text itself.

#### windows-gnu and gnullvm alternatives
- [V] `x86_64-pc-windows-gnullvm` and `aarch64-pc-windows-gnullvm` are **Tier 2 with host tools**. For pure-Rust programs, "no additional C toolchain is required"; you need the `rust-mingw` component and `rust-lld` as linker. C code needs an LLVM-mingw toolchain. https://doc.rust-lang.org/rustc/platform-support/windows-gnullvm.html
- [V] `x86_64-pc-windows-gnu` (GNU ld) breaks Bevy's `dynamic_linking`. The error is "export ordinal too large", because of the 65535-symbol export limit. https://github.com/bevyengine/bevy/issues/4758 (open)
  - MSVC also hits LNK1189 "library limit of 65535 objects" with dynamic linking: https://github.com/bevyengine/bevy/issues/1110 (open, updated 2026-03).
- [U] **Viability with Bevy is not proven.** Any dependency that builds C or C++ with `cc` needs a mingw or llvm-mingw compiler. Examples might be blake3 SIMD or audio codecs; check the actual tree.
- Most of the Windows stack (wgpu/dx12, cpal/WASAPI, gilrs, winit) uses the `windows` crate (pure Rust, raw-dylib).
- Bevy docs and CI only cover MSVC.
- **Recommendation:** MSVC is the default. Try gnullvm as a spike (build bevy 2d with default features, and with the audio and gamepad features). Use it as a "no Visual Studio" fallback only if the spike passes.

---

### B4. Linux system packages

Source: https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md [V]
| Distro | Required | Wayland (default feature, so also needed) |
|---|---|---|
| Ubuntu/Debian | `g++ pkg-config libx11-dev libasound2-dev libudev-dev libxkbcommon-x11-0` | `libwayland-dev libxkbcommon-dev` |
| Fedora | `gcc-c++ libX11-devel alsa-lib-devel systemd-devel` (+ `pkgconf-pkg-config` [U]) | `wayland-devel libxkbcommon-devel` |
| Arch | `libx11 pkgconf alsa-lib libxcursor libxrandr libxi` (+ `base-devel` for gcc [U]; `pipewire-alsa` or `pulseaudio-alsa`) | [U] `wayland libxkbcommon` |
| Void | `pkgconf alsa-lib-devel libX11-devel eudev-libudev-devel` | |

- GPU drivers (runtime): `mesa-vulkan-drivers`, `vulkan-radeon`, or `vulkan-intel`, depending on the GPU.
- Linker:
  - [V] Since Rust 1.90, `x86_64-unknown-linux-gnu` links with bundled **rust-lld** by default. `cc` (gcc or clang) is still the linker driver, so g++/gcc is still needed. No separate lld install is needed on x86_64. Opt out with `-Clinker-features=-lld`. https://blog.rust-lang.org/2025/09/01/rust-lld-on-1.90.0-stable
  - [V] Bevy suggests `clang` + `lld` or `mold` with `-C link-arg=-fuse-ld=...` in `.cargo/config.toml`. https://bevy.org/learn/quick-start/getting-started/setup/
  - [U] mold is optional and gives small extra gains on top of rust-lld. On aarch64 Linux, lld is not the default, so mold or lld helps more there.

#### Asking for admin rights
- [V] `pkexec [--user u] PROGRAM [ARGS]` runs as root after polkit authentication.
  - It uses the session's authentication agent (the GUI dialog in GNOME, KDE, and others). If there is none, it falls back to a text agent; `--disable-internal-agent` turns the fallback off.
  - Exit codes: 126 = the user dismissed the dialog; 127 = not authorized or error.
  - The environment is cleaned. `DISPLAY` and `XAUTHORITY` are not passed.
  - A custom polkit action with the annotation `org.freedesktop.policykit.exec.path` gives a custom message and icon. This needs a policy file installed in `/usr/share/polkit-1/actions` (package-level install).
  - https://www.freedesktop.org/software/polkit/docs/latest/pkexec.1.html
- Plan:
  1. Read `/etc/os-release` (`ID`, `ID_LIKE`).
  2. Map the distro to a package list.
  3. Find missing packages with `dpkg-query -W`, `rpm -q`, or `pacman -Q`. Or try `pkg-config --exists alsa libudev x11 wayland-client xkbcommon`.
  4. Offer to run `pkexec apt-get install -y ...`, `pkexec dnf install -y ...`, or `pkexec pacman -S --needed --noconfirm ...`.
  5. Always show the exact command with a "Copy" button, so users can run it with sudo themselves (and for Nix, immutable distros, or a missing polkit agent).
- [U] PackageKit (`pkcon install <pkg>`) is distro-neutral and uses polkit, but package names still differ by distro.
- [U] Fedora Silverblue and other immutable distros need toolbox or distrobox. Treat them as "print the command".
- Installs must run **outside** the bubblewrap build sandbox.

---

### B5. macOS: Xcode Command Line Tools

- [V] Bevy setup says: "install the Xcode command line tools with `xcode-select --install`, or install the Xcode app". https://bevy.org/learn/quick-start/getting-started/setup/
- [U, well known] Why they are needed:
  - rustc links by calling `cc`. `/usr/bin/cc` is a shim that needs the CLT (or Xcode) for `ld` (ld-prime) and the macOS SDK.
  - Bevy also links Apple frameworks (Metal, AppKit, CoreAudio, and others) from that SDK.
  - If the CLT is missing, `/usr/bin/cc` shows the "install command line developer tools" dialog. The build then fails.
- [V] Bevy says the default macOS linker (ld-prime) is "as fast as LLD", so no linker config is needed.
- Detection:
  - `xcode-select -p` fails (non-zero) when there are no developer tools.
  - `xcrun --show-sdk-path` gives the SDK path.
  - Also check that `/Library/Developer/CommandLineTools/usr/bin/clang` or the Xcode path exists.
- Trigger the install:
  - `xcode-select --install` opens Apple's GUI install dialog. No admin password is needed; the user clicks Install and agrees to the licence.
  - Jam Goblin can run it and then poll `xcode-select -p` until it succeeds.
- [V] Headless variant (used by the Homebrew installer, not documented by Apple), from https://github.com/Homebrew/install/blob/main/install.sh:
  ```
  touch /tmp/.com.apple.dt.CommandLineTools.installondemand.in-progress
  softwareupdate -l | grep "Command Line Tools"   → label
  sudo softwareupdate -i "<label>"
  sudo xcode-select --switch /Library/Developer/CommandLineTools
  ```
  This needs admin. Homebrew falls back to `xcode-select --install`. **Recommendation:** use `xcode-select --install` (GUI, no sudo, the user sees Apple's licence).
- [U] Seatbelt notes:
  - The build profile must allow reading `/Library/Developer/CommandLineTools` and `/Applications/Xcode*.app`.
  - It must allow running `/usr/bin/xcrun`, `/usr/bin/cc`, and `/usr/bin/ld`.
  - xcrun reads `/var/db/xcode_select_link` and writes a cache (`xcrun_db`) in the per-user temp/cache dir (`getconf DARWIN_USER_TEMP_DIR`). Allow that, or set `TMPDIR` inside the sandbox.

---

### B6. Web (wasm) builds

#### wasm-bindgen version pinning [V]
- The wasm-bindgen CLI aborts if the schema version in the .wasm does not match its own: "these two schema versions must exactly match ... `cargo update -p wasm-bindgen --precise <v>`". Source: `crates/cli-support/src/wit/mod.rs`.
- `SCHEMA_VERSION` (now "0.2.130") is bumped only when the schema changes. So some different crate and CLI versions do work together.
- **Practical rule:** install `wasm-bindgen-cli` == the `wasm-bindgen` version in Cargo.lock. bevy_cli does this. It reads the version from `cargo metadata` and asks for an exact `=x.y.z` match.
- [V] Latest versions: wasm-bindgen and wasm-bindgen-cli **0.2.130** (2026-10-30). The repo moved to the `wasm-bindgen` GitHub org.
- [V] **Prebuilt CLI binaries with .sha256sum files** are on GitHub releases for:
  - aarch64/x86_64 apple-darwin
  - aarch64/x86_64 linux (gnu and musl)
  - x86_64-pc-windows-msvc
  - riscv64
  - Example: https://github.com/wasm-bindgen/wasm-bindgen/releases/tag/0.2.130
  - There is **no Windows ARM64** binary; use `cargo install` there.
  - So Jam Goblin can download the exact version per project into `<data>/tools/wasm-bindgen/<ver>/`, with no compile.
- The global `cargo install` (bevy_cli's way) replaces one global copy. That breaks when two projects pin different versions.

#### wasm-opt (binaryen) [V]
- Prebuilt binaries are on GitHub with `.sha256` files: arm64/x86_64 macOS, linux, windows. Latest: `version_134.a` (2026-12-03). https://github.com/WebAssembly/binaryen/releases
- The `wasm-opt` crate (0.133.0, 2026-11-21) builds binaryen from C++ source. It needs a C++ compiler and takes time. bevy_cli uses `cargo install wasm-opt`.
- Use the prebuilt binaries instead.
- Bevy's docs: run wasm-opt **after** wasm-bindgen, on `*_bg.wasm`. Use `wasm-opt -Oz`.

#### bevy CLI (TheBevyFlock/bevy_cli) [V]
- Status: **alpha, unofficial**, and not on crates.io. (The crates.io name `bevy_cli` 0.0.1 from 2021 is a different, unrelated crate.)
- Last CLI release: **cli-v0.1.0-alpha.2 (2025-09-22)**. The repo is active (pushed 2026-12-18). The linter is at lint-v0.6.0 (2026-02-01).
- Install: `cargo install --git https://github.com/TheBevyFlock/bevy_cli --tag cli-v0.1.0-alpha.2 --locked bevy_cli`, or `cargo binstall` (prebuilt).
- Commands:
  - `bevy new -t=2d` (uses cargo-generate and the bevy_new_2d template)
  - `bevy build web [--bundle] [--bundle-dir]`
  - `bevy run web [--open --host --port]`
  - `bevy lint`
- Behaviour:
  - It auto-installs wasm-bindgen-cli (exact version) and wasm-opt with an interactive prompt. Use `--yes` for non-interactive runs: `bevy build --yes web`.
  - It adds `web` and `web-release` profiles.
  - It sets the getrandom `wasm_js` rustflag automatically.
  - A `web/index.html` overrides the default page.
  - Per-platform features go in `[package.metadata.bevy_cli.web|native.dev|release]`.
  - No Android or iOS support.
  - Docs: https://thebevyflock.github.io/bevy_cli/ and source https://github.com/TheBevyFlock/bevy_cli/blob/main/docs/src/cli/web.md
- [U] For Jam Goblin it is a reference implementation more than a dependency. It is alpha, and its tool installs are global. Doing the 3 steps directly (cargo build, wasm-bindgen, wasm-opt) is simple and easier to sandbox.

#### trunk [V]
- v0.22.2 (2026-11-18), active.
- It can auto-download the wasm-bindgen and wasm-opt **prebuilt** binaries (versions set in `Trunk.toml` `[tools]`).
- It needs an `index.html` with `data-trunk` links.
- Used by some Bevy templates (older bevy_new_2d used trunk before bevy_cli).

#### getrandom [V]
- getrandom 0.4.x (latest 0.4.4, 2026-12-07) needs the `wasm_js` crate feature on wasm32-unknown-unknown. https://github.com/rust-random/getrandom
- [U] getrandom 0.3 needed the feature **and** `--cfg getrandom_backend="wasm_js"`. Check which version Bevy 0.20 pulls in. bevy_cli handles this.

#### WebGL2 vs WebGPU [V]
- Bevy Cargo features:
  - `webgl2` is in `default_platform`, so it is the default.
  - `webgpu` "will override the `webgl2` feature and you won't be able to run Wasm builds with WebGL2, only with WebGPU".
  - So one .wasm supports one API only. To support both, build twice.
  - Source: Bevy Cargo.toml and https://github.com/bevyengine/bevy/blob/main/examples/README.md#webgl2-and-webgpu
- Browsers: WebGPU is in Chrome/Edge 113+ (Android 12+ from Chrome 121), Firefox 141+ (Windows; macOS ARM in 145), and Safari 26.
  - Linux Chrome, Linux Firefox, and Android Firefox were "in progress" as of Nov 2025. https://web.dev/blog/webgpu-supported-major-browsers
  - [U] Check the 2026 status.
- **Recommendation:** WebGL2 by default for 2D games, for the widest reach.
- [V] Mesh shaders (new in 0.20) are not supported on the web.

#### Wasm size [V for data, U for 2D estimate]
- Bevy's own metrics (metrics.bevy.org, data JSON on 2026-12-20, commit addd6a48): the `breakout` example (2D) gives **24.8 MB** after `wasm-release` (opt-level z, fat LTO, codegen-units 1) plus `wasm-opt -Oz`.
  - That build uses **all Bevy default features** (3D, PBR, audio, and more) plus `bevy_ci_testing` and `bevy_feathers`.
  - Collector: https://github.com/bevyengine/twitcher/blob/main/src/metrics/wasm_binary_size.rs
- The Bevy README table (July 2022, 3D scene): 13 MB without wasm-opt down to 4.8 MB with z + fat LTO + cgu=1 + wasm-opt. That number is old.
- [U] Estimate for a small 2D game with Bevy's `2d` feature collection and no default features: about **8-15 MB raw .wasm**, about **3-5 MB brotli**. Measure this in a spike.
- Serve with brotli or gzip. Expect a 3-4x saving.

#### Wasm tooling in the sandbox
- Builds need: rustup target wasm32-unknown-unknown, the wasm-bindgen binary, and the wasm-opt binary.
- [U] Serving needs a local HTTP server. Jam Goblin can serve the bundle from the service, with no network in the sandbox.

---

### B7. Android and iOS

#### Android (official Bevy path: cargo-ndk + Gradle) [V]
Source: https://github.com/bevyengine/bevy/blob/main/examples/README.md#android and `examples/mobile/android/`
- `rustup target add aarch64-linux-android` (plus `armv7-linux-androideabi` and `x86_64-linux-android` if you need those ABIs). `cargo install cargo-ndk`.
- Build: `cargo ndk build -t arm64-v8a -P 26 -o android/app/src/main/jniLibs`, then `./gradlew assembleDebug|installDebug|bundleRelease`.
- Needs: `ANDROID_HOME` (SDK) and **JDK 21**. `ANDROID_NDK_ROOT` or `ANDROID_NDK_HOME` points at an NDK. cargo-ndk picks the newest NDK in the SDK by default.
- Bevy main example settings:
  - AGP 9.4.1, Gradle 9.8.0 (wrapper)
  - compileSdk and targetSdk 37, **minSdk 26** (needed by bevy_audio)
  - Java 21
  - GameActivity 4.4.2 (Bevy feature `android-game-activity`; `android-native-activity` is the alternative)
  - ABIs arm64-v8a, armeabi-v7a, x86_64
- cargo-ndk is **4.1.2 (2025-08-09)**. The repo is active (pushed 2026-10). Its MSRV is 1.86. https://github.com/bbqsrc/cargo-ndk
- Other tools:
  - **xbuild**: the repo calls itself "(unmaintained)". Last release v0.2.1-alpha (2025-08).
  - **cargo-apk**: 0.10.0 (2023-11). It is for NativeActivity and is not maintained in practice.
  - cargo-mobile2 (Tauri) 0.23.0 (2026-11-22) makes Android Studio and Xcode projects. [U] Not tried with Bevy.
  - **Use cargo-ndk + Gradle.**
- NDK: [V-ish, from the search summary of developer.android.com/ndk/downloads] the latest is **r30 (LTS)**, `30.0.16248370`. r31 is in beta. r29 is `29.0.14206865`, r27d is `27.3.13750724`. [U] Bevy does not pin an NDK version.
- SDK packages via `sdkmanager` (cmdline-tools): `"platform-tools" "platforms;android-37" "build-tools;37.x" "ndk;30.0.16248370"`.
  - `sdkmanager --licenses` asks the user to accept the licences. In CI people pipe `yes |`.
  - [V] Google now marks `sdkmanager` as **deprecated** in favour of the new **Android CLI**: `android sdk install platforms/android-37 ndk@...`.
  - The Android CLI installs per user with no admin: `curl -fsSL https://dl.google.com/android/cli/latest/<os_arch>/install.sh | bash`, or `winget install Google.AndroidCLI`. It has a `--sdk=PATH` option.
  - https://developer.android.com/tools/sdkmanager and https://developer.android.com/tools/agents/android-cli/commands/sdk_install.md.txt
  - [U] I did not find how the Android CLI handles licence acceptance.
- JDK 21: [U] Eclipse Temurin 21 can be downloaded without user input (Adoptium API, archives with checksums; GPLv2+CE). No admin is needed if it is unpacked into the app's data folder. Set `JAVA_HOME`.
- [U] Gradle downloads itself (wrapper) and the Maven dependencies (AGP, androidx). The **first Gradle build needs network** and fills `~/.gradle`; set `GRADLE_USER_HOME` to move it. The sandbox must allow network to dl.google.com, maven.google.com, repo.maven.apache.org, and services.gradle.org. Or pre-fetch outside the sandbox.
- What needs the user:
  - Accepting the Android SDK licence. Jam Goblin must show it and must not auto-accept silently.
  - A Google Play developer account ($25 one-time [U]) for Play uploads.
  - A device in developer mode with USB debugging for `adb install`, or an emulator (`emulator` + a system image; needs hardware virtualisation).
  - A signing keystore for release; generate it with `keytool`.
- [V] Google Play: since 2026-08-31, new apps and updates must **target API 36+**. Extensions were possible until 2026-11-01. https://developer.android.com/google/play/requirements/target-sdk

#### iOS [V unless marked]
- Targets: `aarch64-apple-ios` (device), `aarch64-apple-ios-sim` (Apple Silicon simulator), `x86_64-apple-ios` (Intel simulator).
- Bevy's example: `examples/mobile` has an Xcode project that calls cargo. Build with `xcodebuild -scheme ... -destination id=<sim>`, then `xcrun simctl install/launch`. https://github.com/bevyengine/bevy/blob/main/examples/mobile/Makefile
- It needs **full Xcode**. The CLT has no iOS SDK and no simulator.
- [U] Xcode comes from the Mac App Store or from developer.apple.com/download. Both need an **Apple Account sign-in**, so Jam Goblin cannot install Xcode silently. Third-party `xcodes` also needs an Apple ID.
- After Xcode is installed:
  - `sudo xcodebuild -license accept` needs admin. Or the user opens Xcode once.
  - `xcodebuild -runFirstLaunch` (admin [U]).
  - `xcodebuild -downloadPlatform iOS` installs the simulator runtime (several GB). It works best **without** `-buildVersion` on Xcode 26; there are many forum reports of failures. https://developer.apple.com/forums/thread/790346
- [V] App Store: since 2026-04-28, uploads must be built with **Xcode 26+ / iOS 26 SDK**. Since 2026-09-09, apps must target iOS 13+. https://developer.apple.com/news/upcoming-requirements/
- Signing:
  - [U] Simulator builds need no signing.
  - On-device runs need an Apple Account in Xcode (free "Personal Team": 7-day profiles, a few devices).
  - TestFlight and App Store need the Apple Developer Program (US$99/yr).
  - The user must do these steps in Xcode or on the Apple website.
- iOS builds only run on macOS hosts.

#### Summary: unattended or needs the user
| Item | Unattended? |
|---|---|
| rustup + targets | yes (no admin) |
| wasm-bindgen, wasm-opt (prebuilt) | yes |
| cargo-ndk (cargo install or binstall) | yes |
| JDK 21 (Temurin archive) | yes [U] |
| Android CLI or cmdline-tools + SDK/NDK | download yes; **licence acceptance must be shown to the user** |
| Gradle + Maven deps | yes, needs network on the first build |
| Linux -dev packages | **admin** (pkexec dialog or print the command) |
| macOS CLT | **user click** (`xcode-select --install` dialog) |
| Windows VS Build Tools / Community | **UAC + licence**; can be silent after consent; 2-4 GB [U] |
| Xcode | **Apple Account + App Store**; license accept needs admin |
| iOS device or App Store | **Apple Developer account** |
| Play Store | **Google Play developer account** |

---

### B8. Build performance

#### First build time [V for metric, U for extrapolation]
- metrics.bevy.org (twitcher) measures `cargo build --release --example breakout` from a **clean** state with hyperfine (5 runs) on a Ryzen 9 9950X with 64 GB RAM:
  - **96 s with `--jobs 16`**
  - **170 s with `--jobs 8`** (latest commit, 2026-12-20)
  - Collector: https://github.com/bevyengine/twitcher/blob/main/src/metrics/compile_time.rs
  - Data: https://metrics.bevy.org/compile-stats.html
- [U] On typical laptops (Apple M-series 8-12 cores, or 4-8 core x86): **about 2-6 minutes** for the first dev build with default features. Low-end Windows machines can take **8-15 minutes**. A dev build with deps at opt-level 3 is close to a release build.
- [V] Native release binary of breakout with default features: **192 MB** (not stripped).

#### Target dir size [U]
- No official number.
- Reports say a debug `target/` for a Bevy hello world is **about 2-5+ GB**. One person shared one target dir between 3 Bevy projects and reached about 20 GB, with duplicate bevy builds from different features.
  - https://red.127.pp.ua/r/bevy/comments/1hu18c7/project_size (Reddit mirror)
- The whole Bevy repo build is about 11.6 GB (Bevy commit message about `-Zno-embed-metadata`).
- Plan for about 3-5 GB per project per profile per target: dev, release, wasm, and android are each separate.
- Ways to shrink:
  - `[profile.dev] debug = "line-tables-only"` or `debug = 1`, and `[profile.dev.package."*"] debug = false`.
  - [V] A nightly change reduced target dir size by about 33% (Rust blog 2026-08-18): https://blog.rust-lang.org/inside-rust/2026/08/18/reducing-target-dir-size-on-nightly/

#### dynamic_linking [V]
- `bevy/dynamic_linking` builds Bevy as a dylib (`bevy_dylib`). The Bevy setup guide calls it the most impactful compile-time reduction for **incremental** rebuilds.
- Not for shipping.
- Not on wasm or mobile [U: wasm has no dylib support].
- Windows: it needs the optimisation profile, and the 65535-symbol limit issues are open (#1110 MSVC, #4758 GNU).
- [U] Use it only for native dev builds. Turn it off for release, web, and mobile. Watch for rebuild churn: turning the feature on or off changes the feature set, so all of Bevy builds twice.
- Other speed-ups (Bevy setup page):
  - `[profile.dev] opt-level = 1`; `[profile.dev.package."*"] opt-level = 3`.
  - Linux: lld (default since 1.90) or mold. Windows: `rust-lld.exe`. macOS: the default ld-prime is fine.
  - Nightly `-Zshare-generics=y`.
  - Cranelift (nightly, about 30% faster, Linux best; wasm not supported, macOS may crash).

#### Sharing one CARGO_TARGET_DIR between git worktrees [V] — **important**
- Cargo hashes path dependencies and workspace members with paths **relative to the workspace root**. It does this so a moved checkout does not need a rebuild.
- Two worktrees of the same game therefore get the **same unit id and the same artifact file names**. Rebuild detection uses **mtimes**.
- Result: a build in worktree B can **reuse worktree A's compiled game crate and give the wrong binary, while reporting success**.
  - Reproduced on Cargo 1.99 / 1.99.1 (Nov 2026), and with a shared `build.build-dir`.
  - The issue is open: https://github.com/rust-lang/cargo/issues/12516
  - A Cargo maintainer (epage, 2026-08-05): the Cargo team "tries not to break this workflow, [but has] not endorsed this". Known problems are cache entry conflicts, lock contention, and cache poisoning. The relative paths will not change.
- Registry (crates.io) deps are keyed by package id, version, features, profile, target, and rustflags. They **are** shared safely between worktrees, if features and flags are the same.
- Workarounds:
  1. **Do not share the target dir between worktrees of the same project.** Use one target dir per worktree, and share compiled deps another way (sccache, below).
  2. A community workaround: a per-worktree `--cfg checkout="<hash>"` via `profile-rustflags` (unstable, needs the nightly channel override). It applies to workspace members only; `[profile.dev.package."*"] rustflags = []` keeps the deps shared. https://docspring.com/blog/posts/rust-git-worktrees-shared-cargo-build/ [U: not tested]
  3. [U] Make the game package name unique per worktree. Hacky, and it changes the binary name.
  4. Cargo's real fix, a cross-workspace / per-user artifact cache (#5931, 2026 project goal), is **not shipped**. https://rust-lang.github.io/rust-project-goals/2026/cargo-cross-workspace-cache.html
- Locking:
  - The whole build dir is locked ("Blocking waiting for file lock on build directory"). Parallel builds in a shared dir **run one at a time**.
  - [V] Fine-grained per-unit locking (`-Zfine-grain-locking`, cargo PR #16155) was merged in the 1.94 cycle and is **nightly-only**. I found no stabilisation. https://blog.rust-lang.org/inside-rust/2026/02/18/this-development-cycle-in-cargo-1.94
- [V] `build.build-dir` / `CARGO_BUILD_BUILD_DIR` (intermediate artifacts) is stable since **Cargo 1.91**. The new build-dir layout v2 was stabilised for 1.97 (cargo PR #16807, merged 2026-07-06). The final artifacts stay in `target-dir`.
  - [U] A proposed future default is `{cargo-cache-home}/build/{workspace-path-hash}`, which is per workspace path, so safe.
- [U] **Other rebuild triggers** when you share a dir: a different feature set (dynamic_linking on or off, web vs native features), different RUSTFLAGS or `.cargo/config.toml` flags, a different toolchain, different env vars read by build scripts (`rerun-if-env-changed`), and a different `CARGO_HOME` (registry path). Keep all of these the same for all worktrees.

#### sccache [V]
- v0.22.0 (2026-12-19). https://github.com/mozilla/sccache/blob/main/docs/Rust.md
- Use it via `RUSTC_WRAPPER=sccache`.
- What it caches:
  - rlib/metadata compiles.
  - **Not** bin, dylib, cdylib, or proc-macro crates (link step). The exception is `SCCACHE_CACHE_PROC_MACROS=1`.
  - **Not** incremental crates (workspace members in dev) by default. `SCCACHE_ALLOW_INCREMENTAL=1` skips them, and `SCCACHE_ALLOW_INCREMENTAL=cache` caches them too.
- Absolute paths must match unless `SCCACHE_BASEDIRS` is set (a list of worktree roots). `SCCACHE_BASEDIRS_GIT_ROOT=true` is for C/C++ only.
- Registry deps live in `$CARGO_HOME/registry/src`, which is the same path for all worktrees, so they hit the cache anyway.
- A forum report (Nov 2026): second worktree, 723 hits and 81 misses. https://users.rust-lang.org/t/share-build-cache-with-sccache-across-git-worktrees/143761
- [U] Sandbox notes:
  - sccache runs a background **server** (TCP 127.0.0.1:4226 by default, set with `SCCACHE_SERVER_PORT`; or a Unix socket via `SCCACHE_SERVER_UDS` in recent versions).
  - The sandbox must allow loopback, or Jam Goblin runs one server outside the sandbox.
  - The cache dir (`SCCACHE_DIR`, default 10 GB, `SCCACHE_CACHE_SIZE`) must be writable.
  - Cache poisoning risk: a sandboxed agent can write bad cache entries that other projects then read. Use one cache per project, or treat the cache as trusted-only.
- [U] Alternative: `kache` (a rustc-wrapper; restores outputs as copy-on-write clones on APFS). Each worktree keeps its own target-dir and lock. Mentioned in cargo#12516. https://github.com/kunobi-ninja/kache

#### Recommendation [U]
- **One target dir per worktree**, which gives correctness and no lock contention.
- Share one `CARGO_HOME` (registry and git sources) between worktrees. Share **sccache** with `SCCACHE_BASEDIRS` set to the project's worktree root(s), one cache per project.
- Keep features, flags, and toolchain the same across worktrees.
- Pre-build deps once per (Bevy version, profile, target) when a project is created.
- Do not use dynamic_linking for agent runs at first. Measure it in a spike on all 3 OSes.

---

### B9. Open items to check in a spike
1. Measure the first build time and target size of a Bevy 0.20 `2d` app on macOS M-series, on Windows, and on Linux.
2. Measure the wasm size with the `2d` collection and `webgl2`.
3. Test gnullvm with Bevy 0.20 on Windows with no VS installed.
4. Test the exact silent `vs_BuildTools.exe` command and its download size.
5. Test the Android CLI's licence flow.
6. Check whether Bevy 0.20's wasm build needs the getrandom 0.3 cfg flag.
7. Find the xcrun cache paths under Seatbelt.
