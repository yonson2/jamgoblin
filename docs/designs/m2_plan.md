# Jam Goblin: Detailed Implementation Plan (Milestone 2)

* **Author:** Peter
* **Date:** 2026-12-21
* **Status:** Steps 1 to 9 are done, and the screens of step 10 are the [new screens](new_screens_plan.md). Open: the acceptance run of the owner (see "Verification Plan").
* **Design:** [jam_goblin.md](jam_goblin.md). This plan follows the design and does not repeat it. Where the plan decides a detail that the design leaves open, it says so.
* **Research:** [2026-12-21-m2-findings.md](../research/2026-12-21-m2-findings.md) (run sandbox, Claude Code, Codex) and [2026-12-21-bevy-toolchain.md](../research/2026-12-21-bevy-toolchain.md) (Rust and Bevy toolchain, the owner's template).

## What Milestone 2 delivers

**Result:** the director makes a new game in the app, describes it to the producer in the chat, and gets the first playable web build of a Bevy game. No terminal is used.

M2 adds:
- the Rust toolchain check and install (a script that runs rustup, Q16);
- the Jam Goblin game template (Bevy 2D, from the owner's template) and process pack 0.1, with the starter tasks;
- "Make a new game": a new game repository from the template;
- the producer chat, live;
- the Claude Code and Codex drivers;
- the run sandbox on macOS and Linux. Native Windows runs agents with no sandbox (design decision, until R3);
- the run recorder and the `jamgoblin/runs` branch;
- the `jg` MCP tools and the `jamgoblin-mcp` shim;
- the git layer: one work folder per game, service commits, the merge checks;
- the scheduler with one worker, the quota guard and the asks;
- the Bevy `EnginePack`: scaffold, check, screenshot, replay and web export;
- the director token, the project lock, the drain, the versioned service folders, and "quit pauses all runs" (Q13).

**Not in M2:**
- reviewers and review points (M3);
- desktop and phone export (M3, Q19);
- paid media, usage-rights stamping and budgets (M4);
- API keys and OpenRouter (R2);
- the ACP driver (later; the `AgentRuntime` interface leaves room for it);
- a run sandbox on native Windows (R3).

**Words used in this plan:**
- The **main checkout** is the game repository folder that the director opened.
- The **work folder** is the one git worktree of a game where every worker run happens, outside the main checkout. It always has the same path.
- The **build folder** is the cargo target folder of one game, used by its work folder (Q17).
- The **cargo cache** is the cargo home of Jam Goblin, shared by all runs (Q17).
- The **toolchain folder** holds Jam Goblin's own `rustup` home.
- The **implementer** is the person or agent who builds this plan. The **owner** approves the review points.

## Decisions taken in this plan

These are details that the design does not fix. Each has one defensible answer, or a default that the owner can change (see "Unresolved questions").

| Topic | Decision |
|---|---|
| Game layout | `game/` holds the whole game crate from the template: `Cargo.toml`, `Cargo.lock`, `build.rs`, `clippy.toml`, `rust-toolchain.toml`, `src/`, `assets/`, `mobile/`, `web/` and `replay-hashes.txt`. The template's process files (`issues/`, `tracker/`, `docs/fresh-read*`, the ledger and the media tools) are not copied: Jam Goblin's tasks, decisions, reviews and rights records replace them. |
| Agent instructions | They come from the process pack, through the driver, only. Instruction files in the repository (`CLAUDE.md`, `AGENTS.md`) are turned off in the driver. The game gets a short `game/README.md` for people. |
| Toolchain location | Jam Goblin installs Rust into its own folders: `RUSTUP_HOME = <data>/toolchain/rustup` and `CARGO_HOME = <data>/toolchain/cargo` (the cargo cache). It never changes the user's own `~/.rustup`, `~/.cargo` or shell profile. Cost: a user who has Rust already downloads it again (about 600 MB). |
| Work folder and build folder | The owner chose one shared build folder (Q17). Research found that cargo gives wrong binaries when two worktrees with different paths share one build folder: it keys the game crate by its path relative to the workspace, and it detects changes by file times (cargo issue 12516). So each game has **one work folder with a fixed path**, `<data>/worktrees/<project id>/worker`, and one build folder, `<data>/builds/<project id>/`, passed as `CARGO_TARGET_DIR`. Each worker run checks out its task branch in that same folder. This is the same as one checkout that changes branches, which cargo supports. In R1 one worker runs per game, so one work folder is enough. M3 gives reviewers a second fixed folder with its own build folder. |
| Rust version | Each template release pins one Rust version in `game/rust-toolchain.toml`: the newest stable version that the template was tested with (1.100.1 today; Bevy 0.20 needs 1.97.1 or newer). A Jam Goblin update that brings a newer Bevy also brings the new Rust pin, through the upgrade task (Q18). |
| Replay hash | The template's `state_hash` uses a fixed FNV-1a 64-bit hash, not `std`'s `DefaultHasher`, whose algorithm can change between Rust releases. |
| Who runs checks | Agents run cargo commands in their shell to work. The service runs the `EnginePack` check itself before every merge, and only that result counts. |
| Merge order | The service merges `main` into the task branch in the worktree, runs the check there, and then moves `main` forward with a fast-forward. `main` never gets a commit that did not pass the check. |
| Commit author | The game is credited to the director who makes it (owner, 2026-12-21). Every service commit has the director as author and committer, and names the department and task in the message. "Make a new game" asks for the name and email, filled in from the director's git settings (`user.name`, `user.email`), and the service writes them to the game repository's own git settings. Jam Goblin's name goes into no commit. |
| Producer tasks | The producer creates tasks with `create_task` without asking the director (owner, 2026-12-21). The director sees them on the board and in the chat. |
| Studio images | The easel shows the image the director selects, `artwork` in `jamgoblin.toml` (a PNG in the project). The monitor shows `.jamgoblin/preview.png`, the latest game screenshot from a passed check. Only the service writes both. The snapshot carries the preview's content hash, and the app reads both images with `ReadBlob`. |
| Web preview | The app (not the service) serves the web export to the browser from `127.0.0.1` on a random port, with a random path, only while the director plays. The service keeps no network port. |
| Protocol version | `PROTOCOL_VERSION` becomes 1. Format v0 stays unstable until M3 (design). |

## Order of work

Each step ends with `just check` passing. Each step is one or more commits on `main`, pushed (owner workflow). A step that changes a screen takes `just shots` before and after, and the owner approves the changed screens.

The steps build a **thin slice first**: by the end of step 8, the Claude Code driver makes a playable web build. The Codex driver (step 9) uses the same scheduler, recorder and tools.

1.  **Format, protocol and fixtures for M2** (files 1 to 6):
    - `Engine { Bevy }`, the `ask` and `ask_answered` events, the vendor session id in `run_started`, and the paused run state;
    - protocol 1: the tokens in `Hello`, and the new commands and pushes;
    - the fixtures move to `engine = "bevy"`, and a new fixture `ask-waiting`.
2.  **The run sandbox** (files 7 to 9): the `jg-sandbox` crate, with the Seatbelt profile, the bubblewrap arguments, the reaper, and Windows job objects. Its probe test runs a script, not an agent: every probe must fail.
3.  **The git layer and the recorder** (files 10 and 11): worktrees, service commits, the run logs and the `jamgoblin/runs` branch.
4.  **The toolchain** (files 12 and 13): the checks (git, the linker, Rust), and the install script that runs rustup. The first-run screen shows the install.
5.  **The game template, the process pack and the Bevy `EnginePack`** (files 14 to 18): "Make a new game", check, replay, screenshot, web export and the web preview. At the end of this step, a new game from the template passes its check and plays in the browser, with no agent.
6.  **The `jg` tools and the tokens** (files 19 to 21): the director token, the session tokens, the `jamgoblin-mcp` shim and the tool handlers.
7.  **The Claude Code driver and the producer chat** (files 22 to 25): transcript tests, then the live producer chat. The director can now talk to the producer, and the producer can create tasks and propose decisions.
8.  **The scheduler** (files 26 to 29; the owner's review waits for the [new screens](new_screens_plan.md)): one worker, the merge checks, the asks, the quota guard, pause and resume, quit pauses all runs, the project lock, the drain and the versioned service folders. **Thin-slice review point:** the owner makes a game with Claude Code from the app, up to the first playable web build.
9.  **The Codex driver** (files 30 and 31): the transcript tests, the Codex login inside Jam Goblin, and the same game made with Codex.
10. **UI and acceptance** (files 32 to 34; waits for the [new screens](new_screens_plan.md)): the remaining screen changes, the shots, and the owner's acceptance run on macOS. Linux is tested in CI and by hand. Windows is tested by hand, with no sandbox.

**Step 1 to 3 checks.** The design marks four facts as "checked in M2". Each is checked in the step that needs it, and the answer is written into the design:
- the Claude Code flags that keep the subscription login but turn off the user's settings, hooks and instruction files (step 7);
- whether each CLI fails open or closed when its own sandbox cannot start (steps 7 and 9; the run sandbox is the only sandbox, so this decides only what the logs show);
- the Claude Code interrupt envelope (step 7);
- (Godot web templates: no longer needed.)

## Model and UI

Each feature has two sides. Any agent can do either side (owner, 2026-12-22). The file numbers below refer to this plan.

| Feature | Model and service | UI and motion |
|---|---|---|
| Toolchain, files 12 and 13 | Tool checks, installation action, progress, errors and folder sizes | First-run and Settings screens, progress, recovery actions and wording |
| New game and web preview, files 17 and 18 | Project creation, export state, preview server and browser launch | New game form and Play controls on the Studio and finished build |
| Producer chat, files 22 to 25 | Session, client commands, reply stream and decision state | Chat entry from Pec, composer, streaming display and decision controls |
| Live work, files 26 to 32 | Run events, department state, open asks, checks and actions to answer, stop or resume | Studio animation, department views, Needs you and all action controls |
| Acceptance, files 33 and 34 | Fixtures, service and end-to-end tests, CI and platform checks | UI tests, before and after shots, visual review and baseline updates after owner approval |

When one agent does the first side and another does the second, name the model fields, the actions and a fixture or test for each state.

## Target Files to Create/Modify

### Format, protocol and fixtures (step 1)

#### 1. `./crates/jg-domain/src/project.rs` (Modify)

*   **Proposed Changes**: `Engine { Bevy = "bevy" }` replaces `Godot`. `engine_version` holds the Bevy version (for example `"0.20.1"`). A config with `engine = "godot"` is a failed check that says "This game was made for Godot, which Jam Goblin no longer supports". Format v0 has no migration (design).
*   **Rationale**: the engine decision (owner, 2026-12-21).

#### 2. `./crates/jg-domain/src/event.rs` and `./crates/jg-domain/src/snapshot.rs` (Modify)

*   **Proposed Changes**:
    - New event kinds `Ask { ask, ask_kind, summary, paths }` and `AskAnswered { ask, answer }`, with `AskKind { WriteAccess }` and `AskAnswer { AllowOnce, Deny }`. They join `KNOWN_KINDS`.
    - `RunStarted` gets `session: Option<String>`: the vendor's session or thread id, so a paused run can resume. `worktree` is not logged: it is a local path, and run logs can become public (design NFR).
    - Each run summary gets `ask: Option<OpenAsk>` (an `ask` with no `ask_answered` in the same log; cleared when the run ends other than paused). A run waits on one ask at a time, so the ask lives on its run, and the app's live run models follow it. The run state `Paused` exists since M1.
*   **Rationale**: the design's event table, and pause and resume (Q13).

#### 3. `./crates/jg-domain/src/event.rs` (Modify)

*   **Proposed Changes**: the merge checks that go to "Needs you" are asks too: `AskKind` gets `NewDependencies` (`new_dependencies`) and `DeletedFiles` (`deleted_files`). At the merge, the service writes the `ask` event, with the paths, to the log of the run that made the task branch, so a restart keeps it; `allow_once` merges and `deny` leaves the branch unmerged. A failed check is not a `CheckFailure`: those are problems in project files, found again on every load. (Changed from two `CheckFailure` kinds on 2026-12-22.)
*   **Rationale**: the design's "Asks" 2 and 3.

#### 4. `./crates/jg-protocol/src/lib.rs` (Modify)

*   **Proposed Changes**:
    - `PROTOCOL_VERSION = 1`.
    - `Hello` gets `director_token: Option<String>` and `session_token: Option<String>`. A connection with neither is closed. A connection with only a session token may send only `JgCall`. Done in step 1 with the director token of file 19; session tokens come in step 6.
    - Each new command and push below is added in the step that implements it, not in step 1, so its fields come from the code that uses them. (Changed on 2026-12-22.)
    - New commands: `CreateProject { parent, title, targets }`, `CheckTools`, `InstallToolchain`, `AnswerAsk { project, ask, answer }`, `CancelRun { project, run }`, `ResumeRun { project, run }`, `Export { project, target }`, `PauseAll` (sent by the app when the director quits), and `JgCall { tool, args }` (the shim only).
    - `Decide` and `SendChat` stop being rejected. `Approve` stays rejected until M3. `SetArtwork` (added before M2) needs the director token, as every command that writes does.
    - New pushes: `ToolStatus { tool, state, version, detail }` (`git`, `linker`, `rust`, `wasm-bindgen`, `bubblewrap`), `InstallProgress { step, done, total, line }`, `ExportReady { project, target, path }`, and `ProjectBusy { path }` (an older service holds the project lock). `AgentTools` has the tool in use and the logins (step 9).
*   **Rationale**: the design's commands and the director token.

#### 5. `./crates/jg-service/src/watch.rs` and `./crates/jg-store/src/load.rs` (Modify)

*   **Proposed Changes**: the watcher and the loader stop ignoring `game/.godot`. They ignore `game/target` (a build folder made by hand) and `game/mobile/android/**/build`. The build folder that Jam Goblin uses is outside the repository.
*   **Rationale**: Bevy has no `.godot` folder.

#### 6. `./fixtures/` and `./tools/fixtures/make_logs.py` (Modify)

*   **Proposed Changes**:
    - Every `jamgoblin.toml` gets `engine = "bevy"` and `engine_version = "0.20.1"`.
    - The `studio-busy` log line `godot --headless test` becomes `cargo test`. This line shows on screen, so the step takes shots before and after.
    - New fixture `ask-waiting`: a worker run paused on an `ask` for write access, shown in "Needs you".
    - `just fixtures` regenerates the logs, and `just fixtures-check` passes.
*   **Rationale**: the fixtures follow format v0 as M2 changes it.

### The run sandbox (step 2)

#### 7. `./crates/jg-sandbox/` (Create: `Cargo.toml`, `src/lib.rs`, `src/macos.rs`, `src/linux.rs`, `src/windows.rs`)

*   **Type / Scope**: library. The only crate that may use `unsafe`. Done in step 2: the crate keeps the workspace lints, and each `unsafe` block has its own `#[allow(unsafe_code)]` and a `SAFETY` comment, so a new block cannot slip in without one.
*   **Proposed Changes**:
    - **`SandboxSpec`**: `writable: Vec<PathBuf>` (the work folder, the run temp folder, the tool home, the build folder, the cargo cache, and on macOS the user cache folder where `xcrun` writes, checked in this step), `read_only: Vec<PathBuf>` (the worktree's `.git` file and the main repository's `.git` folder), `denied: Vec<PathBuf>` (the secret paths, design list), `marker: PathBuf`, `allow_gpu: bool`.
    - **`Sandbox::command(spec, program, args) -> tokio::process::Command`** wraps a program:
      - **macOS:** `/usr/bin/sandbox-exec -p <profile>`. The profile is built in Rust from the tested rules in the research notes: `(allow default)`, deny all writes, then allow the writable paths, deny `.git`, deny reads of the secret paths and of the marker, deny signals and `process-info` outside the same sandbox. GPU access stays allowed by `(allow default)`; the probe test proves it.
      - **Linux:** `bwrap --ro-bind / / --bind <each writable> --ro-bind <.git paths> --tmpfs <each denied folder> --ro-bind /dev/null <each denied file> --dev /dev --dev-bind /dev/dri /dev/dri --proc /proc --unshare-user --unshare-pid --die-with-parent --new-session --share-net --disable-userns`, then the program.
      - **Windows:** no sandbox. The program starts in a job object with "kill on job close" (crate `windows-sys`), so a cancel ends the whole tree.
    - **`check()`** reports whether the sandbox works on this computer: on Linux it runs `bwrap --ro-bind / / true` and reports the AppArmor case with the fix (design).
    - The service builds profiles. Codex's sandbox code (Apache-2.0) may be copied with its `NOTICE`; any copied file keeps its header, and `LICENSES/codex-NOTICE` is added.
*   **Rationale**: the design's run sandbox. No maintained crate covers both OSes (research).

#### 8. The reaper (`src/lib.rs`, `src/macos.rs`)

*   **Proposed Changes**:
    - **Linux:** the PID namespace ends every process when the run ends.
    - **macOS:** at the end of a run, the service lists the user's processes and asks `sandbox_check(pid, "file-read-data", SANDBOX_FILTER_PATH, marker)` (loaded with `dlsym` from `libsystem_sandbox.dylib`, a private interface). A process whose sandbox denies that run's marker belongs to the run and gets `SIGKILL`. If the symbol is missing, the service logs it and kills only the process group.
    - **Done in step 2, with three changes found by testing on macOS 27.3:**
      - `sandbox_check` reports a **missing** file as denied for every process, with or without a sandbox. So `RunChild::spawn` creates the marker, and `RunChild::end` removes it after the reaper.
      - Default-deny sandboxes (App Sandbox apps, system daemons) deny the marker too: about 300 of the owner's processes. So a process is the run's only if its sandbox denies the marker **and** allows a `<marker>.control` file next to it. Only the run's profile names the marker.
      - Before it kills, the reaper checks its own process: it has no sandbox, so both files must read as allowed. Any other answer means the interface changed, and the reaper kills nothing.
      - The first version had none of these checks. Its test killed every process of the owner's user and ended the login session. The unit test `only_the_run_is_found` now proves the search without killing, and the probe test `ending_a_run_leaves_other_processes_alone` proves that a process with no sandbox and a second run survive.
    - `end` kills the process group before it waits for the first process, so the group id cannot go to another process first. A group id of 0 or 1 is never used.
*   **Rationale**: "no child outlives the run" (design). The private interface is an accepted risk: it is in the research notes, and a missing symbol degrades to process groups.

#### 9. `./crates/jg-sandbox/tests/probe.rs` (Create)

*   **Proposed Changes**: the design's probe test, run with a shell script instead of an agent, on macOS and Linux in CI. Each probe must fail: read each secret path and the director token file; write outside the worktree, into `.git` and into the worktree's `.git` file; connect to the service socket; start a process with `sandbox-exec` or `bwrap` again; leave a child that outlives the run (the reaper must end it). One probe must pass: write a PNG through the GPU with the template's screenshot (macOS CI, which has Metal). Step 7 and step 9 repeat the test with the real CLIs (file 34).
    - **Done in step 2**, except the GPU probe: it needs the template's screenshot, so it moves to step 5. Passed locally on macOS 27.3 and on Linux in a privileged Podman container (bubblewrap 0.12.0). The container does not show Ubuntu's AppArmor block, so CI is the first real Ubuntu test. With `JG_SANDBOX_REQUIRED=1` (set in CI), a sandbox that does not work fails the test instead of skipping it.
*   **Rationale**: the design requires the probe test.

### Git and the recorder (step 3)

#### 10. `./crates/jg-service/src/git.rs` (Create)

*   **Proposed Changes**:
    - Every git command that the service runs uses the `git` program with: `--git-dir` and `--work-tree` given explicitly; `-c core.hooksPath=/dev/null` (`NUL` on Windows); `-c core.fsmonitor=false`; `--no-ext-diff` and `--no-textconv` where they apply; `GIT_PAGER=cat`; `GIT_CONFIG_NOSYSTEM=1`; and the director's name and email from the game repository's git settings as author and committer (see "Commit author"). The service refuses a repository with `extensions.worktreeConfig`.
    - **New repository:** `git init --initial-branch=main --ref-format=files`.
    - **Work folder:** made once per game with `git worktree add <data>/worktrees/<project id>/worker`. For each run, the service runs `git checkout --force -B task/<task>-<run> main` and `git clean -ffdx` there. The build folder is outside it, so the clean keeps the build.
    - **`checkpoint(run, message)`:** `git add -A` and `git commit` in the worktree, by the service.
    - **Merge:** in the worktree, `git merge --no-ff main`; then the merge checks (file 28) and the `EnginePack` check; then in the main checkout `git merge --ff-only task/<...>`, only when the main checkout has no uncommitted change to the files the task touched. Otherwise the merge waits in "Needs you" with "Your edits to these files are not saved in the game yet".
    - **Run logs:** `.jamgoblin/runs/` and `.jamgoblin/chat/` are in the game's `.gitignore`. At the end of each run, the service commits them to the orphan branch `jamgoblin/runs` with plumbing (`hash-object -w`, a temporary `GIT_INDEX_FILE`, `update-index`, `write-tree`, `commit-tree`, `update-ref`), with no checkout. When a clone has no log files, it restores them from that branch.
    - **Done in step 3** (`git::Repo`, `git::Git`, unit tests on temporary repositories). Details that the tests or the plan left open:
      - Each command also clears every inherited `GIT_*` variable, and sets `GIT_TERMINAL_PROMPT=0` and `commit.gpgSign=false`. A director with commit signing on gets unsigned service commits, and no command waits for a prompt.
      - New repositories use `-c init.defaultRefFormat=files`, not `--ref-format=files`. Git 2.45 added both. An older git ignores the setting, and the files format is its only format. Ubuntu 24.04 has git 2.43.
      - The service finds the work folder's git folder in `<common git folder>/worktrees/*/gitdir`, never through the work folder's `.git` file. A test writes a false `.git` file and checks that the service still uses the right folder.
      - When the main checkout is on another branch, the fast-forward moves `main` with `update-ref` and the old value, after `merge-base --is-ancestor`. The director's branch and files do not change.
      - A merge conflict aborts the merge and returns the paths. File 28 decides what happens next.
      - Restore writes only missing files, only `100644` blobs, and only names of one part that end in `.jsonl`, in `.jamgoblin/runs/` and `.jamgoblin/chat/`. It reads `jamgoblin/runs`, or `origin/jamgoblin/runs` in a fresh clone.
      - The test `hooks_never_run` puts failing hooks in `.git/hooks` and in a `core.hooksPath` folder. It fails when the hooks setting is removed.
*   **Rationale**: "agents never write `.git`; the service commits" (design).

#### 11. `./crates/jg-service/src/recorder.rs` (Create)

*   **Proposed Changes**:
    - It takes the driver's events, gives each one the run id and the next `seq`, and pushes it to the subscribed apps.
    - It joins the `text_delta` pieces of one turn into one `message` and writes only that.
    - **Secret removal** before every write: a fixed list of key formats (Anthropic, OpenAI, OpenRouter, GitHub, AWS, Google, PixelLab, ElevenLabs, fal, Suno, private key blocks) and the values of the environment variables that the service holds, replaced with `[removed]`. Keychain values join the list in R2.
    - It appends to `.jamgoblin/runs/<start time>-<run>.jsonl` in the main checkout (the producer chat to `.jamgoblin/chat/<date>.jsonl`) with `jg_store::logs::append`, and records the content hash of each write for the watcher (design).
    - **Done in step 3** (`recorder::Recorder`, `Secrets`, `OwnWrites`). Details:
      - A text piece has the `seq` of the message that will hold it, as in replay mode. Any other event ends the turn first. A `message` from the driver replaces the pieces, because it holds the whole turn.
      - Secret removal also covers text pieces and every text field of an event. PixelLab and Suno have no known key format. So the service also removes the values of its environment variables whose names hold `KEY`, `TOKEN`, `SECRET` or `PASSWORD` (8 characters or more). This covers `PIXELLAB_TOKEN`, `ELEVENLABS_TOKEN` and `FAL_KEY`.
      - The watcher skips a change when the file still has the hash of the service's last write to it. The hash is of the whole file. That is about 1 MB per task log, so the cost is small.
      - Nothing calls the recorder or the git layer yet. Steps 5, 7 and 8 connect them.
*   **Rationale**: the design's run recorder.

### The toolchain (step 4)

#### 12. `./crates/jg-service/src/toolchain.rs` (Create)

*   **Proposed Changes**:
    - **Checks** (once at start, and on `CheckTools`):
      - **git**: on `PATH` and the fixed folders, `git --version`. On macOS, git comes with the Xcode Command Line Tools.
      - **linker**: macOS: `xcode-select -p` succeeds (the Command Line Tools give the linker, the SDK and git). Linux: `cc --version` and the system packages that Bevy needs (`pkg-config --exists alsa libudev`). Windows: the MSVC C++ tools and a Windows SDK, found with `vswhere`.
      - **Rust**: `<toolchain folder>/cargo/bin/rustc --version` matches the template's pinned version, and the needed targets and components (`rustfmt`, `clippy`, `wasm32-unknown-unknown`) are present.
      - **wasm-bindgen**: the version that the template's `Cargo.lock` needs.
      - **bubblewrap** (Linux): `jg_sandbox::check()`.
    - **Install** (`InstallToolchain`), with `InstallProgress` pushes:
      - macOS with no Command Line Tools: run `xcode-select --install` (the OS shows its own dialog), then check again every 10 s.
      - Download `rustup-init` of a pinned rustup version from `static.rust-lang.org/rustup/archive/<version>/<host>/` over HTTPS. Jam Goblin ships its SHA-256 and checks it (the `sh.rustup.rs` script checks nothing). Run it with `-y --no-modify-path --profile minimal --default-toolchain <pinned> -c rustfmt,clippy -t wasm32-unknown-unknown`, with `RUSTUP_HOME`, `CARGO_HOME` and `RUSTUP_INIT_SKIP_PATH_CHECK=yes` set.
      - Download the prebuilt `wasm-bindgen` of the version in the template's `Cargo.lock` and the prebuilt `wasm-opt` (binaryen) from their GitHub releases, check their published SHA-256, and put them in `<toolchain folder>/bin/<tool>-<version>/`.
      - `cargo fetch` for the template, so the first game's first build needs no download.
      - **Windows:** with `-y`, rustup-init skips the C++ tools, so Jam Goblin installs them itself. It shows the Visual Studio Build Tools licence first and asks the director to accept it, then runs `vs_BuildTools.exe --quiet --wait --norestart` with the C++ tools and Windows SDK components. Windows shows its own admin prompt. The download is large (2 to 4 GB, not measured). The exact command is checked in this step.
      - **Linux:** the system packages (Ubuntu: `g++ pkg-config libx11-dev libasound2-dev libudev-dev libxkbcommon-x11-0 libwayland-dev libxkbcommon-dev`; Fedora and Arch lists in the research notes) are installed with `pkexec` and the distribution's package tool. The screen also shows the same command to copy, for systems with no polkit agent.
      - **macOS:** with no Command Line Tools, run `xcode-select --install` (the OS shows its own dialog, no admin password), then check again every 10 s.
      - **Measured in this step:** the first build time and the build folder size of the template on each OS. If the first build is over 5 minutes on the owner's Mac, step 5 adds a prebuilt seed: the install builds the template once, and "Make a new game" copies that build folder (an APFS or reflink copy where it exists) into the new game's build folder. A test must first prove that cargo rebuilds the game crate after a change to the copied game.
    - The install runs outside the run sandbox: it is the service's own work, not an agent's.
    - **Done in step 4** (`toolchain.rs`, protocol `CheckToolchain`, `InstallToolchain`, `Toolchain`, `InstallProgress`, app `models/toolchain.rs`), with these changes:
      - **Downloads** use the system's `curl` with `--proto =https --tlsv1.2`, or `wget --https-only` when there is no `curl` (Ubuntu desktop has no `curl` by default). They use the system's certificates and proxy settings, and add no TLS crate. The service checks the SHA-256 itself.
      - **rustup 1.29.4**, with the SHA-256 of six hosts in the source (macOS, Linux and Windows, x86_64 and aarch64). When `rustup` is there but the pinned toolchain or a part of it is not, the install runs `rustup toolchain install`, `component add` and `target add` instead.
      - **Windows:** `InstallToolchain` carries `accept_build_tools_licence`. When the linker is not ready, the service rejects the command without it. The installer is `https://aka.ms/vs/18/stable/vs_buildtools.exe` (it has no fixed SHA-256, Microsoft signs it), started through PowerShell `Start-Process -Verb RunAs` with VC tools and Windows SDK 28000. Exit code 3010 counts as done. **Not tested yet:** it needs a Windows computer with no Visual Studio. The owner tests it by hand.
      - **macOS:** git at `/usr/bin/git` counts as missing while the Command Line Tools are missing, because that program only opens the install dialog.
      - **Linux:** the distribution comes from `/etc/os-release` (`ID`, `ID_LIKE`): apt, dnf or pacman, with `pkexec`. Another distribution, or a failed `pkexec`, gets the `sudo` command to copy (`linux_packages_command`).
      - The status also carries the bytes in the toolchain folders and in the build folders, for Settings.
      - An install holds the service open, as a client does, so the idle exit cannot stop it.
      - **Moved to step 5**, because they need the template: `wasm-bindgen` and `wasm-opt` (their versions come from the template's `Cargo.lock`), `cargo fetch` for the template, and the first-build measures.
*   **Rationale**: Q16 (owner, 2026-12-21: a script that runs rustup).

#### 13. `./crates/jg-app/src/views/first_run.rs`, `./crates/jg-app/src/views/settings.rs` and `./crates/jg-app/src/words.rs` (Modify)

*   **Proposed Changes**: first run lists the tools (agent CLIs, git, Rust, and on Linux the sandbox) with one "Install" action for the Rust parts and a progress line. Settings shows the same list, the sandbox state ("Agents run in a sandbox" or "Agents are not sandboxed on this computer"), and the folder sizes of the toolchain and the build folders. New words go in `words.rs`.
*   **Rationale**: CUJ 1 (design).

### Template, process pack and `EnginePack` (step 5)

#### 14. `./templates/bevy-2d/` (Create)

*   **Type / Scope**: the Jam Goblin game template, MIT-0, copied into each new game.
*   **Proposed Changes**:
    - `game/`: the game crate from the owner's template (release v2026.12.5, Bevy 0.20.1), with these changes:
      - `state_hash` uses a fixed FNV-1a 64-bit hash, and `replay-hashes.txt` is updated;
      - `rust-toolchain.toml` pins the tested Rust version;
      - `build_rust_deps.sh` and the iOS build use `CARGO_TARGET_DIR` when it is set, instead of forcing `$ROOT/target`;
      - a `web` feature (it turns on Bevy's `webgl2`) and `web/index.html`: the canvas fills the page, audio starts after the first tap or key (browsers block it before), saves use `localStorage` on wasm, and the random seed has an entropy source on wasm;
      - the replay script is not copied: the `EnginePack` runs the replay (file 16);
      - the sample game (`demo/`) stays as the starting point, and the starter tasks replace it.
    - Root files: `.gitignore` (`.jamgoblin/runs/`, `.jamgoblin/chat/`, `.jamgoblin/preview.png`, `game/target/`, `.env`), `art-src/` and `audio-src/` with a `README.md` each, and `game/README.md`.
    - `templates/README.md` lists the source commit of the owner's template.
    - CI copies the template into a temporary game and runs the `EnginePack` check, replay and web export on macOS and Linux (file 34).
    - **Done in step 5**, with these details:
      - The page keeps the game in a portrait box on a wide window. Text was larger than the buttons when the canvas filled the page. A game in landscape changes one line in `index.html`.
      - `debug = "line-tables-only"` for the game and no debug data for its dependencies: the build folder goes from 6.6 GB to about 2 GB.
      - The demo's pictures, sounds and app icons stay (owner, 2026-12-22). The source template does not license them for reuse, so a new game gets usage-rights records that say "placeholder, not for sale". The font's record is sellable (SIL OFL 1.1).
      - These demo files do not count in "Needs you" (owner, 2026-12-22): `AssetEntry::is_demo` finds them by the plan in their record. Usage rights still lists them, and they still block a commercial export. A demo file that changes counts again, because its record is stale.
*   **Rationale**: the engine decision; the template survey (`docs/research/2026-12-21-bevy-toolchain.md`).

#### 15. `./templates/process/` (Create: `pack.toml`, `rules/*.md`, `roles/*.md`, `starter/*.md`, `bevy/<version>/*.md`)

*   **Type / Scope**: process pack 0.1, MIT-0.
*   **Proposed Changes**:
    - `pack.toml`: the version, the departments, the roles (producer, worker), the tools each role gets, and (empty in M2) the review points.
    - `rules/`: the prose rules with stable ids, taken from the owner's template where they are generic (one task per change, small and plain, keys never in output or git, checks open no window and make no sound) and from the design (the director decides taste, scope, money and shipping).
    - `roles/producer.md` and `roles/worker.md`: the role instructions.
    - `starter/`: the starter items that "Make a new game" writes: decision `0001-the-game` (no options; the director describes the game in the chat), and the task templates that the producer uses after that decision: the game plan, the core loop, the title screen, and the first web build.
    - `bevy/0.20/`: the Bevy rules from the owner's template (determinism, `bevy::math::ops`, the clippy rules, `children![]`), a short API reference for 0.20, and the migration guide 0.19 to 0.20. When Jam Goblin moves to a newer Bevy, this folder gets the new guide (Q18).
    - The service builds each session's instructions from: the role file, the rules, the Bevy folder of the game's `engine_version`, and the task file.
    - **Done in step 5**, without the migration guide 0.19 to 0.20: no Jam Goblin game exists on 0.19. The next Bevy version gets one.
*   **Rationale**: the design's process pack, and Q18.

#### 16. `./crates/jg-engine-bevy/` (Create: `Cargo.toml`, `src/lib.rs`, `src/check.rs`, `src/replay.rs`, `src/shot.rs`, `src/web.rs`)

*   **Type / Scope**: library, the Bevy implementation of `EnginePack`. The trait lives in `jg-service` until a second engine exists.
*   **Proposed Changes**: every operation runs cargo from the toolchain folder, with `CARGO_TARGET_DIR` set to the game's build folder, inside the task's run sandbox (file 7), and returns a structured result, not only an exit code.
    - **`scaffold(dest, title, app_id)`**: copies `templates/bevy-2d`, sets `[package.metadata.app] name` and `id`, writes `jamgoblin.toml` and the starter decision, and makes the first commit (file 10).
    - **`check(worktree)`**: in order, stopping at the first failure: `cargo fmt --check`; `cargo clippy --locked --all-targets --features dev_tools -- -D warnings`; the same without the feature; `cargo test --locked`; then `replay`. It returns which stage failed and the first 200 lines of its output. The `--locked` flag means that a new dependency must be in `Cargo.lock`, so the merge check sees it.
    - **`replay(worktree)`**: a Rust port of the template's `replay.sh`: build with `dev_tools`, run seeds 1 to 3 at 30, 60 and 120 frames per second with `GAME_SHOT_SCENE=replay`, compare the frame rates with each other and the hashes with `game/replay-hashes.txt`. The two failures have different messages: "the game is not deterministic" (frame rates differ) and "the game changed" (the hashes differ from the file; the task must update the file if the change is intended).
    - **`screenshot(worktree, scene, size)`**: `GAME_SHOT`, `GAME_SHOT_SCENE` and `GAME_SEED=1`, a PNG in the run's temp folder. It needs a GPU; with no adapter, the result is "No GPU found", not a crash.
    - **`export(worktree, Web)`**: `cargo build --locked --release --target wasm32-unknown-unknown --features web`, then `wasm-bindgen --target web --no-typescript`, then `wasm-opt -Oz`, then a copy of `assets/` and `web/index.html`, into `<data>/exports/<project id>/web/<commit>/`. It returns the folder and its size. (Bevy's own breakout example with all default features is 24.8 MB after `wasm-opt -Oz`. A 2D-only game should be smaller; step 5 measures the template.)
    - **Done in step 5** (`check.rs`, `shot.rs`, `web.rs`, `scaffold.rs`, `run.rs`), with these details:
      - `scaffold` only writes the template's files. `jg-service/src/new_game.rs` writes `jamgoblin.toml`, the starter decision and the usage-rights records, and makes the first commit. `replay` is in `check.rs`. There is no trait yet: the service calls the one engine directly.
      - `wasm-opt` gets no feature flags. With `--all-features` it wrote a module that Chrome refused ("Invalid import kind").
      - `--remap-path-prefix` keeps the author's folder names out of the export. A test searches the `.wasm` for them.
      - **Measured** (M1 Pro, 16 GB): new game to playable web build 3 min 38 s, the first native check build about 4 min, the `.wasm` 36 MB (9.9 MB with gzip). The first build is under 5 minutes, so there is no prebuilt seed.
*   **Rationale**: the design's `EnginePack`; the template has no web export, so M2 adds it.

#### 17. `./crates/jg-service/src/projects.rs` (Modify)

*   **Proposed Changes**: `CreateProject` (scaffold, then open), `Export`, and the per-user project lock (an OS advisory file lock per project id, design). A project that another service holds answers `ProjectBusy`.
    - **Done in step 5** (`new_game.rs`, `builds.rs`, `secret_paths.rs`; protocol `CreateProject`, `Created`, `Export`, `WebBuild`), with these details:
      - The service starts the web build after `CreateProject` and on `Export`. It does **not** build when a project opens: a build runs the project's `build.rs`, so opening a downloaded project must not start one, and Windows has no sandbox. After an open, an earlier export of the current `main` counts as ready.
      - The web build has its own work folder (`<data>/worktrees/<id>/web`) and build folder (`<data>/builds/<id>/web`), so a worker can work at the same time. The last two exports stay in `<data>/exports/<id>/web/<commit>/`.
      - The lock is `<data>/locks/<id>.lock`. A busy project gets a rejection with a sentence, as every other refusal does, and no `ProjectBusy` type.
      - `WebBuild` does not name the run that made the build. Step 8 adds it.
*   **Rationale**: "Make a new game", and the lock (design).

#### 18. `./crates/jg-app/src/preview.rs` (Create) and `./crates/jg-app/src/views/` (Modify)

*   **Proposed Changes**: "Play in browser" on the studio and on a finished build: the app serves the export folder from `127.0.0.1` on a random port, under a random path, with the right content types for `.wasm` and `.js`, and opens the browser. The server stops when the app quits or after 30 minutes with no request. "Make a new game" gets a form: title and folder.
    - **Done in step 5**, the model side: `preview.rs`, and on `AppState` `create_project` (with `creating`; a failure shows as the notice), `build_web` and `play`. `ProjectModel::web_build` is the build state. The views have the controls (`views/director.rs`). A build that is missing or failed still needs a control for `build_web`.
*   **Rationale**: a wasm game does not load from a `file://` page. The service keeps no network port.

### The `jg` tools and the tokens (step 6)

#### 19. `./crates/jg-service/src/tokens.rs` (Create)

*   **Proposed Changes**:
    - **Director token:** 32 random bytes (hex), written at service start, right after the bind and before the first accept, to `<run folder>/director-<hash of the socket name>.token` with mode 0600 in a 0700 folder (on Windows, an owner-only ACL: not done yet; the file inherits the ACL of the user's profile folder). The service deletes it at exit only if the file still holds its own token. Done in step 1. Fixed in step 2: step 1 wrote the token before the bind, so on Windows a second service that lost the bind replaced the token of the service that served, and the app showed "Reinstall Jam Goblin" (Windows shots job). The app now tries again when a service closes without a reply. The app reads it and sends it in `Hello`. Every command except `JgCall` needs it. On Linux the service calls `prctl(PR_SET_DUMPABLE, 0)` at start (through `jg-sandbox`, the only crate with `unsafe`).
    - **Session tokens:** one per run, random, valid until the run ends. A `JgCall` with a session token acts only on that run's project and task.
    - **Session tokens done in step 6, with one change** (`agent_socket.rs`): each run has its own socket, in the run's temp folder, and the token opens only that socket. The run sandbox denies the service's socket to agents (step 2), and that stays so: an agent cannot reach the app's commands at all, with any token. The run's socket takes only `JgTools` and `JgCall`. There is no list of tokens to check: one socket, one run, one token. When the run ends, the service drops the socket, and that closes every connection. The probe test checks both sides: the run's own socket works, the service's does not.
*   **Rationale**: the design's director token.

#### 20. `./crates/jg-mcp/` (Create: binary `jamgoblin-mcp`)

*   **Proposed Changes**: a stdio MCP server built with `rmcp` 3 (features `server`, `macros`, `transport-io`; its licence is checked by `cargo deny`). It reads `JAMGOBLIN_SESSION_TOKEN` and the socket name from its environment, connects to the service with that token, lists the tools, and forwards each call as `JgCall`. It holds no state. From M2 the service copies it into the versioned folder with itself (design).
    - **Done in step 6.** The environment is `JAMGOBLIN_SESSION_SOCKET` and `JAMGOBLIN_SESSION_TOKEN`. The tool list comes from the service (`JgTools`), so the shim knows no tool. The `macros` feature is not needed. A refusal is a tool error, not a protocol error: the agent reads the reason and can correct its call. The copy into the versioned folder comes with file 27 (step 8).
*   **Rationale**: the design's MCP shim.

#### 21. `./crates/jg-service/src/tools.rs` (Create)

*   **Proposed Changes**: the M2 tools, each validated by `jg-domain` rules and then written by the service in the main checkout:
    - `create_task`, `update_task`, `close_task`, `propose_decision`;
    - `request_director` (kind `question` or `write_access`; `write_access` pauses the run, design "Asks" 1);
    - `checkpoint(message)`;
    - `report_check` (the agent reports what it checked; the service's own check still decides the merge).
    - `record_review` and `record_asset` come in M3 and M4.
    - The producer gets every tool except `checkpoint`. A worker gets every tool except `propose_decision`; a worker that needs a decision asks the producer through `request_director`.
    - **Done in step 6**, with these changes and details:
        - The producer has `create_task`, `update_task`, `close_task` and `propose_decision` only. It talks to the director in the chat, so it needs no `request_director`, and it checks nothing, so it has no `report_check`.
        - A worker's `update_task` adds a note to its own task and changes nothing else. Its `report_check` writes the result in the work log of the task.
        - A worker's `close_task` does not set the status. It tells the run's owner, and the service sets the status after the merge (file 28). `write_access` and `question` also go to the run's owner, which writes the ask and pauses the run (files 24 and 29).
        - A new game has the open decision 0001, "The game", with no options. `propose_decision` with `decision: "0001"` gives it options. Only the director decides, with `Decide`. Step 7 starts a producer turn after `Decide`.
        - `create_task` and `update_task` refuse a task that waits for itself, also through other tasks.
        - Keys are removed from every argument before anything is written.
        - A test compares the tool sets in `templates/process/pack.toml` with the service's.
*   **Rationale**: the design's `jg` tools.

### Claude Code and the producer (step 7)

#### 22. `./crates/jg-drivers/` (Create: `src/lib.rs`, `src/claude.rs`, `src/session.rs`)

*   **Proposed Changes**:
    - **`AgentRuntime`**: `start(SessionSpec) -> EventStream`, `send`, `cancel`, `capabilities`, `check_install` (design). `SessionSpec` holds the role, the working folder, the instructions file, the model and effort, the MCP config, the environment allowlist, and the sandbox spec.
    - **Claude Code**: `claude -p --input-format stream-json --output-format stream-json --verbose --include-partial-messages`, with `--session-id` (or `--resume`), `--model`, `--effort`, `--append-system-prompt-file`, `--strict-mcp-config --mcp-config <file>`, `--settings <file>` with `sandbox.enabled = false` and the role's tool rules, `--permission-mode bypassPermissions` for workers (the run sandbox is the boundary), and `--tools` without file edits and shell for the producer.
    - **Environment**: built from an allowlist (`PATH`, `HOME`, `LANG`, `TERM`, the tool home variables, `CARGO_HOME`, `RUSTUP_HOME`, `CARGO_TARGET_DIR`, `JAMGOBLIN_SESSION_TOKEN`), plus `DISABLE_AUTOUPDATER=1`, `CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC=1`, `CLAUDE_CODE_DISABLE_CLAUDE_MDS=1` and `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1`. `ANTHROPIC_API_KEY` is never passed (it would replace the subscription).
    - **Settings isolation** (checked in this step): the flags that turn off the user's and the repository's settings, hooks and MCP files while the subscription login still works. The research names `--setting-sources` and `--safe-mode` as candidates. The answer goes into the design.
    - **Mapping**: `system/init` gives `run_started` (session, model, version); `stream_event` text gives `text_delta`; tool use and results give `tool_call` and `tool_result`; `result` gives `usage` and `run_ended`; `rate_limit_event` with `rejected` gives `rate_limited` with `resetsAt`; anything else gives `unknown`.
    - **Cancel and pause**: `SIGINT`, then `SIGTERM` after 5 s, then the reaper (file 8). The exact interrupt message is checked in this step.
    - **Done in step 7** (`Session`, `claude.rs`), checked with Claude Code 2.1.355 on macOS:
        - **Settings isolation:** `--setting-sources=` (empty) with `--strict-mcp-config` and `--disable-slash-commands` keeps the subscription login, and loads no settings, hook, plugin or MCP server of the user or the game. A test game with a hook, an `.mcp.json` and a `CLAUDE.md` proved it: without the flags the hook and the server ran, with them nothing did. `--bare` loses the login. The producer also gets `--restricted`, which keeps its read tools inside the game's folder.
        - **Tools are named, for the worker too.** The CLI's default list has tools that act on the user's account outside the run sandbox (cloud agents, schedules, messages to other sessions). The worker gets `Read`, `Glob`, `Grep`, `Edit`, `Write`, `Bash`, `WebFetch`, `WebSearch` and the `jg` tools.
        - **Interrupt:** `{"type":"control_request","request_id":"...","request":{"subtype":"interrupt"}}` on stdin. The CLI answers with a `result` at once, and the session can resume. After 5 s with no result, the driver kills the run. There is no `SIGINT` step.
        - **What the CLI writes:** only its temp folder (`CLAUDE_CODE_TMPDIR`) and, for a session that can resume, `<config>/projects/<folder>`. The rest of its config folder stays read-only on macOS, so an agent cannot plant a hook in the user's own sessions.
        - **Login refresh:** a keychain write fails in the sandbox unless `~/Library/Keychains` is writable. A refresh that cannot be saved could log the user out, so that folder is writable for a run on macOS. On Linux the login is a file in the config folder, so that folder is writable, without the files that hold settings, hooks and plugins. Not tested: a real refresh during a run, and Linux with a login.
        - **After the result**, the driver closes stdin and gives the CLI 5 s to save its session and exit.
        - **Late text:** with Opus and Sonnet, the CLI holds the text of an answer back when the turn had a tool call, and prints it all at the end. It is not our code and there is no documented setting. So the chat needs a "working" state (`ProjectModel::producer_is_working`).
        - `AgentRuntime` is not a trait yet. Codex (step 9) shows what the two drivers share: `Session` runs both CLIs, and each driver gives it a `Start` (the arguments, the environment, the sandbox, the first lines) and a `Reader` (output lines to events).
        - The price that the CLI prints is not recorded: a subscription does not pay by use.
*   **Rationale**: the design's drivers and the research notes.

#### 23. `./fixtures/_transcripts/claude/` (Create) and `./fixtures/_bin/claude` (Modify)

*   **Proposed Changes**: recorded transcripts (secrets removed) of: a producer turn with a tool call, a worker turn with a shell command and a file edit, a rate limit, an interrupt, an unknown event. The fake `claude` replays the transcript named by `JAMGOBLIN_FAKE_TRANSCRIPT`, and still answers `--version`. Tests run the driver against the fake.
    - **Done in step 7**, without `JAMGOBLIN_FAKE_TRANSCRIPT`: the agent's environment is an allowlist, so the variable would not reach the fake. The fake prints the producer turn, and the driver tests write their own small fakes. The rate limit line is made up from the documented format, because no real limit was reached.
*   **Rationale**: "each driver is tested by replaying recorded transcripts" (design).

#### 24. `./crates/jg-service/src/producer.rs` (Create)

*   **Proposed Changes**: on `SendChat`, the service writes the director's message to the chat log, refreshes the producer brief (`<data>/briefs/<project id>.md`: open decisions, active tasks, recent run summaries, the last 20 chat messages), and starts one producer session with no writes and no shell, in the run sandbox, in the main checkout. The session ends after its turn. One producer session runs at a time per game; a second message waits for the first to end.
    - **Done in step 7**, with these details:
        - The brief goes into the prompt, not into a file. The role, the rules and the starter tasks are the system prompt.
        - All the messages that arrive during a turn go into the next turn together.
        - `Decide` writes the choice, then tells the producer `<title>: <choice>` as a message of the director. Without an agent tool the choice is still written.
        - At a rate limit the turn waits and runs again. A failed turn shows its reason as a `ServiceNotice`.
        - A chat log can have two writers (the running turn and a new message), so the recorder takes a line's index from the file, under one lock. `Subscribe` loads the project again, because the watcher skips the service's own writes.
        - **Added in step 8:** a turn that a quit or a crash cut off starts again when the game opens. After each turn the service commits the tasks and decisions on `main` and saves the logs on `jamgoblin/runs`.
*   **Rationale**: the design's producer (M2).

#### 25. `./crates/jg-app/src/views/chat.rs` and `./crates/jg-app/src/service_client.rs` (Modify)

*   **Proposed Changes**: the chat input sends `SendChat`, and the reply streams from live `text_delta` pushes (the M1 replay path). The client sends the director token in `Hello`. Decision cards call `Decide`.
    - **Done in step 7**, the model side: `AppState::send_chat` and `AppState::decide`. A refusal shows as the notice. The first message of a day, or of a new game, starts the chat log in the model.
*   **Rationale**: the live chat.

### The scheduler (step 8)

#### 26. `./crates/jg-service/src/scheduler.rs` (Create)

*   **Proposed Changes**:
    - It picks the oldest ready task (dependencies done, decisions made) and starts one worker run for it: the work folder on a new task branch (file 10), a run sandbox (file 7), a session (file 22) with the task's instructions.
    - One worker runs per game at a time (R1). A worker and a producer session can run at once.
    - When the worker ends with its task closed, the service merges (file 28). When the check fails, the service starts the same worker session again once with the check output. A second failure moves the task to "Needs you" with the output.
    - **Done in step 8** (`scheduler.rs`, `worker.rs`, `runs.rs`), with these details:
        - The scheduler keeps no list. Each time, it reads the tasks and the run logs. So a crash, a quit, a limit and an answer all go on in the same way: `runs::Past` reads from a run's log what the run does next.
        - One run has one log, also after a pause. The service's own check is in the log as a call of the tool `check`.
        - To open a downloaded game never starts an agent. Work starts only after the director did something in that game on this computer: made it, sent a message, decided, answered or resumed. The mark is the file `<data>/games/<project id>`.
        - A worker that ends its turn without `close_task` gets one more turn. A run that fails stays on its active task as "failed", with the reason, until `ResumeRun`. Then it has two tries again. The other tasks go on.
        - A worker's question becomes an open decision with no options, and the task depends on it. The producer hears about it and gives it options. After `Decide`, the same run goes on with the answer.
        - After the merge the service starts the web build. A build is named by the git tree of `game/`, not by the commit, because the service's own commits of tasks also move `main`. `WebBuild::Ready` names the run that changed the game last.
*   **Rationale**: the design's scheduler.

#### 27. `./crates/jg-service/src/quota.rs` and `./crates/jg-service/src/lifecycle.rs` (Create)

*   **Proposed Changes**:
    - **Quota guard:** on `rate_limited`, every run on that subscription pauses (the driver ends the CLI process, and `run_ended` has the outcome `paused`). The service resumes them after `until`, or after 15 minutes when `until` is unknown. It never changes model or vendor.
    - **Pause and resume:** a paused run holds no process. `ResumeRun` and the quota guard start the CLI again with the saved vendor session (`--resume` or `thread/resume`) in the same worktree.
    - **Quit pauses all runs (Q13):** the app sends `PauseAll` when the director quits. The service pauses every run and exits. The next start resumes runs that were paused by `PauseAll`. A crash of the app is not a quit: the runs go on, and the service does not idle-exit while a run is active.
    - **Versioned folders and drain** (design): on its first launch, a build copies `jamgoblind` and `jamgoblin-mcp` into `<data>/versions/<build>/` and starts them from there. An old service takes no new work, finishes or pauses its runs, and exits when it has no clients and no runs.
    - **Done in step 8** (`lifecycle.rs`; no `quota.rs`), with these details:
        - A limit stops new sessions until its end. A run that works goes on until the vendor stops it too.
        - No new worker run starts while no app is connected. The run that works finishes, and then the service exits. This is also the drain of an old service: a new app never connects to it.
        - After `PauseAll` the service exits as soon as the runs have stopped. With a second app open, `PauseAll` does nothing.
        - Checked with Claude Code 2.1.355 on macOS: from a chat message to a new web build in 9.5 minutes, 6 of them the first compile. A quit in the middle of a run ended the service in 0.5 seconds, and the next start went on in the same session of the agent.
        - `StopRun` is new, for one run. A stopped run waits for `ResumeRun`.
        - The app copies the service into `<versions>/<build>/` in release builds only, because a developer builds the same version again and again. Each service holds a lock in its folder, and at its start it deletes the folders of other builds that no service holds.
        - While an older service holds the project lock, `OpenProject` is rejected with `GAME_IN_USE`, and the app tries again every 2 seconds. There is no `ProjectBusy` push.
*   **Rationale**: the design's quota guard, Q13 and the drain.

#### 28. `./crates/jg-service/src/merge.rs` (Create)

*   **Proposed Changes**: the checks before a merge, on the diff between `main` and the task branch, with rename detection:
    - rejected with no ask: a change under `.jamgoblin/` or to `jamgoblin.toml`, and a symbolic link that points outside the repository;
    - to "Needs you" as one check: changes to `game/Cargo.toml`, `game/Cargo.lock`, other dependency manifests and lockfiles, and `.github/`;
    - to "Needs you" as one check: deleted media files (`art-src/`, `audio-src/`, `game/assets/`) and deleted files that the director added;
    - then the `EnginePack` check (file 16) in the worktree.
    - After the fast-forward, the service takes the `EnginePack` screenshot of `main` and replaces `.jamgoblin/preview.png` in the main checkout: it writes a temporary file, then renames it, so the watcher never reads half a file. A failed screenshot keeps the old preview.
    - **Done in step 8**, with these changes:
        - A change to the game's records is put back, not rejected: the rest of the work is still good.
        - A conflict with `main`, a link that points outside, and a file that the studio would show as broken (for example a picture with no sidecar) go back to the worker as a failed check.
        - An ask is named by a hash of the content. An answer holds until the content changes.
        - Deleted files of the template's demo do not ask.
        - The service moves the usage-rights record of a moved file, and deletes the record of a deleted file.
        - When the director has changes in the same files that are not in a commit, the run fails and names the files. Nothing is overwritten.
*   **Rationale**: the design's merge checks; the studio monitor shows the game as it is on `main`.

#### 29. `./crates/jg-service/src/asks.rs` (Create)

*   **Proposed Changes**: `request_director` with `write_access` writes the `ask` event and pauses the run. `AnswerAsk` writes `ask_answered`; with `allow_once`, the service adds the path to the run's sandbox spec and resumes the session; with `deny`, it resumes the session with the answer. A paused ask survives a drain, an idle exit or a crash, because it lives in the log (design).
    - **Done in step 8**, in `scheduler.rs` and `worker.rs`; there is no `asks.rs`. The path must exist, because the run sandbox opens only a path that exists.
*   **Rationale**: the design's "Asks" 1.

### Codex (step 9)

#### 30. `./crates/jg-drivers/src/codex.rs` (Create)

*   **Proposed Changes**:
    - `codex app-server` over stdio JSON lines, with `CODEX_HOME = <data>/codex` (Jam Goblin's own; the director logs in once more, design).
    - Before each session, the driver writes `trust_level = "untrusted"` for the repository and the worktree into that home's `config.toml`, and the `jg` MCP server under `[mcp_servers.jg]`.
    - `thread/start` with the working folder, the model, `approvalPolicy = "never"`, the sandbox policy `externalSandbox` with network on, and the instructions as `developerInstructions`. `turn/start` carries the effort. `turn/interrupt` cancels.
    - Repository `AGENTS.md` files are turned off (the config key is checked in this step).
    - **Mapping**: `item/agentMessage/delta` gives `text_delta`; `item/started` and `item/completed` give `tool_call` and `tool_result`; `thread/tokenUsage/updated` gives `usage`; `account/rateLimits/updated` and the `turn/completed` error `usageLimitExceeded` give `rate_limited`; anything else gives `unknown`.
    - **Login:** `codex login status` (exit code) gives `RuntimeStatus.logged_in`. Settings has "Log in to Codex", which runs `codex login` with Jam Goblin's `CODEX_HOME` and lets Codex open its own browser page.
    - **Done in step 9** (`codex.rs`, `codex.toml`, and `agents.rs` in the service), checked with Codex 0.179.0 on macOS. The real CLI ran in the run sandbox against a local fake model, because a real turn needs the director's login:
        - **Trust:** without an entry, `thread/start` wrote `trust_level = "trusted"` by itself and used the model of the game's `.codex/config.toml`. The driver sends `untrusted` for the work folder with the thread, not in a file. The token of the run goes the same way, so two runs share one Codex home and no token is on the disk.
        - **What stays out:** `codex.toml` is written to that home before each session. It turns off project and global `AGENTS.md` (`project_doc_max_bytes = 0`), the user's skills in `~/.agents` (Codex loads them with any `CODEX_HOME`), apps, plugins, hooks, subagents, image generation and the tools that ask the user directly. The files and folders that the next session loads always exist and are read-only for the run. Before that, a shell command could plant an `AGENTS.md` for the next session.
        - **The producer** has no shell (`features.shell_tool = false`). No setting turns off Codex's patch tool, so the producer also gets the policy `readOnly`, which refuses each patch. That policy also refuses MCP tools without an approval, so the `jg` server has `default_tools_approval_mode = "approve"`. Codex reads files only with its shell, so this producer cannot read the game's folder. It works from the brief.
        - **Names:** a command is `Bash` and a patch is `Edit` in the run log, because the app has words for these.
        - **Limit:** the turn ends with `usageLimitExceeded`, and `account/rateLimits/updated` says which window is full and until when. A 401 becomes "Codex is not logged in".
        - **Login:** `LogIn` runs `codex login` outside the run sandbox, with Jam Goblin's home. The login is a file there (`cli_auth_credentials_store = "file"`). Only Codex sessions can read that folder. A shell command of such a session can read the login too, the same accepted risk as with Claude Code.
        - **Which tool works:** `UseAgent` sets the director's choice, kept in `<data>/agent-tool`. A login that works also chooses its tool. Without a choice, the first tool that can work is used. When the chosen tool cannot work, nothing runs: Jam Goblin does not change the vendor by itself. A run goes on with a new tool from its work log and `git diff`, without the old session. A new choice also ends the wait for a limit, because the limit was the other subscription's.
        - **Not tested:** a real login, a real turn, Linux and Windows with the real CLI.
        - **Open in the UI:** `ToolsModel::uses`, `ToolsModel::login(runtime)` (`Out`, `Waiting`, `In`, or `None` for no login here), `AppModel::log_in(runtime)` and `AppModel::use_agent(runtime)`. Settings needs "Log in to Codex" and the choice of the tool.
        - **Open (step 7):** on Linux, a file in Claude Code's config folder that does not exist yet (for example `CLAUDE.md`) is not protected, because the sandbox can only protect what exists.
*   **Rationale**: the design (Codex in M2, owner 2026-12-21) and the research notes.

#### 31. `./fixtures/_transcripts/codex/` (Create) and `./fixtures/_bin/codex` (Modify)

*   **Proposed Changes**: the same transcript set as file 23, for Codex.
    - **Done in step 9.** The transcripts come from the real CLI with a fake model. The fake also has `login` and `login status`.
*   **Rationale**: as file 23.

### UI and acceptance (step 10)

#### 32. `./crates/jg-app/src/views/needs_you.rs`, `./crates/jg-app/src/views/department.rs` and `./crates/jg-app/src/models/` (Modify)

*   **Proposed Changes**: "Needs you" shows asks (Allow once, Deny) and the merge checks (new dependencies, deleted files, a failed check after a retry). A running worker card has "Stop" and a paused one has "Resume". The studio characters follow live run events (the M1 replay path). The words come from `words.rs` and follow the studio words (design): "Allow once", never "grant".
    - **Done** in other places: the [new screens](new_screens_plan.md) replaced these views. The notes with Pec show the asks, the checks and the failed work (`views/waits.rs`). A click on the jar of a goblin at work gives "Stop it", and a stopped one gives "Start now".
*   **Rationale**: the live features need controls.

#### 33. `./crates/jg-app/tests/ui.rs` and `./shots-baseline/macos/` (Modify)

*   **Proposed Changes**: a UI test for each new control. The shots of every fixture, plus `ask-waiting`, before and after; the owner approves the changed screens, then `just shots-accept`.
*   **Rationale**: the AGENTS.md rules.

#### 34. `./.github/workflows/ci.yml`, `./justfile`, `./AGENTS.md`, `./Cargo.toml` and `./deny.toml` (Modify)

*   **Proposed Changes**:
    - New crates in the workspace: `jg-sandbox`, `jg-drivers`, `jg-engine-bevy`, `jg-mcp`. New dependencies are added only in the step that uses them.
    - CI: on Linux, enable unprivileged bubblewrap on the runner and run the probe test; on macOS, run the probe test with the GPU probe. Done in step 2 for Linux (`bubblewrap` package, `kernel.apparmor_restrict_unprivileged_userns=0`) and macOS, without the GPU probe. A `template` job on macOS and Linux copies the template into a temporary game, installs the pinned Rust with the install code (file 12), and runs `check`, `replay` and `export(Web)`, with the cargo cache kept between runs. Done in step 5 as `just template <work folder>` and its own workflow, `template.yml`, that runs only when the template, the engine or the install code changes. On macOS its screenshot is the GPU probe. It keeps no game build between runs: that is over 5 GB, and GitHub allows 10 GB for the whole repository.
    - `just probe` runs the probe test with the real CLIs, by hand (they need a login). The owner runs it once per OS before step 8's review point. **Done** as `just probe claude` and `just probe codex <data>/codex` (`jg-drivers/tests/session.rs`): the agent runs one probe script in the run sandbox. Claude Code 2.1.358 on macOS: every probe fails (2026-12-24). Not run yet: Codex, and Linux.
    - AGENTS.md lists the new crates, the new environment variables (`JAMGOBLIN_FAKE_TRANSCRIPT`, the toolchain and build folders) and the `unsafe` rule.
*   **Rationale**: the checks that guard M2.

## Verification Plan

*   **Compilation/Build:** `cargo build --workspace` on macOS, Windows and Linux in CI.
*   **Unit and integration tests** (`just test`):
    - the new events, the asks in the snapshot, and the protocol 1 frames;
    - the sandbox probe test on macOS and Linux (file 9);
    - the git layer on a temporary repository: worktree, checkpoint, merge with a failed check, merge with a dependency change, the runs branch written and restored;
    - the recorder: deltas joined, secrets removed;
    - each driver against its fake CLI and transcripts;
    - the tools: a session token cannot act on another run or project; a connection with no token is closed; a session token cannot send `Decide`;
    - the service end to end with the fake CLIs: new game, chat, a task created by the producer, a worker run, a merge, a web export.
*   **Template:** the CI `template` job (file 34).
*   **Static analysis and linting:** as M1, plus `unsafe` only in `jg-sandbox`.
*   **Test coverage:** `jg-domain` and `jg-store` keep 85%. `jg-sandbox`, `git.rs`, `merge.rs` and `tools.rs` get 85% each, measured on Linux. Measured on macOS on 2026-12-24 (`cargo llvm-cov -p jg-service -p jg-sandbox`): `jg-sandbox` 89% and 93%, `git.rs` 96%, `merge.rs` 97%, `tools.rs` 89%.
*   **E2E and visual:** the shots of every fixture; the owner approves the changed screens.
*   **Acceptance (owner, macOS):** from a fresh Jam Goblin home:
    1. install Rust from the first-run screen;
    2. make a new game and describe it in the chat;
    3. answer the producer's first decision;
    4. let the worker runs finish with Claude Code, then again with Codex in a second game;
    5. play the web build in the browser.

    **Trial run by an agent (2026-12-24, macOS):** the real Claude Code made one game from one idea, through the service and with no hand on the code. The first playable version came 16 minutes after the idea, with the first Bevy build. Six tasks gave six versions, and all six checks passed at the first try. A note on a point in the game, a choice between two ways, and going back and forward also worked. The run found four faults, all fixed: here-documents in the agent's shell, names on the parts of a thing, an empty world in the browser (`just web-check` now looks at it in CI), and buttons that did not grow with the screen. Codex did not make a whole game yet: it needs the owner's login.

    **The owner's first game (2026-12-24, macOS, Claude Code):** it worked. The first version came 10 minutes after the start, with the game tools already installed, and four tasks gave four versions. The owner found three faults, all fixed: screens that came suddenly, pictures that ran out of their tiles in Parts, and no clear word about who works and what waits. The logs showed two more things: a game that an agent started without cargo waited forever for its files (fixed), and the goblins stop when the computer sleeps (a closed lid made one run 70 minutes long). The second game, with Codex, is left. On 2026-12-25 the owner approved the screens, and the [speed test](new_screens_plan.md) passed: 60 pictures each second.

    M2 is done when the owner plays both web builds and approves the screens. The measures written down for later: the time from "Make a new game" to the first web build, the number of rescues by the owner, and the first-try check pass rate (design, Future Improvements).

## Answered questions (owner, 2026-12-21)

1. Rust in Jam Goblin's own folders, about 600 MB more: yes.
2. Web preview from the app on `127.0.0.1`: yes.
3. The producer creates tasks without the director: yes.
4. Commit author: the director, never Jam Goblin (see "Commit author").
5. A failed check: one automatic retry, then "Needs you": yes.
6. Windows: install the VS Build Tools.
7. Work folder: the owner left it to the plan. One fixed work folder per game, with one build folder.
8. The demo files that the owner made with PixelLab and ElevenLabs stay in the template (2026-12-22).
