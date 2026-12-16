# Jam Goblin

*   **Author:** Peter
*   **Status:** Draft
*   **Date:** 2026-12-16
*   **Predecessor:** [concepts_brief.md](./concepts_brief.md), [research_findings.md](./research_findings.md)
*   **Scope of this document:** the architecture, goals and user journeys of the whole product (stages R1 to R4), and a file-by-file implementation plan for **Milestone 1 (M1)** only. M1 is the domain crate (project format and event log) plus the desktop UI running on seed data. Later milestones get their own detailed plans.

--------------------------------------------------------------------------------

## Overview

Jam Goblin is a free, open-source desktop app for macOS, Windows and Linux. A person with no coding or game-development experience uses it as the **director** of an AI game studio. The app shows the studio: departments for art, music, story and code, a general chat with a producer, and one queue of decisions that only the director can make. AI agents do the work, and the result is a finished Godot game plus a promo website and a trailer.

Agents run on the user's own AI subscriptions. The app starts each vendor's official, unmodified command-line tool (Claude Code, Codex), and that tool keeps the login. Users can also use API keys or OpenRouter. Media comes from MCP servers (PixelLab, fal, ElevenLabs, Suno, Blender).

The app is written in Rust with GPUI and GPUI Kit 1.0. The game project is a git repository, and that repository is the single source of truth. The app reads it, runs the process on it and shows it. It does not keep a separate copy of the truth.

## The Problem

**The need.** A game needs code, art, story, music, sound, voice and game feel. Today a person who cannot code can ask an AI agent for a game, but the result is usually a working prototype that does not feel good, does not look consistent, and cannot be sold. Public tests support this:
- On GameCraft-Bench, the best agent completes only 41.5% of whole-game tasks.
- Agents build mechanics but fall short on presentation.
- Visual feedback raises success by about 11 points.

**What is missing is steering, not raw model power:**
- someone has to decide the pitch, the look and the scope;
- someone has to check each step with fresh eyes;
- someone has to keep track of the usage rights of every asset;
- someone has to say when a thing is good enough.

**What exists today.** The owner's Bevy template writes this steering down as rules for one coding agent: gates, one task per commit, independent second readers, an asset ledger, and review pages. But it is a repository of text rules, and it is used from a terminal. A person who cannot code cannot run it. General agent GUIs (T3 Code, pixel-agents) make agents visible, but they know nothing about games: no departments, no asset rights, no playtests, no export.

**The proposed solution.** Turn the steering process into a desktop studio:
- Plain Rust code runs the process: tasks, decisions, reviews, checks and builds.
- The director sees only the decisions that belong to them.
- Agents do the work through the user's own subscriptions.
- Every step is visible as studio activity, not as terminal output.
- As models improve, the same studio makes better games with no change to the process.

## Goals

**Product goals (R1 to R4)**

1.  **Idea to shared game with no terminal.** A person who cannot code goes from an idea to a playable web build that they can share, without opening a terminal or a code editor. Measured on the owner (R1), then on a friend who cannot code (R3). Tracked per game:
    - hours to the first playable build;
    - how many times a programmer had to step in;
    - how many decisions were passed with no help;
    - money spent;
    - how often a check passes on the first try.
2.  **The director decides only what is theirs.** The director is asked only about taste, scope, money and shipping. Every other check runs on its own and reaches the director only through the "needs you" queue.
3.  **Subscriptions without touching logins.** Agents run through the vendor's unmodified CLI, which holds the login. Jam Goblin never reads, stores or forwards a subscription token. API keys (stored in the OS keychain) and OpenRouter are the other path.
4.  **Usage rights for every asset.** Every generated or imported file has a usage-rights record: provider, plan, evidence and date. A commercial export is blocked while any asset has unknown rights or rights for non-commercial use only. The director sees a "sellable" or "placeholder" badge when the asset is made, not at export.
5.  **Independent review.** At fixed points (pitch, start and end of each milestone, each task, each style guide), a reviewer with no conversation history and read-only tools checks the work. The app, not the agent, enforces the read-only limit.
6.  **The repository is the truth.** All project state lives as files in the game's git repository: decisions, tasks, usage rights, sidecars, event logs and `jamgoblin.toml`. Any app database is a cache that can be deleted and rebuilt.
7.  **Survives limits and crashes.** When a subscription limit is reached, a CLI crashes or the app quits, work pauses with its state saved. It resumes later from the repository. No work is silently lost or silently downgraded to a weaker model.
8.  **Native-feeling, fast, light desktop app.** These targets are proposed, for the author to confirm:
    - cold start to the first frame in under 1 second on an Apple Silicon Mac;
    - idle memory under 200 MB with one project open;
    - smooth 60 fps scrolling of a 10,000-item list or tree.
    The app uses the system menu bar, context menus, file dialogs, notifications and window chrome.
9.  **Cross-platform from day one.** Every commit builds and runs the automated tests on macOS, Windows and Linux in CI. macOS is also tested by hand.

**Milestone 1 goals**

1.  **Domain crate.** A Rust crate defines, parses and writes:
    - version 1 of the project format: `jamgoblin.toml`, tasks, decisions, usage-rights rows, asset sidecars and the review record;
    - version 1 of the event log.
    Round-trip tests prove that each file reads back unchanged.
2.  **Seed data through the real parser.** A set of example game repositories with event logs, loaded only through the domain crate. They cover at least these states:
    - a decision waiting;
    - review findings;
    - a failed check;
    - an export blocked by usage rights;
    - a CLI missing;
    - a rate limit reached;
    - an empty new project.
3.  **The studio UI on seed data.** The GPUI app shows these screens from the example repositories, with no agent runs and no network calls:
    - the studio view (departments and their activity);
    - one view per department;
    - the producer chat (streamed from a recorded event log);
    - the "needs you" queue;
    - the task board;
    - asset review with image display and audio playback;
    - the usage-rights view;
    - settings and the first-run screens.
4.  **Screenshot loop.** One command renders every screen of every example repository to PNG files with `gpui_kit::driver`, on all 3 OSes in CI. The owner and agents improve the UI from these images.

## Non-Goals

**For the whole product**

*   **Console builds.** An open-source tool cannot ship console SDKs, which are under NDA. Jam Goblin can make a game ready to port, but the user needs their own approved developer account and devkit.
*   **Holding, storing or routing subscription logins.** Anthropic and Google forbid it.
*   **Reselling AI usage or taking a share of the user's spending.**
*   **Telemetry by default.** Diagnostics leave the machine only when the user sends a bundle by hand.
*   **Strict OS-native controls.** The app has its own look. Native behaviour comes from the system menus, dialogs and window chrome.
*   **A second game engine in v1.** Godot is the only engine. Bevy is dropped. Unity is a candidate for later, not decided.
*   **Google subscriptions.** Google models are reachable only through API keys.
*   **A Bevy-specific or engine-specific model benchmark.** The app tracks first-try pass rates as a quality metric only.
*   **Running the director's game on a phone from the app before R4.**

**For Milestone 1**

*   No real agent runs, CLI drivers, MCP calls or network access by the app or the service. (The studio art is generated at development time by scripts in `tools/art/` and committed.)
*   No Godot install, game build or export.
*   No toolchain installer.
*   No video playback, which is deferred to the trailer stage (R3).
*   No persistence of edits made in the UI. Buttons that would change a project show their intent but do not write files, except where a test needs a write path to prove a round trip.

## Open Questions

*   **Q1. Replay check in Godot.** It is not known whether Godot physics is deterministic. How does the template's seeded replay check work in Godot, or what replaces it?
*   **Q2. Agents running at once.** What is the default number of agents running at the same time on one subscription? Should reviewers run on a second vendor when one is connected?
*   **Q3. Budget caps.** Who sets the per-project and per-task media budgets, and what happens when a cap is reached: pause and ask, or stop the task?
*   **Q5. CLI versions.** Which version ranges of Claude Code and Codex are supported? Is the CLI's auto-update turned off for sessions the app runs?
*   **Q6. Host and target matrix.** Which host OS can build which target? For example, iOS needs a Mac and a paid Apple developer account.
*   **Q7. Audio and video in GPUI.** Audio is planned with rodio or symphonia in M1. How is video played later: the OS player, or an ffmpeg-based player?
*   **Q8. Director access.** Can the director talk to a department directly, or only to the producer? Do they ever see the Godot editor or a terminal?
*   **Q9. Publishing.** Who publishes the game and the website, and to where, when git is hidden from the director?
*   **Q10. Licences.** What are the licences of the `saas-animation` skill, the full GPUI and GPUI Kit dependency tree (some Zed crates are GPL or AGPL), and `godot-mcp`?
*   **Q11. Performance targets.** Are the numbers in Goal 8 the right targets?
*   **Q12. Media metering route.** Agents call media providers through MCP. To enforce budgets (Q3) and stamp usage rights, should the service proxy the providers' MCP servers, or should it offer its own media tools that call the providers' APIs? This decides how much each provider costs to add.
*   **Q13. Service lifetime.** When the director quits the app (not just closes the window), does the service keep running agents in the background until the work is done, or does it pause everything?
*   **Q14. Licence of the app's own art.** The studio characters and rooms are generated art committed in a GPL repository. Which licence covers them (for example CC-BY-SA-4.0, which is compatible one way with GPLv3), and do the output terms of the image, image-to-3D and rigging providers allow it?

## Critical User Journeys (CUJs)

### CUJ 1: First launch and a new game (R1)

*   **Given**:
    - Jam Goblin is freshly installed on a Mac.
    - Claude Code is not installed.
    - The user has a Claude subscription.
*   **When**:
    - The user opens the app and chooses "Make a new game".
    - The app checks the toolchain and offers to install Claude Code and Godot.
    - The user agrees and signs in through Claude Code's own login page.
*   **Then**:
    - The app has created a new game repository from the Godot template with a `jamgoblin.toml`.
    - The first decision ("What game do you want to make?") is waiting in the "needs you" queue.
    - The user never saw a terminal.
    - The app never handled the Claude login.

### CUJ 2: The director makes a decision

*   **Given**: The producer has prepared a decision, for example "pixel art or smooth art", with options and a recommendation.
*   **When**: The director opens it from the "needs you" queue and picks an option, with an optional note.
*   **Then**:
    - The decision is written to the repository with the date and the director's words.
    - The tasks that waited on it move to "ready".
    - The departments show new activity.

### CUJ 3: Review an asset and see its usage rights

*   **Given**: The art department made a character sheet with PixelLab, and the music department made a theme with Suno on a free plan.
*   **When**: The director opens asset review.
*   **Then**:
    - The character shows a "sellable" badge with its provider, plan and date.
    - The theme shows a "placeholder: free plan, not for sale" badge.
    - The director can approve it, reject it, or ask for changes in words.
    - A commercial export is blocked until the theme is replaced or the plan is upgraded and the asset is made again.

### CUJ 4: A subscription limit is reached

*   **Given**: Two agents are working and the Claude plan reaches its limit.
*   **When**: The CLI reports the rate limit.
*   **Then**:
    - Both agents pause, and their task state is saved in the repository.
    - The studio shows "Paused until <time>: plan limit reached" in plain words.
    - No task switches to a weaker model without the director's approval.
    - Work resumes when the limit resets.

### CUJ 5: Chat with the producer

*   **Given**: A playtest build exists and the director thinks the jump feels heavy.
*   **When**: The director writes "the jump feels heavy" in the general chat.
*   **Then**:
    - A short producer session starts with the current state loaded from the repository.
    - It answers, and creates or changes a task ("tune jump arc") through the app's tools.
    - It ends.
    - The new task appears on the board and in the code department.

### CUJ 6: The owner improves the UI from screenshots (M1)

*   **Given**: The example repositories and the M1 app are checked out.
*   **When**: The owner or an agent runs the screenshot command.
*   **Then**:
    - A PNG file exists for every screen and every example state, on each OS in CI.
    - A change to a screen shows up as a changed image that the owner can review.

## Technical Plan (Architecture)

### Decisions taken while drafting (2026-12-16)

| Topic | Decision by author |
|---|---|
| Process model | The GPUI app plus a local background service. The service owns agents, the scheduler and watchers. The app is a client over a versioned local socket. |
| Task and decision files | One Markdown file per item, with a TOML header. The service validates every file on read. A broken file is reported as a failed check, not repaired by guessing. |
| Event log | Full JSONL transcripts are committed in the game repository. Secrets are removed before writing. |
| How agents change state | Through an MCP server that the service runs. The service validates each call before it writes a file. |
| Licence | Jam Goblin is GPL-3.0-or-later. Everything Jam Goblin copies into a user's game (Godot template, process pack, helper scripts) is MIT-0, so games owe nothing. |
| Visual direction | An illustrated studio: one character per department, animated by real agent activity. Every department also shows its status as plain text. |
| Character animation | Raster sprite frames, swapped on a timer. The frames are rendered from Blender: a key image from an image model, an image-to-3D mesh, an auto-rig, animated loops, and a stylised shader. Every frame is a render of the same model, so there is no drift between frames. |

### Components

```text
 ┌──────────────────────────── user's computer ─────────────────────────────┐
 │                                                                           │
 │  ┌───────────────┐   local socket    ┌─────────────────────────────────┐  │
 │  │ Jam Goblin    │  (protocol v1:    │ jamgoblind  (background service) │  │
 │  │ app (GPUI)    │◄─ events ─────────│                                 │  │
 │  │               │── commands ──────►│  project store ── watcher       │  │
 │  │ studio, chat, │                   │  scheduler ── process pack      │  │
 │  │ needs-you,    │                   │  quota guard ── worktree manager│  │
 │  │ tasks, assets │                   │  run recorder (event log)       │  │
 │  └───────────────┘                   │  MCP endpoint (jg tools)        │  │
 │                                      └──┬──────────┬──────────┬────────┘  │
 │                                         │ spawns   │ spawns   │ spawns    │
 │                         ┌───────────────▼─┐ ┌──────▼──────┐ ┌─▼────────┐  │
 │                         │ agent runtimes  │ │ engine pack │ │ installer│  │
 │                         │ Claude Code CLI │ │ Godot CLI   │ │ (later)  │  │
 │                         │ Codex app-server│ │ (later:     │ └──────────┘  │
 │                         │ ACP agents      │ │  Unity?)    │               │
 │                         └───────┬─────────┘ └─────────────┘               │
 │                                 │ MCP (stdio shim → service socket)       │
 │                                 │ MCP (remote): PixelLab, fal,            │
 │                                 │   ElevenLabs, Suno; local: Blender      │
 │                                                                           │
 │  game repository (git): jamgoblin.toml, .jamgoblin/, game/, site/, ...    │
 └───────────────────────────────────────────────────────────────────────────┘
```

**The Rust workspace has these crates:**

| Crate | Kind | What it does |
|---|---|---|
| `jg-domain` | library | The project format and event log, v1. Types, parse, validate, write, and the rules (for example "a task can start only when its dependencies are done"). No I/O except reading and writing files. No UI, no network. |
| `jg-protocol` | library | The messages between the app and the service: commands, events, snapshots, and the version handshake. Uses only types from `jg-domain`. |
| `jg-service` | binary `jamgoblind` | Opens projects, watches files, records runs, serves the protocol, and later runs the scheduler, drivers and MCP endpoint. |
| `jg-app` | binary `jamgoblin` | The GPUI desktop app. It talks only to the service, through `jg-protocol`, and never reads a project file itself. |
| `jg-mcp` | binary `jamgoblin-mcp` (later milestone) | A small stdio MCP server that each agent CLI starts from its MCP config. It forwards tool calls to the service socket with the session's token. |
| `jg-drivers` | library (later) | One driver per agent runtime behind the `AgentRuntime` interface. |
| `jg-engine-godot` | library (later) | The Godot implementation of the `EnginePack` interface. |

The app and the service ship together in one installer, with the same version. In M1, only `jg-domain`, `jg-protocol`, `jg-service` and `jg-app` exist.

### The service and the protocol

*   **Start.** The app looks for the service socket. If no service answers, the app starts `jamgoblind` from its own bundle. The service runs once per user. It serves several open projects and several app windows. Whether it keeps working after the app quits is open question Q13.
*   **Transport.** A Unix domain socket on macOS and Linux (in the user's runtime folder), and a named pipe on Windows. Only the current user can open it. There is no network port.
*   **Framing.** Each message is one length-prefixed JSON object. JSON costs a little speed, but it is easy to read in a debug log and to record in tests.
*   **Handshake.** The first message from each side carries `protocol_version` and the app or service version. If the versions do not match, the app restarts the service from its own bundle. If a matching service still cannot run, the app shows one error with one action.
*   **Shape.** The app sends commands (`open_project`, `subscribe`, `decide`, `send_chat`, and so on). The service answers each one with a result. It also pushes events: a full **project snapshot** when the app subscribes, then small **changes** (task moved, decision waiting, run event appended). The app holds no project state that the service did not send.
*   **One writer.** Only the service writes project files. The app asks for changes through commands. Agents ask through the MCP tools. A file that changes on disk while no service write is in progress (for example a hand edit or `git pull`) is re-read and re-validated. The change is then pushed to every subscribed app.

### The game repository: project format v1

```text
my-game/
├── jamgoblin.toml          # schema_version, process_pack_version, engine, engine_version,
│                           # targets, title, created
├── .jamgoblin/
│   ├── tasks/
│   │   ├── open/0007-tune-jump-arc.md
│   │   ├── active/0005-player-sprite.md
│   │   └── done/0001-the-game.md
│   ├── decisions/
│   │   └── 0003-art-style.md
│   ├── reviews/
│   │   └── 0005/01-second-opinion.md
│   ├── runs/
│   │   └── 2026-12-16T10-42-07Z-r7f3.jsonl
│   └── chat/
│       └── 2026-12-16.jsonl  # producer chat, same event format
├── game/                   # the Godot project (project.godot, scenes, scripts, imported assets)
├── art-src/  audio-src/    # generated and source media; one sidecar .json per file
├── site/                   # promo website (later stage)
└── trailer/                # trailer project (later stage)
```

*   **Why the Godot project sits in `game/`.** Godot imports every file under its project folder. Keeping `.jamgoblin/`, the transcripts and the raw media outside `game/` stops Godot from scanning them. It also keeps Godot's own `.godot/` cache away from Jam Goblin's files.
*   **Task file.** A TOML header between `+++` lines, then a Markdown body.
    - Header fields: `id`, `title`, `status` (open, active, blocked, done), `department` (producer, art, audio, story, code, qa). Audio covers music, sound effects and voice; qa is the second-opinion desk, `milestone`, `depends_on` (task and decision ids), `reviews` (which review points apply), `created`, `updated`.
    - Body sections: Goal, Approach, Notes. Notes holds the dated decision lines and costs.
    - The status is also the folder name. The service moves the file when the status changes, so `git log` follows it.
*   **Decision file.** Header fields: `id`, `title`, `status` (waiting, decided), `kind` (taste, scope, money, shipping), `options` (a list of label and description), `recommendation` (optional; the very first "the game" decision has none, as in the template), `decided_at`, `choice`. The body holds the context. When the decision is made, the director's own words are added under "Director".
*   **Review record.** Header: `task`, `point` (pitch, task, milestone start, milestone end, style), `reviewer_role`, `runtime`, `model`, `verdict` (pass, findings, blocked), `findings_count`. Body: the findings, and what the author changed in reply.
*   **Asset sidecar.** One JSON file next to each generated or imported file. It holds `provider`, `model`, `prompt`, `cost`, `created`, `task`, and a `rights` object with `plan`, `commercial` (yes, no, unknown), `evidence` (how the plan was found) and `terms_url`. The usage-rights view and the export block are computed from the sidecars. There is no separate ledger file to keep in step.
*   **Validation.** A file that does not parse, or that breaks a rule (unknown status, missing dependency, two tasks with the same id), becomes a **failed check** that names the file and the problem. The project still opens, the broken item is shown as broken, and the tasks that depend on it stay blocked.

### Event log v1

One JSON object per line. Every line has `v` (schema version, 1), `ts` (UTC time), `run` (run id) and `seq` (counter within the run).

| `kind` | Extra fields |
|---|---|
| `run_started` | `task`, `role` (worker, reviewer, producer), `runtime`, `runtime_version`, `model`, `effort` |
| `text_delta` | `text` (a streamed piece of the agent's reply) |
| `message` | `role` (agent, director, system), `text` |
| `tool_call` | `tool`, `summary` (short, human-readable), `call_id` |
| `tool_result` | `call_id`, `ok`, `summary` |
| `usage` | `input_tokens`, `output_tokens`, `cost` (when known), `plan_window` (when the CLI reports it) |
| `state` | `state` (working, waiting, paused, done, failed), `reason` |
| `rate_limited` | `until` (when known), `source` |
| `run_ended` | `outcome` (done, failed, cancelled, paused), `reason` |
| `unknown` | `raw` (vendor output the driver did not understand; shown as plain text, never a crash) |

*   **Secrets.** Before a line is written, the service replaces values that match known key formats, and the values of keys from the keychain, with `[removed]`.
*   **Versioning.** A reader accepts lines with a `v` it knows. It shows lines with a higher `v` as `unknown` instead of failing.

### Agents, the producer and the scheduler (later milestones)

*   **`AgentRuntime` interface.** Each driver supports these operations:
    - `start(session)` returns a stream of events;
    - `send(message)`, `cancel()`, `capabilities()` (models, effort levels, MCP injection, read-only mode) and `check_install()` (version in the supported range).
    - Drivers: Claude Code (streamed JSON output), Codex (`codex app-server`), and a generic ACP driver.
    - Each driver is tested by replaying recorded transcripts.
*   **The producer.** Each director chat message starts one short session in the producer role. The service builds its context from the repository: open decisions, active tasks, recent run summaries and the chat so far. The producer answers, changes state only through the `jg` MCP tools, and ends. Nothing stays alive between messages.
*   **Scheduler.** It picks tasks whose dependencies are done and whose decisions are made. It runs each task in its own git worktree and merges finished worktrees one at a time.
*   **Review points.** The process pack defines them. At each point it starts a reviewer session with read-only tools, enforced by the driver's permission settings, not by asking the agent. After the session, it checks with git that the reviewer changed nothing, and reverts and logs any change.
*   **Quota guard.** It limits how many agents run at once (default: open question Q2). On a `rate_limited` event it pauses every run on that subscription, saves state, and resumes after `until`. It never switches model or vendor without a decision from the director.
*   **Process pack.** It ships with the app and has a version. Decisions, task states, review points and reviewer roles live in TOML, and the prose rules live in Markdown with stable ids. The service generates each session's instructions from the pack. `jamgoblin.toml` records which pack version a project uses.
*   **`jg` MCP tools.** `create_task`, `update_task`, `close_task`, `propose_decision`, `record_review`, `record_asset`, `report_check`, `request_director`. Each call is validated by `jg-domain` rules and then written by the service. `jamgoblin-mcp` reads its session token from an environment variable that the driver sets, so the service knows which run made each call.
*   **`EnginePack` interface.** `scaffold`, `check`, `screenshot`, `replay`, `export(target)`. Godot is the only implementation in v1. How `replay` works in Godot is open question Q1.
*   **Media.** Agents use the providers' MCP servers. How spend is metered and how rights are stamped is open question Q12.

### The desktop app (GPUI + GPUI Kit)

*   **State.** One `ServiceClient` entity holds the socket. It turns protocol events into updates of GPUI entities: one `ProjectModel` per open project, and one `RunModel` per visible run. Views read these models and never touch files.
*   **Screens (M1):**
    - **Studio:** an illustrated room with one animated character per department (producer, art, audio, story, code, qa). Each character plays the frame loop of its state (idle, working, waiting, done), chosen from real run events, next to a plain-text status line.
    - **Department view:** that department's tasks, runs and assets.
    - **Producer chat:** a streamed Markdown reply.
    - **Needs you:** a queue of waiting decisions, failed checks and blocked exports.
    - **Task board:** open, active, blocked and done.
    - **Asset review:** images, audio playback with rodio, and usage-rights badges.
    - **Usage rights:** every asset and its rights.
    - **Settings and first run.**
*   **Platform parts.** System menu bar, context menus, file dialogs, notifications and window chrome, through GPUI's platform layer.
*   **Words.** The UI uses the studio words from the brief: Decision, Task, Second opinion and Usage rights. It never says "issue", "gate", "ledger" or "commit".

### Seed data and the screenshot loop (M1)

*   **Fixture repositories.** `fixtures/` holds small game repositories that follow project format v1. Each one is in one named state (for example `decision-waiting`, `export-blocked`). They are real files, so `jg-domain` tests and the app use the same data.
*   **Replay mode.** `jamgoblind --replay <speed>` plays the committed run logs of a fixture back as live events, with their original timing scaled. The UI then shows streaming chat and moving departments with no agent running. This is the same code path that live runs will use.
*   **Screenshots.** A test binary starts the service on each fixture, opens the app, visits every screen with `gpui_kit::driver`, and saves `shots/<os>/<fixture>/<screen>.png`. CI runs it on macOS, Windows and Linux and keeps the images as build artifacts.

## Alternatives Considered

### UI toolkit

#### Alternative A: Tauri 2 or Electron (web UI)

*   **Pros**: Mature web parts for chat, diffs, terminals and media. T3 Code and pixel-agents use this approach. The same UI could later run in a browser.
*   **Cons**: A webview, not a native-feeling app. Electron uses much more memory. Rust needs a sidecar or bindings under Electron.
*   **Reason for Rejection**: Rejected by author: a web wrapper does not meet the native-feeling, fast and resource-efficient requirement.

#### Alternative B: Crux (shared Rust core, native shell per platform)

*   **Pros**: Each OS gets fully native controls. The core is pure and easy to test. It has production users (Proton, Photoroom).
*   **Cons**: It has no UI layer. A desktop app needs 3 separate UIs (SwiftUI, WinUI 3 in C#, and no native Linux shell exists). Every process and file action is a custom effect coded on both sides.
*   **Reason for Rejection**: Rejected by author after research: three UIs is too much work for one developer, and Linux has no native path.

#### Alternative C: nsh.dev (Native Shell)

*   **Pros**: One UI codebase rendered with native views on every OS. Built-in Markdown, list, tree, editor, diff, video and audio widgets. `nsh test` takes screenshots on 3 OSes. It can also reach mobile and the web.
*   **Cons**: 2 months old, with 8 to 25 breaking changes per release and weekly releases. Agents know almost nothing about it. It ships no macOS or Windows theme, so a platform look means two design systems. It has no confirmed production apps, and its maker builds its own desktop product on GPUI.
*   **Reason for Rejection**: Chosen first, then rejected by author after research in favour of GPUI + GPUI Kit, which has a stable 1.x API and ships the developer-tool widgets this app needs.

#### Alternative D: Qt 6 / QML with cxx-qt

*   **Pros**: Closest to a real platform look from one codebase. Large training data, a stable API, and multimedia support.
*   **Cons**: Three languages (QML, C++, Rust) over a 0.x bridge. LGPL dynamic-linking bundles. Branded controls remove the native look anyway.
*   **Reason for Rejection**: Rejected by author: the cost of the stack buys little once the UI has its own look.

#### Alternative E: Slint, React Native (macOS + Windows), Flutter, Avalonia, Compose, Iced, Dioxus Blitz

*   **Reason for Rejection**:
    - Slint is phasing out its native styles.
    - React Native has no Linux support and draws Windows with Composition.
    - Flutter, Avalonia and Compose are not Rust and use more memory (Compose about 500 MB).
    - Iced and Dioxus Blitz are too immature.

### Game engine

#### Alternative F: Bevy (the owner's current template)

*   **Pros**: All Rust code, so agents can read and edit everything as text. WebGPU on the web. The owner knows it well. The template already has a full agent harness: seeded replay, window-free screenshots, mobile projects.
*   **Cons**: 3 breaking releases in 2026, so the models' knowledge goes stale. No mature MCP server, no console path, and no agent benchmark data. A multi-GB toolchain and a slow first build for a user who cannot code.
*   **Reason for Rejection**: Rejected by author after the engine research: Godot fits agent-driven work and non-programmer installs better. Bevy is dropped, not deferred.

#### Alternative G: Unity 6

*   **Pros**: An official CLI and MCP server (GA, free). First-party Claude Code and Codex plugins. About 72% on a Unity agent benchmark. Mobile, console and high-end 3D support.
*   **Cons**: Its terms allow agents only through Unity-authorized interfaces, and Unity can revoke that. It needs an account and a 9 to 30 GB install. Personal may allow only 1 MCP connection (unverified).
*   **Reason for Rejection**: Not chosen for v1 by author. It is recorded as a candidate second engine behind the `EnginePack` interface, not decided.

#### Alternative H: Unreal Engine 5

*   **Pros**: Highest 3D quality. Its licence explicitly allows AI agents. Its official MCP covers Blueprints, materials and tests.
*   **Cons**: The MCP is experimental, with field bugs. Assets are binary, the install is about 70 GB, it is weak at 2D, and its web export is experimental.
*   **Reason for Rejection**: Rejected for v1: it is a poor fit for agent-edited projects and for non-programmer installs.

#### Alternative I: Web stack (three.js or Phaser)

*   **Pros**: Most public vibe-coded games are made this way. Node is the only install. Instant iteration.
*   **Cons**: No console path, and lower 3D quality. A second engine doubles the skills, checks, exports and tests.
*   **Reason for Rejection**: Not chosen for v1. It is a possible later engine for web-only games.

### Architecture (decided while drafting)

#### Alternative J: One process for the whole app

*   **Pros**: The least code and one binary. M1 needs no protocol.
*   **Cons**: Every running agent dies when the window closes or the UI crashes. A web or phone viewer later would need a large refactor.
*   **Reason for Rejection**: Rejected by author in favour of the app plus a local service.

#### Alternative K: One process now, with a boundary ready to split

*   **Pros**: One binary in M1, and a planned path to a service.
*   **Cons**: Hidden coupling tends to creep in before the split. Agents still die with the app until then.
*   **Reason for Rejection**: Rejected by author: the service boundary is built and tested from M1, not later.

#### Alternative L: Pure TOML files for tasks and decisions

*   **Pros**: Exact parsing with no repair logic.
*   **Cons**: Long prose in TOML strings is awkward for agents to write and for people to read. Diffs are noisy.
*   **Reason for Rejection**: Rejected by author in favour of Markdown with a TOML header, which keeps the template's readable tracker.

#### Alternative M: The event log as the source of truth, with derived files

*   **Pros**: Full history, exact replay, and a clean audit trail.
*   **Cons**: Logs conflict in git merges across worktrees. Two forms of the same data must be maintained. Hand edits to derived files are lost.
*   **Reason for Rejection**: Rejected by author: the task and decision files are the truth, and the event log records runs only.

#### Alternative N: Run summaries in the repository, full transcripts local

*   **Pros**: A small repository, and no private prompt text published. Cost and outcome are still in git.
*   **Cons**: A clone or a move loses the detailed history. Two formats must be maintained.
*   **Reason for Rejection**: Rejected by author: the full history travels with the repository. The privacy cost is accepted (see Non-Functional Requirements).

#### Alternative O: Event log outside the repository

*   **Reason for Rejection**: Rejected by author: it breaks the "rebuild everything from the repository" goal for run history and spend.

#### Alternative P: A `jg` shell command for agents

*   **Pros**: Simple, and easy to test and to run by hand.
*   **Cons**: Agents need broad shell permission. Command output is looser than typed tool calls.
*   **Reason for Rejection**: Rejected by author in favour of typed MCP tools that the service validates.

#### Alternative Q: Agents edit the files directly and a watcher validates them

*   **Pros**: No new interface for agents.
*   **Cons**: Agent edits and service writes can collide. Errors are found only after the fact, and reverted edits confuse agents.
*   **Reason for Rejection**: Rejected by author. The watcher still exists, but only to pick up hand edits and `git pull`.

### Product approach

#### Alternative R: A standing producer agent that runs the studio

*   **Pros**: Close to the "studio with a producer" picture, and little code in the app.
*   **Cons**: On a subscription it is one CLI session whose context gets compacted, losing decisions. One crash stops the studio. It cannot hold all the context and still keep reviews independent.
*   **Reason for Rejection**: Rejected by author after the Goldfish review: code runs the loop, and each chat message starts a short producer session.

#### Alternative S: R0 first (a game made with no app) before or next to the UI

*   **Pros**: It tests the core bet, "a non-coder can direct agents to a shippable game", before any app work. The run could also provide real seed data.
*   **Cons**: It delays the UI, which the author ranks as the most important factor for the project's success.
*   **Reason for Rejection**: Rejected by author: UI first on seed data, then test the core bet with real runs.

#### Alternative T: Template plus a skill pack inside the vendor desktop apps

*   **Pros**: Login, streaming and permissions are already solved. Almost no new code.
*   **Cons**: No studio view, no "needs you" queue, and no enforcement of usage rights or reviewer limits.
*   **Reason for Rejection**: Not chosen: it cannot meet Goals 2, 4 and 5.

#### Alternative U: Fork T3 Code

*   **Reason for Rejection**: Rejected: it is Electron, which the author rejected. Its driver code is used as a reference only.

#### Alternative V: A Godot editor plugin instead of an app

*   **Reason for Rejection**: Rejected after review: GDScript is weak at supervising processes, and the Godot editor intimidates people who cannot code.

#### Alternative Z: Studio sprite frames made by an image-edit model

*   **Pros**: The cheapest per frame (about $0.03 to $0.05). It uses the template's tools. Any 2D style is possible, including painterly.
*   **Cons**: Each frame is redrawn, so faces, clothes and proportions drift between frames and the loop wobbles. Smoothness is limited by how many clean frames survive review.
*   **Reason for Rejection**: Chosen first, then rejected by author in favour of rendering every frame from one rigged 3D model in Blender, which removes drift.

#### Alternative AA: Blender for the room only, image-model frames for the characters

*   **Pros**: The room needs no rig, so it is the low-risk use of Blender.
*   **Cons**: The characters keep the drift problem, which is the main risk.
*   **Reason for Rejection**: Rejected by author in favour of full Blender.

### Providers and models

#### Alternative W: Google subscriptions through the Gemini or Antigravity CLI

*   **Reason for Rejection**: Rejected: Google's terms forbid third-party apps from using these logins, and accounts can be suspended. Gemini is available through API keys only.

#### Alternative X: ElevenLabs for music

*   **Reason for Rejection**: Rejected by author in favour of Suno, which sounds more polished. ElevenLabs stays a possible fallback behind one music interface.

#### Alternative Y: An engine-specific model benchmark to pick models per role

*   **Reason for Rejection**: Rejected by author: "the best models perform best". The app tracks first-try pass rates as a quality metric, not to rank models.

--------------------------------------------------------------------------------

## Non-Functional Requirements

*   **Security and privacy**
    *   Subscription logins stay inside the vendor CLIs. The app never reads, stores or forwards them.
    *   API keys are stored in the OS keychain. They are never written to the repository, the event log or a debug bundle.
    *   The service socket is open only to the current user. There is no network port. Each agent session gets its own token, and the service ties every MCP call to that session.
    *   Reviewer sessions are started with read-only tools. A git check after each review reverts and logs any change.
    *   **Accepted risk: public transcripts.** Run logs are committed (author decision). A public game repository publishes prompt text and local paths. The service removes known secrets, but it cannot remove everything private. The app warns the director before the first publish of a repository with run logs.
    *   The Blender MCP can run Python that deletes data. Blender work runs in its own worktree, after a restore point.
*   **Performance and footprint**
    *   App targets are in Goal 8 (pending Q11).
    *   Each agent CLI, MCP server, Godot and Blender runs as its own process. The service kills whole process trees (process groups on Unix, Job Objects on Windows) on cancel or exit.
    *   Blender and the trailer render get an exclusive slot, so only one runs at a time.
    *   Committed transcripts grow the repository. Expected size is a few MB per task; this is not measured yet.
*   **Compatibility, rollout and rollback**
    *   The app and the service ship together with the same version. A mismatch restarts the service from the app's bundle.
    *   `jamgoblin.toml` carries `schema_version`. A newer app migrates a project forward only in its own commit, so a rollback is `git revert`. An older app refuses to open a newer project and names the version it needs.
    *   The process pack version is pinned per project in `jamgoblin.toml`. A new pack applies only when the director accepts the upgrade.
    *   Agent CLIs run only inside their supported version ranges (Q5). Output a driver does not understand becomes an `unknown` event and never a crash.
*   **Licensing**
    *   Every crate in the GPUI and GPUI Kit dependency tree must allow redistribution in an open-source app. Some Zed crates are GPL or AGPL (Q10). A licence check runs in CI.

--------------------------------------------------------------------------------

### Additional Resources

*   [concepts_brief.md](./concepts_brief.md): the brainstorm brief and the Goldfish review.
*   [research_findings.md](./research_findings.md): all research with sources. Sections 2 (subscriptions), 6b (GPUI Kit and the UI survey), 6c (engines), 8 (image models) and 9 (3D sprite pipeline) are the most relevant here.
*   The owner's template `yonson2/bevy_new_mobile_game_2d`: `AGENTS.md`, `docs/fresh-read.md`, `docs/assets.md`, `docs/research/models.md` and `tools/`.
*   GPUI Kit 1.0 docs: application setup, `gpui_kit::driver`, animation and `canvas` (read through Context7, 2026-12-16).
*   T3 Code `docs/internals/` (provider drivers) and pixel-agents (hooks, transcripts, animation driven by activity).

### Future Improvements

*   **Web or phone viewer.** The service boundary lets a later client show the studio on a phone or in a browser.
*   **Second engine.** Unity behind `EnginePack`, if the director wants mobile, console or high-end 3D beyond Godot.
*   **Jam Goblin's own quality numbers.** First-try check pass rate, rescues per game and accept rate per asset, collected from committed run logs. This is a quality metric, not a model benchmark.

--------------------------------------------------------------------------------

## Detailed Implementation Plan (Milestone 1)

Milestone 1 delivers the domain crate, the protocol, a read-only service, the GPUI app with every M1 screen on seed data, the illustrated and animated studio, and the screenshot loop on 3 OSes. It runs no agents and makes no network calls from the app or the service.

### Order of work

Each step ends with `just check` passing. Each step is one or more commits.

1.  **Workspace skeleton:** licence, CI on 3 OSes, `just` commands.
2.  **`jg-domain`** with the format v1 types, then the fixture repositories, then round-trip and fixture tests.
3.  **`jg-protocol` and `jg-service`** (read-only, replay mode), with protocol tests.
4.  **`jg-app`:** the service client, models, navigation and every screen, using placeholder character art (one flat silhouette per department).
5.  **`jg-shots`** and the screenshot job in CI.
6.  **Studio art, in four sub-steps.** Each sub-step ends at a review page that the owner approves before the next one starts.
    - **6a. Model re-check.** Repeat the image, image-to-3D and rigging investigation if the last dated pick in `docs/research/models.md` is older than 14 days.
    - **6b. Style.** Make 4 style candidates. Each candidate is one key image of the producer in a neutral A-pose, made with the generation model, plus one look test: that key image's mesh rendered with the stylised shader. The owner picks one. The choice and the shader settings are written to `docs/art/style.md`.
    - **6c. 3D pipeline pilot.** Follow `research_findings.md` section 9:
      - 3 characters: a painter with a brush, a character in a striped costume, and a goblin creature;
      - 3 image-to-3D models;
      - 2 riggers;
      - 2 loops per character.

      The same pilot compares the two agents on the Blender scripts, Claude Code (Opus 5.5) and Codex (GPT-6.3 Astra). Each agent writes the rig and loop scripts for the same character, and the owner picks the agent for step 6d. The result is written to `docs/art/pilot.md`.
    - **6d. Full production.** 6 characters × 4 loops of 12 frames at 12 fps, plus the room diorama rendered to a background and up to 3 depth layers. Every frame is rendered from the character's rigged model with the shader from `style.md`.
7.  **Wire the sprites into the studio,** then do screenshot rounds with the owner until the owner approves the M1 screens.

### Target Files to Create/Modify

#### 1. `./Cargo.toml` (Create)

*   **Type / Scope**: Cargo workspace manifest.
*   **Proposed Changes**:
    - Members: `crates/jg-domain`, `crates/jg-protocol`, `crates/jg-service`, `crates/jg-app`, `crates/jg-shots`.
    - `[workspace.package]`: `edition = "2024"`, `license = "GPL-3.0-or-later"`.
    - `[workspace.dependencies]` pins:
      - `gpui-kit = "=1.0.0"` (which pins `gpui = 0.3.0`) and `rodio`;
      - `serde`, `serde_json`, `toml`, `time`;
      - `tokio` (rt-multi-thread, net, io-util, time, sync, process, macros) and `notify`;
      - `interprocess` for Unix sockets and Windows named pipes;
      - `thiserror` and `anyhow`;
      - `regex`, for secret removal.
    - Exact versions are chosen at implementation time with `cargo add` and committed in `Cargo.lock`.
    - `[workspace.lints]`: `unsafe_code = "forbid"`, and clippy `pedantic` set to warn.

#### 2. `./rust-toolchain.toml` (Create)

*   **Type / Scope**: Toolchain pin.
*   **Proposed Changes**: The stable channel, the latest at implementation time, written as an exact version. Components: `rustfmt` and `clippy`. This gives every machine and CI runner the same compiler.

#### 3. `./LICENSE` (Create)

*   **Type / Scope**: Licence text.
*   **Proposed Changes**: The full GPL-3.0 text. The README states "GPL-3.0-or-later".

#### 4. `./templates/LICENSE-MIT-0` (Create)

*   **Type / Scope**: Licence text for files copied into users' games.
*   **Proposed Changes**: The MIT-0 text. In M1 the `templates/` folder holds only this licence and a README saying that the Godot template and process pack arrive in later milestones. CI fails if any file under `templates/` carries a GPL header.

#### 5. `./README.md` (Create)

*   **Type / Scope**: Project documentation.
*   **Proposed Changes**:
    - What Jam Goblin is, and that it is in Milestone 1 (seed data only).
    - The requirements: Rust (from `rust-toolchain.toml`) and `just`. For art work only: Python 3.11+ with Pillow, Blender 5.3 or later, Git LFS, and the keys `OPENROUTER_API_KEY` and `FAL_KEY`.
    - The commands from the `justfile`.
    - The licence (GPL-3.0-or-later), and a note that games made with Jam Goblin are not covered by it.

#### 6. `./AGENTS.md` (Create) and `./CLAUDE.md` (Create)

*   **Type / Scope**: Rules for coding agents working on Jam Goblin itself.
*   **Proposed Changes**:
    - `AGENTS.md` holds:
      - the crate map and the dependency rule: `jg-app` never depends on `jg-domain` file I/O, and only the service writes project files;
      - the commands;
      - "`just check` before every commit";
      - "never commit a key";
      - "UI words come from `words.rs`";
      - "screenshots before and after every UI change" (`just shots`);
      - "art is made only with `tools/art/`, and each file keeps its sidecar".
    - `CLAUDE.md` contains one line that imports `AGENTS.md`, so both agent families read the same rules.

#### 7. `./justfile` (Create)

*   **Type / Scope**: Developer commands.
*   **Proposed Changes**:
    - `dev`: run the service in replay mode and the app.
    - `check`: fmt check, clippy with `-D warnings`, all tests, `cargo deny check licenses`, and the fixture validation.
    - `shots [fixture]`: run `jg-shots`.
    - `fixtures-check`: run the domain loader on every fixture and compare with each fixture's `expect.toml`.
    - `art-review`: build the art review page.
    - `art-render <character> [loop]`: run the Blender render script headless for one character.

#### 8. `./deny.toml` (Create)

*   **Type / Scope**: `cargo-deny` configuration.
*   **Proposed Changes**:
    - Allow licences that can be combined with GPL-3.0-or-later: MIT, Apache-2.0, BSD-2/3, ISC, Zlib, MPL-2.0, Unicode-3.0, GPL-3.0-or-later, LGPL.
    - Deny AGPL and unknown licences.
    - This is the CI licence check from the Non-Functional Requirements, and it answers part of Q10 automatically.

#### 9. `./.gitignore` and `./.gitattributes` (Create)

*   **Type / Scope**: Git configuration.
*   **Proposed Changes**:
    - `.gitignore`: `target/`, `shots/`, `tools/art/out/`, `.env`.
    - `.gitattributes` also routes `art-src/**/*.blend`, `*.glb` and `*.fbx` to Git LFS. Final sprite PNGs stay in normal git, so CI never needs LFS.
    - `.gitattributes`: `* text=auto eol=lf` for `*.md`, `*.toml`, `*.json` and `*.jsonl`, so Windows checkouts do not change the bytes that round-trip tests compare. `*.png`, `*.ogg` and `*.wav` are marked `binary`.

#### 10. `./.github/workflows/ci.yml` (Create)

*   **Type / Scope**: CI pipeline.
*   **Proposed Changes**:
    - **Job `check`:** a matrix of `macos-latest`, `windows-latest` and `ubuntu-latest`. It runs `just check`.
    - **Job `shots`** (same matrix): runs `just shots` and uploads `shots/<os>/` as an artifact.
      - Linux runs under `xvfb-run`, with Mesa's software Vulkan driver (lavapipe), so WGPU can render with no GPU.
      - Windows uses the Direct3D 11 software fallback (WARP), if the hosted runner has no GPU.
    - If a software renderer cannot render a screen, the job fails with the screen's name. It does not skip it.

#### 11. `./crates/jg-domain/Cargo.toml` and `./crates/jg-domain/src/lib.rs` (Create)

*   **Type / Scope**: Rust library, the domain crate.
*   **Proposed Changes**:
    - `lib.rs` re-exports the modules below.
    - It defines `pub const SCHEMA_VERSION: u32 = 1` and `pub const EVENT_VERSION: u32 = 1`.
    - Dependencies: `serde`, `toml`, `serde_json`, `time`, `regex` and `thiserror`. No async, no UI, no network.

#### 12. `./crates/jg-domain/src/frontmatter.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - `split(text) -> Result<(header: &str, body: &str), FrontmatterError>`: the header sits between a first line `+++` and the next line `+++`.
    - `join(header, body) -> String`.
    - When only the header changes, the body is written back byte for byte. Errors name the line number.

#### 13. `./crates/jg-domain/src/project.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - `ProjectConfig { schema_version: u32, process_pack_version: String, engine: Engine, engine_version: String, targets: Vec<Target>, title: String, created: Date }`.
    - `Engine { Godot }` and `Target { Windows, Macos, Linux, Web, Ios, Android }`.
    - Parse and write `jamgoblin.toml`.
    - A `schema_version` above `SCHEMA_VERSION` is an error that names the version needed.

#### 14. `./crates/jg-domain/src/task.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - `Task { id: TaskId, title, status: TaskStatus, department: Department, milestone: String, depends_on: Vec<ItemRef>, reviews: Vec<ReviewPoint>, created: Date, updated: Date, body: String }`.
    - `TaskStatus { Open, Active, Blocked, Done }`.
    - `Department { Producer, Art, Audio, Story, Code, Qa }`.
    - `TaskId(u32)`, formatted as 4 digits, and file names `NNNN-slug.md`.
    - Parse and write. `folder_for(status)` returns the folder name for a status.

#### 15. `./crates/jg-domain/src/decision.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - `Decision { id: DecisionId, title, status: DecisionStatus { Waiting, Decided }, kind: DecisionKind { Taste, Scope, Money, Shipping }, options: Vec<DecisionOption { label, description }>, recommendation: Option<String>, decided_at: Option<DateTime>, choice: Option<String>, body: String }`.
    - Validation:
      - a decided decision needs `choice` and `decided_at`;
      - `choice` must match an option label;
      - `recommendation` must match an option label when it is present.

#### 16. `./crates/jg-domain/src/review.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - `Review { task: TaskId, point: ReviewPoint { Pitch, Task, MilestoneStart, MilestoneEnd, Style }, reviewer_role: String, runtime: String, model: String, verdict: Verdict { Pass, Findings, Blocked }, findings_count: u32, body: String }`.
    - Files live at `.jamgoblin/reviews/NNNN/NN-<role>.md`.

#### 17. `./crates/jg-domain/src/asset.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - `Sidecar { provider, model, prompt, cost: Option<Decimal-as-string>, created: DateTime, task: Option<TaskId>, rights: Rights }`.
    - `Rights { plan: String, commercial: Commercial { Yes, No, Unknown }, evidence: String, terms_url: Option<String> }`.
    - `fn badge(&Rights) -> Badge { Sellable, Placeholder, Unknown }`.
    - `fn export_blockers(&[AssetEntry]) -> Vec<AssetEntry>`: every asset whose `commercial` is not `Yes`.
    - A sidecar sits at `<file>.json` next to its file. A media file in `art-src/` or `audio-src/` with no sidecar is a check failure.

#### 18. `./crates/jg-domain/src/event.rs` (Create)

*   **Type / Scope**: Rust module, event log v1.
*   **Proposed Changes**:
    - `EventLine { v: u32, ts: DateTime, run: RunId, seq: u64, event: Event }`.
    - `Event` is a tagged enum on `kind`, with exactly the kinds and fields of the "Event log v1" table in the Technical Plan.
    - `fn parse_line(&str) -> EventLine` never fails on valid JSON. A higher `v` or an unknown `kind` becomes `Event::Unknown { raw }`. Invalid JSON becomes a check failure with the line number.
    - `fn read_log(path) -> Vec<EventLine>` and `fn append(path, &EventLine)`. `append` is used only by tests in M1.

#### 19. `./crates/jg-domain/src/scrub.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - `fn scrub(text: &str, extra_secrets: &[String]) -> Cow<str>`.
    - It replaces with `[removed]`: the known key patterns (OpenAI `sk-`, Anthropic `sk-ant-`, OpenRouter `sk-or-`, fal `Key ...`, ElevenLabs and GitHub tokens, and `Bearer ...` headers), plus every exact string in `extra_secrets`.
    - Applied to every text field before an event is written.

#### 20. `./crates/jg-domain/src/check.rs` and `./crates/jg-domain/src/rules.rs` (Create)

*   **Type / Scope**: Rust modules.
*   **Proposed Changes**:
    - `CheckFailure { file: PathBuf, line: Option<u32>, problem: String }`. `problem` is written in plain words, because the UI shows it.
    - `rules.rs` runs the checks across files:
      - every id is unique;
      - every `depends_on` points to an item that exists;
      - a task's folder matches its status;
      - an active task's dependencies are done or decided;
      - every media file has a sidecar.

#### 21. `./crates/jg-domain/src/snapshot.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - `fn load_project(root: &Path) -> ProjectSnapshot`.
    - `ProjectSnapshot { config: Result<ProjectConfig, CheckFailure>, tasks, decisions, reviews, assets, runs: Vec<RunSummary>, chat: Vec<EventLine>, checks: Vec<CheckFailure> }`.
    - `RunSummary` is computed from a run log: task, role, model, state, outcome, cost and start and end times.
    - A broken file adds a `CheckFailure`. It never stops the load.

#### 22. `./crates/jg-domain/tests/roundtrip.rs`, `./crates/jg-domain/tests/fixtures.rs` and `./crates/jg-domain/tests/events.rs` (Create)

*   **Type / Scope**: Integration tests.
*   **Proposed Changes**:
    - **`roundtrip.rs`:** for every task, decision, review, sidecar and `jamgoblin.toml` in `fixtures/`, parse then write gives the same bytes. Changing only the status keeps the body byte for byte.
    - **`fixtures.rs`:** each fixture loads and produces exactly the checks listed in its `expect.toml` (count and files).
    - **`events.rs`:**
      - each event kind parses;
      - `v = 2` becomes `Unknown`;
      - invalid JSON on line N reports line N;
      - scrub removes each key pattern and leaves ordinary text alone.
    - **Coverage:** `jg-domain` reaches at least 85% line coverage, measured with `cargo llvm-cov` in CI on Linux.

#### 23. `./fixtures/<name>/` (Create, 8 repositories)

*   **Type / Scope**: Seed data. Each one is a small game repository in project format v1, plus an `expect.toml` (the checks the loader must report) and, where needed, a `fixture.toml` (service-level state that no repository can hold).
*   **Proposed Changes**: The fixtures and the states they show:
    - **`new-project`:** `jamgoblin.toml` only, with the first decision ("What game do you want to make?") waiting with no recommendation.
    - **`decision-waiting`:** a mid-milestone project with 6 tasks and an art-style decision waiting with 3 options and a recommendation.
    - **`studio-busy`:** 4 active runs (art, audio, code, qa) with run logs of 2 to 5 minutes, used by replay mode for the animated studio.
    - **`review-findings`:** a task with a second-opinion review whose verdict is `findings`, with 3 findings.
    - **`check-failed`:**
      - one task file with a broken header;
      - one task with a missing dependency;
      - one image without a sidecar.
    - **`export-blocked`:** 5 assets. Two are sellable, one is a free-plan Suno track (`commercial = "no"`) and one has `commercial = "unknown"`. The export view shows the two blockers.
    - **`rate-limited`:** two runs whose logs end with `rate_limited` and `state: paused`.
    - **`cli-missing`:** a normal project, plus a `fixture.toml` with `claude_code = { installed = false }`. The service reports this through `RuntimeStatus` in fixture mode only.
    - Media in fixtures are small: images at most 512 px, audio at most 5 s. Images come from `tools/art/` and audio from `tools/art/tone.py`, each with sidecars.

#### 24. `./crates/jg-protocol/Cargo.toml`, `./crates/jg-protocol/src/lib.rs` and `./crates/jg-protocol/src/frame.rs` (Create)

*   **Type / Scope**: Rust library, the protocol v1.
*   **Proposed Changes**:
    - `pub const PROTOCOL_VERSION: u32 = 1`.
    - **Client to service:** `Hello { protocol_version, client_version }`. `Command { id: u64, body: CommandBody }`, where `CommandBody` is one of:
      - `OpenProject { path }`;
      - `Subscribe { project: ProjectId }`;
      - `Unsubscribe { project }`;
      - `Replay { project, speed: f32, paused: bool }`;
      - `Decide`, `SendChat` and `Approve`, which in M1 answer `Rejected { reason: "read-only in Milestone 1" }`.
    - **Service to client:** `Welcome { protocol_version, service_version }` or `VersionMismatch { expected }`, `Reply { id, result: Ok | Rejected { reason } | Error { message } }`, and `Push(PushEvent)`, where `PushEvent` is one of:
      - `Snapshot { project, snapshot: ProjectSnapshot }`;
      - `Changed { project, change: ProjectChange }`;
      - `RunEvent { project, line: EventLine }`;
      - `RuntimeStatus { runtime, installed, version }`;
      - `ServiceNotice { text }`.
    - `ProjectChange` is one of `TaskChanged`, `DecisionChanged`, `AssetChanged`, `ChecksChanged` or `RunStarted`.
    - `frame.rs`:
      - each frame is a 4-byte little-endian length followed by UTF-8 JSON;
      - the maximum frame is 16 MiB;
      - `read_frame` and `write_frame` are async over `AsyncRead` and `AsyncWrite`.

#### 25. `./crates/jg-protocol/tests/frame.rs` (Create)

*   **Type / Scope**: Unit tests.
*   **Proposed Changes**:
    - Each message type round-trips through a frame.
    - An oversized frame is rejected.
    - A truncated frame returns an error, not a hang.

#### 26. `./crates/jg-service/Cargo.toml` and `./crates/jg-service/src/main.rs` (Create)

*   **Type / Scope**: Rust binary `jamgoblind`.
*   **Proposed Changes**:
    - Arguments: `--socket <path>` (default: the per-user path from `socket.rs`), `--replay <speed>` (default off), `--fixture-mode` (honour `fixture.toml`).
    - It writes logs to the per-user log folder, never to stdout. It exits cleanly on SIGTERM, or on Ctrl-Close on Windows.
    - A second instance that finds a live socket exits with code 0, so only one service runs per user.

#### 27. `./crates/jg-service/src/socket.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - **macOS and Linux:** `$XDG_RUNTIME_DIR/jamgoblin/service.sock`, or `~/Library/Application Support/Jam Goblin/service.sock` on macOS. The folder has mode 0700.
    - **Windows:** the named pipe `\\.\pipe\jamgoblin-<user SID>`, with a security descriptor for the current user only.
    - The module removes a stale socket file left by a dead service.

#### 28. `./crates/jg-service/src/session.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - One task per client connection.
    - The handshake must arrive within 2 s. A version mismatch sends `VersionMismatch` and then closes.
    - It sends commands to `projects.rs` and forwards push events from the project's broadcast channel.

#### 29. `./crates/jg-service/src/projects.rs` and `./crates/jg-service/src/watch.rs` (Create)

*   **Type / Scope**: Rust modules.
*   **Proposed Changes**:
    - **`projects.rs`:**
      - a map from `ProjectId` (a hash of the canonical path) to `OpenProject { snapshot, broadcast::Sender<PushEvent> }`;
      - `OpenProject` loads with `jg_domain::load_project`, and `Subscribe` sends the full snapshot first.
    - **`watch.rs`:**
      - `notify` watches the project root, except `game/.godot/` and `.git/`;
      - changes are grouped for 150 ms;
      - only changed files are reloaded, `rules.rs` runs again, and `Changed` pushes are sent.
    - In M1 no service writes exist, so every change is an outside change.

#### 30. `./crates/jg-service/src/replay.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - For a subscribed project in replay mode, it reads every run log and chat log.
    - It sends each line as `RunEvent` at its original time offset divided by `speed`, and it loops when the logs end.
    - `Replay { paused: true }` stops the clock.
    - This is the code path that live runs will use later: the app cannot tell replay from live.

#### 31. `./crates/jg-service/tests/protocol.rs` (Create)

*   **Type / Scope**: Integration tests that start the real binary on a temporary socket.
*   **Proposed Changes**:
    - The handshake succeeds, and a wrong version gets `VersionMismatch`.
    - `OpenProject` and `Subscribe` on `fixtures/decision-waiting` return a snapshot equal to `load_project`.
    - Editing a task file in a temporary copy of a fixture pushes `TaskChanged` within 1 s.
    - Replay at speed 100 delivers every line of `studio-busy` in order.
    - `Decide` returns `Rejected`.
    - A second service instance exits 0.

#### 32. `./crates/jg-app/Cargo.toml` and `./crates/jg-app/src/main.rs` (Create)

*   **Type / Scope**: Rust binary `jamgoblin`, the GPUI app.
*   **Proposed Changes**:
    - **Dependencies:** `gpui-kit` with the feature `driver` forwarded as the app's own `driver` feature (debug builds only, as the Kit requires), `rodio`, `jg-protocol` and `tokio`.
    - **`main.rs`:**
      - `gpui_kit::application().with_assets(...)`, then `gpui_kit::init`;
      - it creates `ServiceClient` and opens the main window with `gpui_kit::open_window`, which the driver needs;
      - it sets the system menu bar (Jam Goblin, File, View, Window, Help).
    - With `JAMGOBLIN_TIMING=1`, it logs the time from process start to the first painted frame. This measures Goal 8.

#### 33. `./crates/jg-app/src/service_client.rs` (Create)

*   **Type / Scope**: Rust module, the GPUI entity.
*   **Proposed Changes**:
    - It connects to the socket path from `jg-service`'s rules. That logic is copied as a small shared function in `jg-protocol::paths`, so the app does not depend on the service crate.
    - If nothing answers, it starts `jamgoblind` from the app bundle's own folder and retries for 3 s.
    - It sends `Hello`. On `VersionMismatch`, it stops the old service and starts its own once. A second failure shows one error screen with one action ("Restart Jam Goblin").
    - A background reader turns each `Push` into an update of the right GPUI entity.

#### 34. `./crates/jg-app/src/models/project.rs` and `./crates/jg-app/src/models/run.rs` (Create)

*   **Type / Scope**: GPUI entities.
*   **Proposed Changes**:
    - **`ProjectModel`:**
      - holds the latest `ProjectSnapshot`, and applies each `ProjectChange` in place;
      - derives the needs-you list (waiting decisions, check failures and export blockers), tasks by status, and each department's state for the studio.
    - **`RunModel`:**
      - holds the events of one run, joins `text_delta`s into Markdown, and keeps `usage` totals;
      - maps its latest state to a character state: working, waiting (needs the director), done, or idle when no run is active.

#### 35. `./crates/jg-app/src/theme.rs` and `./crates/jg-app/src/words.rs` (Create)

*   **Type / Scope**: Rust modules.
*   **Proposed Changes**:
    - **`theme.rs`:** the Jam Goblin theme on top of GPUI Kit's theme system, in light and dark. Its colours, font and radius come from `docs/art/style.md` once step 6b decides the style. Until then it uses GPUI Kit's defaults.
    - **`words.rs`:** every user-facing string, in one table. It uses the studio words (Decision, Task, Second opinion, Usage rights, Department names) and none of the banned words (issue, gate, ledger, commit). A unit test fails if a banned word appears in the table.

#### 36. `./crates/jg-app/src/studio/mod.rs`, `./crates/jg-app/src/studio/character.rs` and `./crates/jg-app/src/studio/sprites.rs` (Create)

*   **Type / Scope**: GPUI views.
*   **Proposed Changes**:
    - **`studio/mod.rs`:**
      - lays out the room background and 6 department spots, the producer in the centre;
      - each spot is a `Character` view plus a plain-text status line (for example "Working: tune jump arc", "Needs you: art style", "Paused until 14:00");
      - clicking a spot opens that department's view.
    - **`character.rs`:**
      - shows the frame for the current state with `img()`, and advances at 12 frames per second with a GPUI timer, so redraws happen only while a character is visible;
      - on a state change it finishes the current loop, then switches, so there is no cut in the middle of a loop;
      - with "reduce motion" on, it shows frame 1 of each state only.
    - **`sprites.rs`:**
      - loads `assets/studio/manifest.toml` (characters, states, frame counts, size and anchor point);
      - preloads every frame of the visible characters once.

#### 37. `./crates/jg-app/src/views/` (Create: `nav.rs`, `department.rs`, `chat.rs`, `needs_you.rs`, `tasks.rs`, `assets.rs`, `rights.rs`, `settings.rs`, `first_run.rs`)

*   **Type / Scope**: GPUI views.
*   **Proposed Changes**:
    - **`nav.rs`:** a sidebar with the Studio, Needs you (with a count badge), Tasks, Assets, Usage rights and Settings.
    - **`department.rs`:** that department's tasks, its runs (with streamed text), and its assets.
    - **`chat.rs`:** the producer chat. It shows the chat log and streams `text_delta`s with GPUI Kit's streaming Markdown. The input box is visible but disabled in M1, with the tooltip "Available when agents are connected".
    - **`needs_you.rs`:** waiting decisions as cards (options, recommendation, context). Check failures and export blockers appear in plain words with one suggested action each. In M1 the action buttons are disabled.
    - **`tasks.rs`:** a board with Open, Active, Blocked and Done columns, using GPUI Kit's virtual list in each column.
    - **`assets.rs`:** an image grid and an audio list. Audio plays through `audio.rs`. Each asset shows its usage-rights badge.
    - **`rights.rs`:** a table of every asset with provider, plan, commercial status and evidence, plus the "Ready to sell" or "Blocked" summary.
    - **`settings.rs`:** the connected-tools list from `RuntimeStatus`. Claude Code shows "Installed 2.x" or "Not installed".
    - **`first_run.rs`:** the welcome screen, the "Make a new game" button and the tool-check list, shown with the `new-project` and `cli-missing` fixtures.

#### 38. `./crates/jg-app/src/audio.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - Audio playback with `rodio` on its own thread: play, pause and stop, one sound at a time.
    - It reports progress to the asset view 10 times per second.
    - If no output device exists (as on CI runners), it reports "No audio device" and does not panic.

#### 39. `./crates/jg-app/assets/studio/` (Create)

*   **Type / Scope**: Committed art.
*   **Proposed Changes**:
    - **Files:**
      - `manifest.toml`;
      - `room/` (the background and up to 3 layers for depth);
      - `<character>/<state>/NN.png` for 6 characters × 4 states × 12 frames, about 288 frames, transparent PNG, 512 × 512, shown at 256 × 256. The frame rate and count come from `manifest.toml`, so a later change to 24 fps is a data change, not a code change;
      - one sidecar `.json` per character and state (not per frame). It uses the same format as `jg-domain`'s `Sidecar` and lists the full provenance: key-image model, image-to-3D model, rigger, animation source, Blender version, `.blend` file hash and cost. The app's own art follows the rules it enforces.
    - **Licence:** set by open question Q14 before the first public release.
    - Until step 6d, the folder holds one flat placeholder silhouette per character, one frame per state.

#### 40. `./crates/jg-app/tests/ui.rs` (Create)

*   **Type / Scope**: GPUI Kit UI integration tests (headless test windows).
*   **Proposed Changes**:
    - For each fixture snapshot loaded directly into the models, every screen renders without a panic.
    - The needs-you count matches `ProjectModel`'s derived list.
    - The studio shows each department's status text.
    - The disabled M1 buttons are disabled.

#### 41. `./crates/jg-shots/Cargo.toml` and `./crates/jg-shots/src/main.rs` (Create)

*   **Type / Scope**: Rust binary, the screenshot runner.
*   **Proposed Changes**:
    - For each fixture, or one fixture given as an argument:
      - start `jamgoblind --replay 1 --fixture-mode` on a temporary socket;
      - start a debug build of `jamgoblin` with `GPUI_KIT_DRIVER=socket:<path>`;
      - open the fixture.
    - For each screen in a fixed list, it clicks the sidebar entry by label and waits for the window to be idle. The studio waits 2 s more, so animation frames have advanced. It then sends `screenshot shots/<os>/<fixture>/<screen>.png`.
    - It exits non-zero if any screen fails, and names the screen.

#### 42. `./tools/art/` (Create: `image.py`, `to3d.py`, `rig.py`, `review.py`, `pilot.py`, `tone.py`, `models.toml`, `README.md`, and `blender/`)

*   **Type / Scope**: Python 3.11 development tools, adapted from the owner's template `tools/`, plus Blender Python scripts. Dependencies: Pillow and the standard library. The keys come from `OPENROUTER_API_KEY` and `FAL_KEY` in the environment or `.env`, and are never printed.
*   **Proposed Changes**:
    - **`models.toml`:** the dated picks, read by the scripts:
      - key images: `openai/gpt-image-2.6-sunburst` at `high`, through OpenRouter;
      - image to 3D: Tripo H3.5 on fal, with Meshy 7.5 and Seed3D 3.0 as pilot alternates;
      - rig: Hyper3D Rigging on fal, with Tripo rig (v3.0 humanoid, v2.5 non-humanoid) as the alternate;
      - animation: a preset base clip from the rigger, with procedural keyframes on top;
      - drafts: MAI-Image-2.7-Flash.

      Mixamo is not used: it has no API, and its terms ban AI/ML use.
    - **`image.py`:** generate one key image through the OpenRouter images API, in a neutral A-pose, with props as separate images. It writes the PNG and its sidecar.
    - **`to3d.py`:** send a key image to the chosen image-to-3D endpoint on fal, download the GLB into `art-src/studio/<character>/`, and record model, seed, URL, hash and cost in the character's `provenance.toml`.
    - **`rig.py`:** send a mesh to the chosen rigger on fal (bone template: human, quadruped or custom from a text skeleton for the goblin), and save the rigged FBX or GLB and its preset clips.
    - **`blender/` (Blender Python, run headless with `blender -b <file> -P <script> -- <args>`):**
      - `import_clean.py`: import the rigged model, merge loose parts, fix normals, set the scale, and set the origin to the feet;
      - `loops.py`: build the 4 loops (idle, working, waiting, done) from the base clip plus procedural keyframes. Hands use IK onto fixed prop targets (keyboard, brush, desk). Small noise keeps motion alive. The last frame matches frame 0 exactly, so loops close with no seam;
      - `shader.py`: apply the stylised look from `style.md`, built from EEVEE light nodes (Blender 5.3) for toon shading and an inverted-hull outline;
      - `render.py`: fixed orthographic sprite camera, one shared key light, transparent film, 512 × 512, 12 frames per loop, written to `crates/jg-app/assets/studio/<character>/<state>/`;
      - `room.py`: build and render the room diorama to a background and up to 3 depth layers.

      These scripts are the reproducible path. The official Blender Lab MCP is allowed for exploration and API lookup only; every result must end up in a script.
    - **`pilot.py`:** runs the pilot from `research_findings.md` section 9 and writes a CSV with these measures:
      - silhouette overlap (IoU) of each mesh against its key image at the sprite camera;
      - whether the prop is a separate part;
      - first-try rig success;
      - the loop seam (frame 0 against the last frame);
      - render seconds per frame;
      - agent minutes and human fixes per loop, entered by hand.

      Pattern fidelity and skinning defects at the wrist and elbow are rated by people on the review page.
    - **`review.py`:** builds a static HTML page per batch, with key images, mesh turntables, looping sprite previews at 12 fps on light and dark tiles, and approve and reject boxes. It writes the owner's verdict to a JSON file.
    - **`tone.py`:** makes short synthetic audio clips for fixtures, so fixtures need no third-party audio.

#### 43. `./docs/research/models.md`, `./docs/art/style.md` and `./docs/art/pilot.md` (Create)

*   **Type / Scope**: Documentation.
*   **Proposed Changes**:
    - **`models.md`:** dated sections, with the 2026-12-16 investigations (from `research_findings.md` sections 8 and 9) first. The template's rule applies: re-check if older than 14 days before a production batch.
    - **`style.md`:** written in step 6b. The chosen style, its key prompt fragments, its palette, the shader settings and the theme tokens for `theme.rs`.
    - **`pilot.md`:** written in step 6c. The metrics table, the owner's ratings, the chosen image-to-3D model, rigger and agent, and the cost and time per approved loop.

#### 44. Existing planning files (Move)

*   **Type / Scope**: Documentation housekeeping.
*   **Proposed Changes**: `concepts_brief.md` moves to `docs/designs/jam_goblin_brief.md`, and `research_findings.md` moves to `docs/research/2026-12-16-findings.md`. The final design document is written in the finalization step. Links in the design document are updated to match.

### Verification Plan

*   **Compilation/Build:** `cargo build --workspace` on macOS, Windows and Linux in CI.
*   **Unit and integration tests:** `cargo test --workspace`, covering domain round trips, fixture expectations, event parsing, secret removal, protocol frames, service behaviour against the real binary, and UI render tests.
*   **Static analysis and linting:**
    - `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings`;
    - `cargo deny check licenses`;
    - the banned-words test in `words.rs`;
    - the MIT-0 check on `templates/`.
*   **Test coverage requirement:** `jg-domain` at least 85% line coverage (`cargo llvm-cov`). The other crates have no numeric target in M1.
*   **E2E and visual:**
    - `just shots` produces every screen for every fixture on all 3 OSes in CI, kept as artifacts.
    - The owner reviews the macOS images and the running app.
    - M1 is done when the owner approves the screens of all 8 fixtures.
*   **Performance (Goal 8, measured on the owner's Mac):**
    - time to first frame with `JAMGOBLIN_TIMING=1`, cold start, median of 5 runs;
    - idle memory (RSS) of the app and the service after 60 s on `decision-waiting`;
    - frame times while scrolling a task column of 10,000 generated tasks (a temporary fixture made by a test helper), measured with GPUI Kit's FPS overlay (`gpui-fps`);
    - the CPU of the studio with 6 animated characters, which must stay below 5% of one core on Apple Silicon (a proposed target that joins Q11).
*   **Art acceptance:**
    - **Step 6c** is done when `pilot.md` records the choices. The pipeline goes ahead only if at least 2 of the 3 pilot characters each get 2 approved loops, with 2 or fewer human fixes and at most 1 hour of agent time per loop.
    - **If the goblin fails with every rigger,** it gets a scripted custom skeleton, or 2D cut-out animation.
    - **If the pipeline fails the rule,** the owner decides again between this method and image-model frames.
    - **Step 6d** is done when every character and state has a sidecar, and the owner has approved every loop on the review page.

*Drafted with EGM*
