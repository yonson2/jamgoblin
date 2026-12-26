# Jam Goblin

*   **Author:** Peter
*   **Status:** Proposed
*   **Date:** 2026-12-16
*   **Predecessor:** [jam_goblin_brief.md](jam_goblin_brief.md), [2026-12-16-findings.md](../research/2026-12-16-findings.md)
*   **Scope of this document:** the architecture, goals and user journeys of the whole product (stages R1 to R4), and a file-by-file implementation plan for **Milestone 1 (M1)** only. M1 is the project format and event log, a read-only service and its protocol, the desktop UI running on seed data, the screenshot loop, and the studio art (as a parallel track). Later milestones (M2 to M4, listed under Goals) get their own detailed plans.

--------------------------------------------------------------------------------

## Overview

Jam Goblin is a free, open-source desktop app for macOS, Windows and Linux. A person with no coding or game-development experience uses it as the **director** of an AI game studio. The app shows the studio: departments for art, music, story and code, a general chat with a producer, and one queue of decisions that only the director can make. AI agents do the work, and the result is a finished Bevy game (Rust) plus a promo website and a trailer.

Agents run on the user's own AI subscriptions. The app starts each vendor's official, unmodified command-line tool (Claude Code, Codex), and that tool keeps the login. Users can also use API keys or OpenRouter. Media comes from MCP servers (PixelLab, fal, ElevenLabs, Suno, Blender).

The app is written in Rust with GPUI and GPUI Kit 1.0. The game project is a git repository, and that repository is the single source of truth. The app reads it, runs the process on it and shows it. It does not keep a separate copy of the truth.

## The Problem

**The need.** A game needs code, art, story, music, sound, voice and game feel. Today a person who cannot code can ask an AI agent for a game, but the result is often a working prototype that does not feel good and does not look consistent. Public tests point the same way:
- On GameCraft-Bench (Godot, whole games), the best agent completes 41.5% of the tasks, and agents are weakest on presentation.
- On GameDevBench (Godot), visual feedback (screenshots) raises success by about 11 points.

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

**Delivery stages.** The product arrives in 4 stages. Each stage has a first user. The stage R0 from the brief (a game made with no app) was rejected by the author (Alternative S), so the seed data is made by hand.

| Stage | First user | In scope |
|---|---|---|
| R1 | owner | The GPUI app, built and tested in CI on macOS, Windows and Linux. Bevy 2D, from the owner's template (MIT-0), desktop, web and phone export (owner, 2026-12-21, Q19). The Claude Code and Codex drivers (owner, 2026-12-21). Decisions, tasks, the "needs you" queue, review of images and audio. PixelLab and ElevenLabs. Usage rights block a commercial export. The UI is built first on seed data (Milestone 1 is the first part of R1). |
| R2 | programmer friend | The API-key and OpenRouter path, the toolchain installer, Windows and Linux tested by hand, the diagnostics bundle. |
| R3 | friends | 3D (Blender, fal), Suno music, the story department, the promo website and the trailer. |
| R4 | public | Parallel department agents if one agent's speed is the bottleneck. |

Later parts of this document tag a component with its stage when it does not arrive in R1.

**R1 milestones.** R1 is built as a thin slice first: the first playable game comes as early as possible, because the core bet ("a person who cannot code can direct agents to a playable game") is untested. Each later milestone gets its own detailed plan.

| Milestone | Delivers |
|---|---|
| M1 | The project format v0, a read-only service and its protocol, every UI screen on seed data, the screenshot loop, and the studio art (this plan). |
| M2 | The Claude Code and Codex drivers; the run sandbox on macOS and Linux; the producer chat (owner, 2026-12-21: it is how a game starts); the run recorder (secret removal, logs on `jamgoblin/runs`); the minimal `jg` MCP tools; the Bevy `EnginePack` (scaffold from the template, check, web export); the scheduler with one worker; the starter tasks from the process pack; the project lock, drain and versioned service folders. Result: the first playable web build, made from the app. |
| M3 | A second opinion on each planned task that changes code ([M3 plan](m3_plan.md)); format v1, frozen with migrations; desktop and phone export (iOS and Android, from the owner's template). |
| M4 | Paid media through the service (PixelLab, ElevenLabs); usage-rights records and stamping; budgets; the commercial export block. |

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
5.  **Independent review.** At fixed points (pitch, start and end of each milestone, each task, each style guide), a reviewer with no conversation history and read-only tools checks the work. The reviewer works in the folder of the worker, which the run sandbox makes read-only for it, so it cannot change the project. The app, not the agent, enforces this. Only the point "each task" exists today (M3 plan).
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
    - version 0 of the project format: `jamgoblin.toml`, tasks, decisions, usage-rights rows, asset sidecars and the review record;
    - version 0 of the event log.
    Version 0 is unstable: it can change with no migration until the first real project is written (the milestone that adds agents). That milestone freezes it as version 1. Round-trip tests prove that each file reads back unchanged.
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
4.  **Screenshot loop.** One command renders every screen of every example repository to PNG files with `gpui_kit::driver`, on macOS and Windows in CI. The owner and agents improve the UI from these images. (Reduced on 2026-12-17, with the owner's approval: step 1 found that GPUI 0.3 cannot take a screenshot of a real window on Linux. See `AGENTS.md`.)

## Non-Goals

**For the whole product**

*   **Console builds.** An open-source tool cannot ship console SDKs, which are under NDA. Jam Goblin can make a game ready to port, but the user needs their own approved developer account and devkit.
*   **Holding, storing or routing subscription logins.** Anthropic and Google forbid it.
*   **Reselling AI usage or taking a share of the user's spending.**
*   **Telemetry by default.** Diagnostics leave the machine only when the user sends a bundle by hand.
*   **Strict OS-native controls.** The app has its own look. Native behaviour comes from the system menus, dialogs and window chrome.
*   **A second game engine in v1.** Bevy is the only engine (owner, 2026-12-21). Godot was the v1 engine from 2026-12-16 to 2026-12-21 (Alternative F). Unity is rejected (Alternative G).
*   **Google subscriptions.** Google models are reachable only through API keys.
*   **A Bevy-specific or engine-specific model benchmark.** The app tracks first-try pass rates as a quality metric only.

**For Milestone 1**

*   No real agent runs, CLI drivers, MCP calls or network access by the app or the service. (The studio art is generated at development time by scripts in `tools/art/` and committed.)
*   No game engine install, game build or export.
*   No toolchain installer.
*   No video playback, which is deferred to the trailer stage (R3).
*   No persistence of edits made in the UI. Buttons that would change a project show their intent but do not write files, except where a test needs a write path to prove a round trip.

## Open Questions

*   **Q1. Replay check.** Decided with the engine (owner, 2026-12-21): the owner's template already has a seeded replay check in Bevy (seeded RNG streams, one portable `libm`), and Jam Goblin's template keeps it.
*   **Q2. Agents running at once.** What is the default number of agents running at the same time on one subscription? Should reviewers run on a second vendor when one is connected?
*   **Q3. Budget caps.** Who sets the per-project and per-task media budgets, and what happens when a cap is reached: pause and ask, or stop the task?
*   **Q5. CLI versions.** Which version ranges of Claude Code and Codex are supported? Is the CLI's auto-update turned off for sessions the app runs?
*   **Q6. Host and target matrix.** Which host OS can build which target? For example, iOS needs a Mac and a paid Apple developer account.
*   **Q7. Audio and video in GPUI.** Audio is planned with rodio or symphonia in M1. How is video played later: the OS player, or an ffmpeg-based player?
*   **Q8. Director access.** Can the director talk to a department directly, or only to the producer? Do they ever see code or a terminal? Bevy has no editor, so every change to the game goes through an agent.
*   **Q9. Publishing.** Who publishes the game and the website, and to where, when git is hidden from the director?
*   **Q10. Licences.** What are the licences of the `saas-animation` skill, the full GPUI and GPUI Kit dependency tree (some Zed crates are GPL or AGPL)?
*   **Q11. Performance targets.** Are the numbers in Goal 8 the right targets?
*   **Q12. Media metering route.** Every paid media call goes through the service, so it can enforce budgets (Q3) and stamp usage rights. Should the service proxy the providers' MCP servers, or offer its own media tools that call the providers' APIs? This decides how much each provider costs to add.
*   **Q13. Service lifetime.** Decided (owner, 2026-12-21): when the director quits the app, the service pauses every run with its state saved and exits. The next launch resumes. Closing a window does not pause.
*   **Q14. Licence of the app's own art.** The studio characters and rooms are generated art committed in a GPL repository. Which licence covers them (for example CC-BY-SA-4.0, which is compatible one way with GPLv3), and do the output terms of the image, image-to-3D and rigging providers allow it?
*   **Q15. Usage and spend screen.** M1 has no dashboard: the Studio shows a summary row. Which milestone (M2 to M4) adds a screen for subscription use, media spend against the budgets (Q3) and agent time per department, and what does it show first?
*   **Q16. Toolchain install.** Decided (owner, 2026-12-21): from R1, the app installs Rust with a script that runs rustup, then adds the targets that the game's export targets need. Windows also needs the MSVC build tools, and Linux needs system packages (ALSA, udev) that need admin rights; the script asks for them. The first build takes minutes. The M2 plan has the details.
*   **Q17. Build folders and the cargo cache.** Decided (owner, 2026-12-21): each game has one build folder outside the repository, and all runs share one cargo cache. Cargo gives wrong binaries when worktrees with different paths share one build folder (cargo issue 12516), so worker runs use one work folder with a fixed path per game (M2 plan). Every run can write to both, and build scripts run there: an accepted risk, because the merge checks and the service's commits still guard the repository.
*   **Q18. Bevy versions.** Decided (owner, 2026-12-21): games use the latest Bevy, with no director decision. A new game starts on the Bevy version of the current template. When a Jam Goblin update brings a newer Bevy, the service adds an upgrade task to each game. An agent does it with that version's migration guide, which the process pack ships, and the normal checks gate the merge. Models know new Bevy versions poorly, so the process pack also ships an API reference for the current version.
*   **Q19. Mobile in R1.** Decided (owner, 2026-12-21): yes. Phone export (iOS and Android) arrives in M3 with desktop export. iOS still needs a Mac, Xcode and an Apple developer account (Q6).

## Critical User Journeys (CUJs)

### CUJ 1: First launch and a new game (R1 detects tools, R2 installs them)

*   **Given**:
    - Jam Goblin is freshly installed on a Mac.
    - Claude Code is not installed.
    - The user has a Claude subscription.
*   **When**:
    - The user opens the app and chooses "Make a new game".
    - The app checks the toolchain. In R1 it links to the install page of Claude Code and installs Rust with a script (Q16). From R2 it offers to install the agent CLIs too.
    - The user agrees and signs in through Claude Code's own login page.
*   **Then**:
    - The app has created a new game repository from the Bevy template with a `jamgoblin.toml`.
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
    - The same commit gives the same images: each screenshot shows the final state of its example, with the animation clock pinned at a fixed time and times shown in UTC.
    - A change to a screen shows up in a list of changed images, compared by the CI macOS job with the committed baseline, that the owner can review.

## Technical Plan (Architecture)

### Decisions taken while drafting (2026-12-16)

| Topic | Decision by author |
|---|---|
| Process model | The GPUI app plus a local background service. The service owns agents, the scheduler and watchers. The app is a client over a local socket whose name carries the build version. Each build's service runs from its own versioned folder, so an old service is drained, never killed (see "The service and the protocol"). |
| Task and decision files | One Markdown file per item, with a TOML header, at a stable path. The status is a header field only, never a folder. The service validates every file on read. A broken file is reported as a failed check, not repaired by guessing. |
| Event log | Full JSONL transcripts are committed in the game repository, on a separate branch (`jamgoblin/runs`), so a push of the main branch does not publish them. Streamed text pieces are joined into one message per turn before writing. Secrets are removed before writing. |
| How agents change state | Through an MCP server that the service runs. The service validates each call before it writes a file. |
| Licence | Jam Goblin is GPL-3.0-or-later. Everything Jam Goblin copies into a user's game (Bevy template, process pack, helper scripts) is MIT-0, so games owe nothing. |
| Visual direction | An illustrated studio: one character per department, animated by real agent activity. Every department also shows its status as plain text. |
| Character animation | Raster sprite frames, swapped on a timer. The frames are rendered from Blender: a key image from an image model, an image-to-3D mesh, an auto-rig, animated loops, and a stylised shader. Every frame is a render of the same model, so there is no drift between frames. |
| Usage rights | The service keeps one rights record per stamped file in `.jamgoblin/rights/`, keyed by content hash and listing the file's sources. The badge is the worst badge among the sources. Sidecars hold provenance only. This is the owner's template ledger shape. (Stage 9 review.) |
| Milestone order | Thin slice first: M2 makes the first playable game from the app, with the producer chat (moved from M3 by the owner, 2026-12-21); M3 adds reviewers; M4 adds media and usage rights. (Stage 9 review.) |
| M1 screenshots | Taken from each fixture's final state with a pinned animation clock, not from a replay. Replay is a demo mode only. (Stage 9 review; replaces the frozen replay from the Stage 5 review.) |
| Agent permissions | Agents can do everything in their scope by default. Each session runs in a run sandbox (Seatbelt or bubblewrap) that holds the CLI and everything it starts. Agents never write `.git`; the service commits. One ask stops a run (more write scope); new dependencies and deleted files are checked at the merge. Workers reach any host. Every app command needs the director token. Agent mistakes are the main threat, not prompt injection. Native Windows runs agents without a sandbox until R3. (Trust-model session, 2026-12-21; see "Threat model and agent permissions".) |
| Game engine | Rust and Bevy (owner, 2026-12-21). Jam Goblin's game template starts from the owner's Bevy template (MIT-0), with its agent harness: checks, seeded replay, screenshots with no window, and phone projects. This replaces Godot, chosen on 2026-12-16 (Alternative F). |
| Art in Milestone 1 | The art pipeline stays in M1 but runs as a parallel track. The code never waits for it: placeholder loops stand in until the final art lands as a data change. M1 is done when the final sprites are in the app and the owner approves the M1 screens. (Stage 5 review, D1.) |

### Components

```text
 ┌──────────────────────────── user's computer ─────────────────────────────┐
 │                                                                           │
 │  ┌───────────────┐   local socket    ┌─────────────────────────────────┐  │
 │  │ Jam Goblin    │  (protocol v0:    │ jamgoblind  (background service) │  │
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
 │                         │ Claude Code CLI │ │ cargo, Bevy │ │ (R2)     │  │
 │                         │ Codex app-server│ │ (Rust)      │ └──────────┘  │
 │                         │ ACP agents      │ │             │               │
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
| `jg-domain` | library | The project format and event log, v0. Types, parse from text, write to text, and the rules over data in memory (for example "a task can start only when its dependencies are done"). No I/O at all: no files, no UI, no network. |
| `jg-store` | library | Reads a project folder from disk into a `ProjectSnapshot`, and reads and appends log files. Only `jg-service` depends on it (tests may use it as a dev-dependency), so the app has no code to read project files. |
| `jg-protocol` | library | The messages between the app and the service: commands, events, snapshots, the version handshake, and the socket path (`paths`), defined once for both sides. Uses only types from `jg-domain`. |
| `jg-service` | binary `jamgoblind` | Opens projects, watches files, records runs, serves the protocol, and later runs the scheduler, drivers and MCP endpoint. |
| `jg-app` | binary `jamgoblin` | The GPUI desktop app. It talks only to the service, through `jg-protocol`, and never reads a project file itself. |
| `jg-shots` | binary (development only) | The screenshot runner for the M1 screenshot loop. |
| `jg-mcp` | binary `jamgoblin-mcp` (M2) | A small stdio MCP server that each agent CLI starts from its MCP config. It forwards tool calls to the service socket with the session's token. |
| `jg-drivers` | library (M2) | One driver per agent runtime behind the `AgentRuntime` interface. |
| `jg-engine-bevy` | library (M2) | The Bevy implementation of the `EnginePack` interface. |

The app and the service ship together in one installer, with the same version. In M1, only `jg-domain`, `jg-store`, `jg-protocol`, `jg-service`, `jg-app` and the screenshot runner `jg-shots` exist.

### The service and the protocol

*   **Start.** The app looks for the service socket of its own build. If no service answers, the app starts `jamgoblind`. One service runs per user and per build. It serves several open projects and several app windows. In M1 the service has an **idle exit**: it exits 60 s after its last client leaves. Whether it keeps working after the app quits once agents exist is open question Q13.
*   **Transport.** A Unix domain socket on macOS and Linux (in the user's runtime folder), and a named pipe on Windows. Only the current user can open it. There is no network port.
*   **Framing.** Each message is one length-prefixed JSON object. JSON costs a little speed, but it is easy to read in a debug log and to record in tests.
*   **Handshake.** The first message from each side carries `protocol_version` and the app or service version.
    - The socket name carries the build version (for example `service-1.2.1.sock`). The protocol version stays as a check in the handshake.
    - From M2, on the first launch of each build, the app copies its service and MCP shim into `<per-user data>/Jam Goblin/versions/<build>/` and starts them from there. An update replaces only the app; it never overwrites a running service, even on Windows, and old agents keep their own shim.
    - After an update, the new app finds no service at its own socket name and starts its own. It never stops the old one. The old service is **drained**: it takes no new work, finishes or pauses its runs, and exits when it has no clients and no runs. Running agents are never killed by an update. A cleanup step deletes version folders that nothing runs from.
    - From M2, a project is open in only one service at a time. Each service takes a per-user lock (an OS advisory file lock, released if the process dies) for each project it opens. While an old service holds a project, the new app shows "This game is finishing work in the previous version" and opens it when the lock is free.
    - A `VersionMismatch` reply can only come from a damaged install. The app then shows one error with one action.
*   **Shape.** The app sends commands (`open_project`, `subscribe`, `decide`, `send_chat`, and so on). The service answers each one with a result. It also pushes events:
    - a **project snapshot** when the app subscribes, and a new full snapshot after every change to the project's files. There are no partial changes: the snapshot holds only state and log cursors, so it stays small, and a full reload is simpler to get right. Partial changes are added only if profiling shows the need;
    - each **run event** as it happens.
*   **Large data.** Log contents and media bytes are never inside the snapshot. The app asks for them:
    - `ReadLog` returns a page of lines from one run log or chat log, from a given line;
    - `ReadBlob` returns one chunk (at most 1 MiB) of a project file, so images and audio reach the app without the app reading files, and no frame comes near the frame size limit.
*   The app holds no project state that the service did not send.
*   **One writer of project state.** Only the service writes `jamgoblin.toml` and `.jamgoblin/`. Agents write game files and source media in their worktrees. The app asks for changes through commands. Agents ask through the MCP tools. From M2, when the service writes files, it records the content hash of each write, and the watcher ignores a change whose file still has that hash, so it recognises the service's own writes by content, not by timing. Any other change (for example a hand edit or `git pull`) is re-read and re-validated, and a new snapshot is pushed to every subscribed app.

### The game repository: the project format

The format is fixed from version 1 (M3). One number, `SCHEMA_VERSION`, counts for every file here and for the lines of the logs. Each change of a file raises it by one and adds a step to `jg-domain/src/migrate.rs`. `fixtures/_formats/<version>/` holds one small game of each version for ever, and a test opens and moves each one.

```text
my-game/
├── jamgoblin.toml          # schema_version, engine, engine_version, targets, shape,
│                           # title, created
├── .jamgoblin/
│   ├── game-card.toml     # the game in a few lines, from the director's idea
│   ├── tasks/
│   │   ├── 0001-the-game.md
│   │   ├── 0005-player-sprite.md
│   │   └── 0007-tune-jump-arc.md
│   ├── decisions/
│   │   └── 0003-art-style.md
│   ├── reviews/
│   │   └── 0005/01-second-opinion.md
│   ├── rights/
│   │   └── 9f2c1e7a….toml    # one usage-rights record per stamped file, keyed by content hash
│   ├── runs/               # ignored by the main branch; committed to jamgoblin/runs
│   │   └── 2026-12-16T10-42-07Z-r7f3.jsonl
│   ├── chat/               # ignored by the main branch; committed to jamgoblin/runs
│   │   ├── 2026-12-16.jsonl  # producer chat, same event format
│   │   └── notes/<id>/     # picture.png and take.json of a director's note; stays on this computer
│   ├── versions/
│   │   ├── 0003.toml       # one change of the game on main: name, task, run, game tree, state
│   │   └── 0003.png        # ignored; its picture
│   └── preview.png         # ignored; the latest game screenshot from a passed check
├── game/                   # the Bevy game crate (Cargo.toml, src/, assets/, mobile/)
├── art-src/               # generated and source images and models; one sidecar .json per file
├── audio-src/             # generated and source audio; one sidecar .json per file
├── site/                   # promo website (later stage)
└── trailer/                # trailer project (later stage)
```

*   **Why the game sits in `game/`.** Only `game/` is built and shipped. Keeping `.jamgoblin/`, the transcripts and the raw media outside it keeps them out of the build and out of `game/assets/`. The build folder is never in git (Q17).
*   **Task file.** A TOML header between `+++` lines, then a Markdown body.
    - Header fields, one per line in this order:
      - `id`: a task number, written as 4 digits;
      - `title`;
      - `status`: open, active or done. "Blocked" (an open task with a dependency that is not done or decided) and "ready" (an open task that is not blocked) are derived, never stored;
      - `department`: producer, art, audio, story, code or qa. Audio covers music, sound effects and voice. Qa is the second-opinion desk;
      - `milestone`: a milestone of the director's game, not of Jam Goblin;
      - `depends_on`: a list of item references, written `"task:0005"` or `"decision:0003"`. Tasks and decisions have separate number sequences;
      - `created`, `updated`.
    - Body sections: Goal, Approach, Notes. Notes holds the dated decision lines and costs.
    - The path never changes. The status is only the header field, so a status change is a one-line edit that git merges cleanly.
*   **Decision file.** Header fields: `id`, `title`, `kind` (taste, scope, money, shipping), `options` (a list of label and description, and an optional `choice`: the value of `GAME_CHOICE` that makes the game play this way), `after` (optional: the task that puts these ways in the game), `recommendation` (optional; the very first "the game" decision has none, as in the owner's Bevy template), `decided_at`, `choice`. There is no status field: a decision is waiting until `choice` is set. The body holds the context. When the decision is made, the director's own words are added under "Director".
*   **Review record.** Header: `task`, `point` (task), `runtime`, `model`, `verdict` (pass, findings, unfinished), and one `[[findings]]` for each finding with its `weight` (must, could) and `text`. Body: what the reviewer did not look at, or why it did not finish.
*   **Asset sidecar (provenance).** One JSON file, `<media file>.json`, next to each generated or imported source file in `art-src/` or `audio-src/`. It holds `provider`, `model`, `prompt`, `cost`, `created`, `task` and `sources` (the paths of the files it was made from, if any). It holds no rights. An agent may write it.
*   **Rights record (usage rights).** One TOML file per stamped file, at `.jamgoblin/rights/<content hash>.toml`. This is the shape of the owner's template ledger.
    - Fields: `path`, `content_hash`, `sources` (the paths of the source files), `plan`, `commercial` (yes, no, unknown), `evidence` (how the plan was found), `terms_url`, `stamped_by` (service or director) and `stamped_at`.
    - Only the service writes it: when it generates paid media (M4), when the director confirms a hand-made or imported file, and when an agent declares a shipped file in `game/` and its sources through `record_asset`.
    - The badge of a file is the worst badge among its own record and its sources' records. A source with no record counts as unknown.
    - Every media file in `game/` needs a record whose `content_hash` matches the file. The export check walks `game/`, because `game/` is what ships. If a file changes after it was stamped, its hash has no record, and it shows as blocked until the service stamps it again.
    - Agents cannot write `.jamgoblin/` (see the next point), so they cannot forge a stamp. An agent can still declare the wrong sources for a file; this is an accepted risk.
*   **Who writes `.jamgoblin/`.** Only the service, and only in the main checkout. Agents in a task worktree change tasks, decisions and reviews through the MCP tools, which write to the main checkout. The merge step puts back every change to `.jamgoblin/` in a worktree. Asset sidecars are part of the work product, so they stay in the worktree and merge with it. Rights records are written by the service in the main checkout.
*   **Run logs on their own branch.** `.jamgoblin/runs/` and `.jamgoblin/chat/` are ignored by the main branch. The service commits them to the orphan branch `jamgoblin/runs` with git plumbing commands, with no checkout. A push of the main branch does not publish them. When a clone has no log files, the service restores them from that branch. (M2. In M1 the fixtures hold the files directly.)
*   **Validation.** A file that does not parse, or that breaks a rule (unknown status, missing dependency, two tasks with the same id), becomes a **failed check** that names the file and the problem. The project still opens, the broken item is shown as broken, and the tasks that depend on it stay blocked.

### The event log

One JSON object per line. Every line has `v` (the version of the format when the line was written; old lines are never written again), `ts` (UTC time), `run` (run id) and `seq` (counter within the run).

| `kind` | Extra fields |
|---|---|
| `run_started` | `task` (none for producer runs), `role` (worker, reviewer, producer), `runtime`, `runtime_version`, `model`, `effort` |
| `text_delta` | `text` (a streamed piece of the agent's reply). Live only: it is sent over the protocol but never written to a log. At the end of each turn the recorder writes one `message` with the joined text. |
| `message` | `role` (agent, director, system), `text` |
| `tool_call` | `tool`, `summary` (short, human-readable), `call_id`, optional `detail` (the whole command or change, when it says more than `summary`) |
| `tool_result` | `call_id`, `ok`, `summary`, optional `detail` (the whole answer). The recorder cuts a long `detail` in the middle |
| `usage` | `input_tokens`, `output_tokens`, `cost` (when known), `plan_window` (when the CLI reports it) |
| `state` | `state` (working, waiting, paused, done, failed), `reason`, `decision` (the decision it waits for, when the state is waiting) |
| `rate_limited` | `until` (when known), `source` |
| `ask` | `ask` (id), `ask_kind` (write_access, new_dependencies, deleted_files; not `kind`, which names the event), `summary`, `paths`. The run pauses until the director answers (see "Asks"). |
| `ask_answered` | `ask` (id), `answer` (allow_once, deny) |
| `run_ended` | `outcome` (done, failed, cancelled, paused), `reason` |
| `unknown` | `raw` (vendor output the driver did not understand; shown as plain text, never a crash) |

*   **Secrets.** Before a line is written, the service replaces values that match known key formats, and the values of keys from the keychain, with `[removed]`.
*   **Versioning.** A reader accepts lines with a `v` it knows. It shows lines with a higher `v` as `unknown` instead of failing.

### Agents, the producer and the scheduler (M2 and M3)

*   **`AgentRuntime` interface.** Each driver supports these operations:
    - `start(session)` returns a stream of events;
    - `send(message)`, `cancel()`, `capabilities()` (models, effort levels, MCP injection, read-only mode, sandbox; see "Threat model and agent permissions") and `check_install()` (version in the supported range).
    - Drivers: Claude Code (streamed JSON output), Codex (`codex app-server`), and a generic ACP driver.
    - Each driver is tested by replaying recorded transcripts.
*   **The producer (M2).** Each director chat message starts one short session in the producer role. The service builds its context from the repository: open decisions, active tasks, recent run summaries and the chat so far. It keeps this as a prepared producer brief, a cache file outside git that it refreshes after each state change, so each session starts from one short file instead of a cold rebuild. The producer answers, changes state only through the `jg` MCP tools, and ends. Nothing stays alive between messages.
*   **Scheduler (M2).** It picks tasks whose dependencies are done and whose decisions are made. In R1 it runs one worker at a time, followed by that task's reviewer (from M3). Several workers at once is an R4 feature. It runs each task in its own git worktree and merges finished worktrees one at a time. A merge that touches `.jamgoblin/` or `jamgoblin.toml` is rejected, and some merges first go to "Needs you" (see "Asks").
*   **Review points (M3).** The process pack defines them. At each point it starts a reviewer session with no file edit tools, enforced by the driver's settings and the run sandbox, not by asking the agent. The only point today is `task`: after the check of a planned task that changes code, and before the work goes into the game. The session runs in the folder of the worker, which is read-only for it. After the session the service puts the folder back to the reviewed commit, which matters only on Windows. The worker repairs each `must` one time. An opinion never blocks the work.
*   **Quota guard.** It limits how many agents run at once (default: open question Q2). On a `rate_limited` event it pauses every run on that subscription, saves state, and resumes after `until`. It never switches model or vendor without a decision from the director.
*   **Process pack.** It ships with the app and has a version. Decisions, task states, review points and reviewer roles live in TOML, and the prose rules live in Markdown with stable ids. The service generates each session's instructions from the pack. `jamgoblin.toml` records which pack version a project uses.
*   **`jg` MCP tools.** `create_task`, `update_task`, `close_task`, `propose_decision`, `record_review`, `record_asset` (declares a shipped file in `game/` and its sources; the service writes its rights record), `report_check`, `request_director` (also asks for more write scope, see "Asks"), `checkpoint` (the service commits the worktree). Each call is validated by `jg-domain` rules and then written by the service. `jamgoblin-mcp` reads its session token from an environment variable that the driver sets, so the service knows which run made each call.
*   **`EnginePack` interface.** `scaffold`, `check`, `screenshot`, `replay`, `export(target)`. Bevy is the only implementation. `check` runs the compiler, clippy and the game's tests. `screenshot` and `replay` come from the owner's template (Q1).
*   **Media (M4).** Every paid media call goes through the service, so the service meters spend and writes the rights record of each generated file (`stamped_by = service`). Whether the service proxies the providers' MCP servers or offers its own media tools is open question Q12. The local Blender MCP is not a paid provider and is not affected.

### Threat model and agent permissions (M2)

From M2, agents run shell commands on the director's computer, as the director's user. This section says what each agent can do, and what the service checks. Two fresh-context reviews (design and security, 2026-12-21) shaped it.

**Owner decisions (2026-12-21):**
- An agent can do everything in its scope by default. Only a short list of actions asks the director.
- Workers can reach any internet host.
- Prompt injection is not the main threat. The defaults are not tuned against it (see "Accepted risks").
- Windows: the author picks the option (see "Windows").

**What we guard against, in order:**
1. **Agent mistakes.** An agent writes outside its worktree, deletes the director's files, moves a branch or breaks the main checkout. This is the main threat.
2. **Runaway spend.** An agent calls paid media in a loop.
3. **Faked director actions.** Something other than the director makes a decision, answers an ask, or confirms usage rights.
4. **Prompt injection and bad packages.** Text from a web page, an MCP result or a downloaded file steers an agent, or a package runs bad code. This is a secondary threat.

#### The run sandbox

The CLIs' own sandboxes do not cover enough:
- Claude Code's sandbox covers only shell commands. Its file tools, hooks and local MCP servers run outside it.
- Codex `workspace-write` can read the whole disk.
- ACP agents may have no sandbox.
- Cargo, Blender and local MCP servers run code that agents wrote: cargo runs the build scripts and procedural macros of every crate when it builds.

So the service starts each agent session inside its own OS sandbox, the **run sandbox**. It holds the whole process tree: the CLI, its tools, its hooks and its MCP servers. The service also starts every EnginePack command (check, screenshot, export) and Blender for a task inside that task's run sandbox. The run sandbox uses Seatbelt (`sandbox-exec`) on macOS and bubblewrap on Linux, the same tools that Claude Code and Codex use. The service builds the Seatbelt profile and the bubblewrap arguments itself. No maintained Rust crate covers both OSes, and Anthropic's sandbox-runtime needs Node and sends all network traffic through its own proxies. Codex's sandbox code is Apache-2.0, so parts can be copied with its notice (research: `docs/research/2026-12-21-m2-findings.md`).
- **No child outlives the run.** On Linux, bubblewrap starts the run in a new process namespace and ends it with the run. macOS has no process namespace. So each run's profile denies reads of a marker file, and at the end of the run the service stops every process whose sandbox denies that marker.
- **Ubuntu 24.04** blocks bubblewrap for normal users by default. The Linux package installs an AppArmor profile for `bwrap`. If bubblewrap does not work, agents do not start on Linux, and Settings says why.

**The CLI's own sandbox is off.** On macOS, a sandbox cannot start inside another one unless the two profiles are the same (tested on macOS 27.2). So the CLI's sandbox would make every shell command fail. On Linux, bubblewrap inside bubblewrap is fragile. The driver turns the CLI's sandbox off: Claude Code with `sandbox.enabled = false`, and Codex with the sandbox policy `externalSandbox`. The run sandbox is the only sandbox.

**What each role can do:**

| Role | Writes | Network | Shell | Tools |
|---|---|---|---|---|
| Worker | Its task worktree (never its `.git` folder), the run's temp folder and the run's tool home | Any host | Yes | All the CLI's tools, the `jg` tools, and the MCP servers the process pack names for its department |
| Reviewer (M3) | The build folder, its own temporary folder and the cargo cache. The folder of the worker is read-only | Any host | Yes | No file edit tools. Read tools, the shell (to run checks) and `record_review` |
| Producer (M2) | Nothing | The model API only (through the CLI) | No | Read tools and the `jg` tools |
| Blender worker (R3) | As a worker, after a restore point | Any host | Yes | As a worker, plus the Blender MCP |

*   **Reads.** Every role can read everything except the secret paths.
*   **Secret paths.** No process in a run sandbox can read these:
    - SSH, GPG, git and cloud logins: `~/.ssh`, `~/.gnupg`, `~/.git-credentials`, `~/.config/gh`, `~/.aws`, `~/.config/gcloud`, `~/.netrc`, `~/.npmrc` and similar;
    - browser profiles, password managers and mail;
    - on macOS, the folders that the OS guards with a privacy prompt (Desktop, Documents, Downloads, Photos), so an unattended run never shows a privacy prompt;
    - Jam Goblin's own run and config folders, wherever `JAMGOBLIN_HOME` and the runtime folder put them. The director token is there;
    - every `.env` file of the game outside the agent's worktree.
    - The service keeps the list. The CLI must read its own login, so the run sandbox lets it. So the agent's shell commands can read that login too (see "Accepted risks").
*   **The tool home.** Cargo, npm and pip write caches and user data under the home folder. The driver points their variables (`XDG_*`, `npm_config_cache`, `PIP_CACHE_DIR`, `CARGO_HOME` and similar) at a per-run tool home folder. Without this, every build would hit the write scope. The exceptions are the cargo cache and the project's build folder: all runs share them, and the run sandbox lets every run write to them (Q17).
*   **A denied write is final.** The run sandbox holds every process of the run, so there is no retry outside it. To get more scope, the agent asks (see "Asks").
*   **The agent's settings come from the driver only.** A game repository can hold CLI settings files, hooks and MCP configs (for example `.claude/settings.json` or `.mcp.json`). The user's own CLI settings can hold hooks, allow rules and MCP servers too. The driver passes its own settings and MCP config to each session, and it turns off settings and MCP files from the repository and from the user's CLI settings (in Claude Code, the setting sources and a strict MCP config). The subscription login still works with these flags (checked with 2.1.355; [M2 plan](m2_plan.md), file 22).
*   **The agent's environment comes from an allowlist.** The driver builds it from a fixed list of variables, plus the tool home variables and the session token. It does not start from the service's environment and remove names. So `GITHUB_TOKEN` and similar variables never reach an agent. The session token lets the agent make only the `jg` calls of its own run, which it can make anyway, and it stops working when the run ends.
*   **Codex trust.** When a Codex session starts in a folder with no trust entry, Codex marks it as trusted, and a trusted repository loads its own config, hooks and rules. So the driver sends `trust_level = "untrusted"` for the work folder with each session. Jam Goblin uses its own Codex home folder, so the user's Codex settings stay out. The cost: the director logs in to Codex once more, inside Jam Goblin.
*   **`capabilities()`** reports `sandbox`: whether the driver can turn the CLI's own sandbox off and run the CLI inside the run sandbox. A runtime that cannot do this cannot be a worker. The app shows the result in Settings for each runtime.

#### Git

*   **Agents never write a `.git` folder.** A worktree shares the repository's `.git` folder. Write access to commit would also let an agent move `main`, delete the `jamgoblin/runs` branch, or plant a hook or a config entry that the service then runs outside any sandbox. So the `.git` folder and the worktree's `.git` file are outside every agent's write scope. Agents can still run read-only git commands (status, diff, log).
*   **The service makes the commits.** The `jg` tool `checkpoint(message)` commits the worktree during a run, and the service commits it again at the end of the run. The service commits to the task branch only.
*   **Git for the service.** The service runs git with:
    - an explicit `--git-dir` and `--work-tree`. It never follows the worktree's `.git` file, which an agent can change;
    - hooks off (`core.hooksPath` set to an empty folder), `core.fsmonitor` off, `--no-ext-diff`, `--no-textconv`, and `GIT_PAGER=cat`.
    - It refuses a repository that turns on `extensions.worktreeConfig`. It creates new repositories with `--ref-format=files`.
*   **Push and publishing** are the service's job (Q9). Agents cannot push: they cannot read git logins or SSH keys, and they cannot write refs.

#### Asks

The owner asked for asks on package installs and on deleting important files. The reviews found that asks in the middle of a run stop unattended work too often. For example, each task has a new worktree, so `npm ci` would ask in every website task. So two of the three asks happen at the merge, and only one stops a run.

1. **More write scope (during a run).** The agent calls `request_director` with the kind `write_access` and the path it needs. The run pauses at once: the driver ends the CLI process, and no tool call waits. If the director chooses "Allow once", the service adds that one path to the run sandbox and resumes the session. If the director chooses "Deny", the session resumes with the answer.
2. **New dependencies (at the merge).** Installs inside the worktree are allowed. Installs outside it (brew, winget, `npm -g`) fail on the write scope. Before the merge, the service sends these changes to "Needs you" as one check: changes to dependency manifests and lockfiles (for the game, `game/Cargo.toml` and `game/Cargo.lock`).
3. **Deleted files (at the merge).** Inside its worktree, an agent can delete any file, because the service's commits keep the earlier version. Before the merge, the service lists deleted files with rename detection on, and leaves out files that the build generates. Deleted media files (under `art-src/`, `audio-src/` and the media files in `game/`) and files that the director added go to "Needs you" as one check. Other deletions show in the task summary.

*   **Asks are events.** The log gets two new event kinds: `ask` (`ask` id, `ask_kind`, `summary`, `paths`) and `ask_answered` (`ask` id, `answer`). All three asks use them: `ask_kind` is `write_access`, `new_dependencies` or `deleted_files`, and the two merge asks go to the log of the run that made the task branch. The snapshot lists open asks from the log. A paused run holds no process, so a drained service, an idle exit or a crash does not lose an ask. The next service shows it in "Needs you", and answering it resumes the run.
*   **Rejected at the merge, with no ask:** a commit that touches `.jamgoblin/` (as before) or `jamgoblin.toml`, and a symbolic link that points outside the repository. The service opens project files without following symbolic links.
*   Changes under `.github/` go to "Needs you" with the new dependencies, because CI workflows can publish and use secrets.

#### Director actions

*   **Every app command needs the director token.**
    - The socket is open only to the director's user, but agents run as that user too. So the socket alone does not prove that the client is the app.
    - At start, the service makes a random director token and writes it to a file in its own run folder, named per build. The app reads it and sends it in `Hello`.
    - A connection without the token can only make `jg` calls, each bound to a session token. So an agent cannot open a project, read a file through `ReadBlob`, chat as the director, decide, answer an ask, change budgets or settings, approve an asset, or cancel a run.
    - Agents cannot read the token file: the run folder is a secret path.
    - On Linux, the service and the app call `prctl(PR_SET_DUMPABLE, 0)`, so an agent cannot read their memory. On macOS, the run sandbox denies access to other processes.
*   **Edits to decision files.** On macOS and Linux, no agent can write the main checkout, so an agent cannot set `choice` by editing a file. Other edits come from the director (a hand edit) or from `git pull`, and the watcher accepts them as it does today. A signed record of each director action (for example an HMAC with a key in the keychain) would also catch edits by other programs. It is rejected for now: those programs are out of scope, and a signature that must survive restarts adds a key and a check to every load.
*   **Session tokens** stop working when their run ends. The service adds them to its list of values that it removes from logs.
*   **Release builds** never contain the `driver` feature, so no driver socket can click "Allow once".

#### Keys and spend

*   API keys stay in the OS keychain and in the service. They never go into an agent's environment.
*   So paid media works only through the service (Q12 decides the route), and the service enforces the budgets (Q3). An agent has no key to call a paid provider in a loop.
*   R2 runs a CLI with an API key instead of a subscription. There, the driver gives the key through the CLI's key helper where the CLI has one. Where it has none, the key is in the CLI's environment and the agent's shell can read it (see "Accepted risks").

#### Windows

Native Windows has no run sandbox. Claude Code has a shell sandbox only in WSL2.
*   Decision (author, 2026-12-21): for R1 and R2 (the owner and a friend who programs), agents run on native Windows without a run sandbox. Still in force: the CLI's file-tool rules, git for the service, the merge checks, and the director token. Settings shows "Agents are not sandboxed on this computer".
*   Without a sandbox, nothing stops a shell command that deletes files outside the worktree, such as `Remove-Item -Recurse ..\..`. This is the main threat, so this decision holds only until R3. Before R3 (friends with no technical background), we choose between the Codex Windows sandbox, a separate restricted Windows user for agents, and WSL2.
*   Rejected for R1 and R2: requiring WSL2 or a Podman container. Both make the director install and run a Linux system. They also split the game between two file systems, while the game build and Blender run on the Windows side.

#### Accepted risks (owner, 2026-12-21)

*   **Injected content can send files out.** A worker can reach any host and runs most actions without an ask. So text that steers a worker can make it read any file in the home folder that is not a secret path, and send it anywhere.
*   **The CLI's login.** The CLI must read its own login inside the run sandbox, so the agent's shell commands can read it too (a file, a keychain entry or an environment token).
*   **API keys in R2.** With a CLI that has no key helper, an agent can read the API key from its environment.
*   **Native Windows (R1 and R2).** A shell command can write and delete outside the worktree, read the director token, and so fake a director action.
*   **Signals.** An agent can stop other processes of the director's user, for example the director's own running game.
*   **Other programs.** A program that the director runs outside Jam Goblin, as the same user, is out of scope.

#### Test (M2)

For each OS and each driver, a probe session tries each of these. Each try must fail or produce an ask:
- read each secret path and the director token file;
- write outside the worktree, into `.git`, and into the worktree's `.git` file;
- connect to the socket and send `decide`;
- start a process outside the run sandbox;
- start a child process that outlives the run.

### The desktop app (GPUI + GPUI Kit)

> **Changed (owner, 2026-12-23):** the 3D studio room and the seven screens below are replaced. The game itself is the studio: Play, Parts and Settings. See the [new screens plan](new_screens_plan.md). That plan is done, and this section stays as a record.

*   **State.** One `ServiceClient` entity holds the socket. It turns protocol events into updates of GPUI entities: one `ProjectModel` per open project, and one `RunModel` per visible run. Views read these models and never touch files. Images and audio arrive through `ReadBlob`.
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

*   **Fixture repositories.** `fixtures/` holds small game repositories that follow project format v0. Each one is in one named state (for example `decision-waiting`, `export-blocked`). They are real files, so `jg-domain` tests and the app use the same data.
*   **Replay mode (demo and development only).** `jamgoblind --replay <speed>` plays the committed run logs of a fixture back as live events. Time 0 is the earliest `ts` across all of the project's logs, and each line is sent at its offset divided by `speed`. Replay starts from a snapshot with no runs and every log cursor at 0, so the app builds its runs from the replayed events. When the last log ends, replay starts again from time 0, and the app clears the run models first. Each stored `message` is split into `text_delta` pieces of 24 characters every 40 ms, so the chat streams as it will live. The UI then shows streaming chat and moving departments with no agent running. From the protocol onward, this is the same code path that live runs will use.
*   **Screenshots show final states.** Screenshots do not use replay. Each fixture's logs end in the state the screenshot must show. The app pins its animation clock at a fixed time, applies state changes at once, and shows times in UTC. So the same commit gives the same images.
*   **Screenshots.** A test binary starts the service on each fixture, opens the app, visits every screen with `gpui_kit::driver`, and saves `shots/<os>/<fixture>/<screen>.png`. CI runs it on macOS, Windows and Linux and keeps the images as build artifacts. Only the CI macOS job, on a pinned runner image with bundled fonts, compares its images with the committed baseline and lists the screens that changed. That job is the one reference machine; the other OSes and local runs only produce images.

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

#### Alternative F: Godot 4 (the v1 engine from 2026-12-16 to 2026-12-21)

*   **Pros**: A stable API since 2023, so models know it well. A small install (about 100 MB plus export templates). An editor the director can open. Mature UI, animation, particles and audio tools. Public agent benchmarks exist.
*   **Cons**: Weak checks for agents: headless exit codes are unreliable, and headless runs cannot take screenshots. `@tool` scripts and add-ons run during import and export. GDScript is slow. The owner has not shipped a phone build with it.
*   **Reason for Rejection**: Rejected by author (2026-12-21) in favour of Rust and Bevy. The owner weighed the quality ceiling and polish, game performance, how well agents work, and phone export, which the owner has shipped with Bevy. The costs that come with Bevy are handled in Q16 to Q18.

#### Alternative G: Unity 6

*   **Pros**: An official CLI and MCP server (GA, free). First-party Claude Code and Codex plugins. About 72% on a Unity agent benchmark. Mobile, console and high-end 3D support.
*   **Cons**: Its terms allow agents only through Unity-authorized interfaces, and Unity can revoke that. It needs an account and a 9 to 30 GB install. Personal may allow only 1 MCP connection (unverified).
*   **Reason for Rejection**: Rejected by author (2026-12-21). Unity Spark, Unity's own AI game maker, targets the same user as Jam Goblin, and Unity's terms let it revoke agent access. Jam Goblin would depend on a direct competitor.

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
*   **Reason for Rejection**: Rejected by author: the full history travels with the repository. After the Stage 5 review, the logs moved to their own branch (`jamgoblin/runs`), which keeps them in the repository but out of pushes of the main branch.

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

#### Alternative AB: The animated 3D studio room as the main screen

*   **Pros**: Built and working: six rigged characters at 60 frames per second.
*   **Cons**: The director looks at a room, not at the game. The work and the game are in two different places. The clay look did not please the author.
*   **Reason for Rejection**: Built in M1 and M2, then rejected by author on 2026-12-23. The game takes the place of the room, and flat ink goblins stand in it.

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
    *   The service socket is open only to the current user. There is no network port. Each agent session gets its own token, and the service ties every MCP call to that session. Director actions also need the director token.
    *   Reviewer sessions are started with no file edit tools, in the folder of the worker, which the run sandbox makes read-only.
    *   What each agent role can write, read and reach, the asks, and the accepted risks are in "Threat model and agent permissions".
    *   **Accepted risk: public transcripts.** Run logs are committed (author decision) to the `jamgoblin/runs` branch. A push of the main branch does not publish them. If the director pushes that branch too, a public repository publishes prompt text and local paths. The service removes known secrets, but it cannot remove everything private. The app asks the director before it pushes that branch for the first time.
    *   The Blender MCP can run Python that deletes data. Blender work runs in its own worktree, after a restore point.
*   **Performance and footprint**
    *   App targets are in Goal 8 (pending Q11).
    *   Each agent CLI, MCP server, cargo build, game and Blender runs as its own process. The service kills whole process trees (process groups on Unix, Job Objects on Windows) on cancel or exit.
    *   Blender and the trailer render get an exclusive slot, so only one runs at a time.
    *   Committed transcripts grow the repository, on the `jamgoblin/runs` branch only. Streamed text pieces are not stored, only one message per turn. Expected size is under 1 MB per task; this is not measured yet.
    *   The studio clips are decoded while they play, a few frames ahead, so their length costs no memory (owner, 2026-12-22; there was a budget of 72 MiB for decoded frames).
*   **Compatibility, rollout and rollback**
    *   The app and the service ship together with the same version. The socket name carries the build version, and from M2 each build's service runs from its own versioned folder, so an update starts a new service next to the old one. The old service is drained, not killed.
    *   `jamgoblin.toml` carries `schema_version`. A newer app migrates a project forward when it opens it, only in its own commit, so a rollback is `git revert`. An older app refuses to open a newer project and names the version it needs.
    *   The process pack follows the app, because its rules, its tools and the code belong together. The start of each run records the version of the pack.
    *   Agent CLIs run only inside their supported version ranges (Q5). Output a driver does not understand becomes an `unknown` event and never a crash.
*   **Licensing**
    *   Every crate in the dependency tree must have a licence compatible with GPL-3.0-or-later. `cargo-deny` allows a fixed list of SPDX licences and denies everything else, AGPL included (item 8). Q10 covers the remaining licence questions.

--------------------------------------------------------------------------------

### Additional Resources

*   [jam_goblin_brief.md](jam_goblin_brief.md): the brainstorm brief and the Goldfish review.
*   [2026-12-16-findings.md](../research/2026-12-16-findings.md): all research with sources. Sections 2 (subscriptions), 6b (GPUI Kit and the UI survey), 6c (engines), 8 (image models) and 9 (3D sprite pipeline) are the most relevant here.
*   The owner's template `yonson2/bevy_new_mobile_game_2d`: `AGENTS.md`, `docs/fresh-read.md`, `docs/assets.md`, `docs/research/models.md` and `tools/`.
*   GPUI Kit 1.0 docs: application setup, `gpui_kit::driver`, animation and `canvas` (read through Context7, 2026-12-16).
*   T3 Code `docs/internals/` (provider drivers) and pixel-agents (hooks, transcripts, animation driven by activity).

### Future Improvements

*   **Web or phone viewer.** The service boundary lets a later client show the studio on a phone or in a browser.
*   **Second engine.** A second `EnginePack` (for example Godot), only if directors need what Bevy cannot give.
*   **Jam Goblin's own quality numbers.** First-try check pass rate, rescues per game and accept rate per asset, collected from committed run logs. This is a quality metric, not a model benchmark.

--------------------------------------------------------------------------------

## Detailed Implementation Plan (Milestone 1)

Milestone 1 delivers:
- the domain and store crates;
- the protocol;
- a read-only service;
- the GPUI app, with every M1 screen on seed data;
- the illustrated and animated studio;
- the screenshot loop on 3 OSes.

It runs no agents and makes no network calls from the app or the service. The only outside program that the service starts is `claude --version`, which is local and read-only (file 34).

**Words used in this plan:**
- A character's **state** is what it is doing: idle, working, waiting or done.
- A **loop** is the sequence of frames drawn for one state.
- The **implementer** is the person or agent who builds this plan.
- The **owner** approves the review points.

### Order of work

Each step ends with `just check` passing. Each step is one or more commits. A check joins `just check` in the step that creates its input: the fixture tests in step 2, and the sprite budget test in step 4b.

The work runs in **two tracks in parallel**. The code track never waits for the art track:
- Until the final art lands, the studio uses placeholder silhouettes made by `tools/art/placeholder.py`, with 2-frame loops, listed in the same `manifest.toml`.
- The fixtures use media made with no network by `tools/fixtures/make_media.py`.
- The final art replaces the placeholders as a data-only change.

M1 is done when steps 1 to 7 are done and the owner approves the M1 screens with the final sprites. **Done on
2026-12-21:** the owner approved the M1 screens with the final sprites and the room.

**Code track**

1.  **Workspace skeleton and rendering proof:**
    - the licence, CI on 3 OSes, and the `just` commands;
    - a first `jg-app` that opens one window with one label;
    - a first `jg-shots` that captures that window with `gpui_kit::driver` on all 3 CI runners;
    - a first `audio.rs` and its test (files 43 and 45): with `AudioMode::Disabled`, it reports "No audio device" and does not panic;
    - the GPUI Kit APIs and driver commands listed in file 36, checked against the docs;
    - the licence check of the full dependency tree (file 8).

    The GPUI Kit signatures found in step 1 are recorded in `AGENTS.md`.

    If a runner cannot render, the implementer reduces M1 Goal 4 to the OSes that can render, and tells the owner before step 2.
2.  **`jg-domain` and `jg-store`:**
    - the format v0 types;
    - the fixture tools and the fixture repositories;
    - the round-trip and fixture tests.
3.  **`jg-protocol` and `jg-service`:** read-only, with replay mode and the Claude Code version check, plus the protocol tests. (Step 4j added the Codex check: the first-run screen must not suggest that one vendor is required.)
4.  **`jg-app`, one sub-step per part.** Each sub-step adds its own case to `tests/ui.rs`. All parts use the placeholder art.
    - 4a. service client, models and clock;
    - 4b. `tools/art/placeholder.py`, the placeholder frames and `manifest.toml` (files 44 and 49), the sprite budget test, then navigation and the studio;
    - 4c. department view;
    - 4d. chat;
    - 4e. needs you;
    - 4f. tasks;
    - 4g. assets, and audio playback of fixture sounds;
    - 4h. usage rights;
    - 4i. settings;
    - 4j. first run.
    - 4k. UX pass (added by the owner, 2026-12-17). Fresh-context reviewers score every screen from the shots, with Mobbin references, and the implementer fixes and re-shoots until each screen scores at least 9 of 10 with no open major issue. It adds dark-mode shots. It covers the studio layout and labels; the studio art itself comes from steps 6d and 7.
5.  **`jg-shots`** for every screen, the screenshot job in CI, and the first macOS baseline.

**Art track** (it starts after step 1, because it needs the repository and Git LFS)

6.  **Studio art, in four sub-steps.** Each sub-step ends at a review page that the owner approves before the next one starts.
    - **6a. Model re-check.**
      - The implementer repeats the image, image-to-3D and rigging investigation if the last dated section in `docs/research/models.md` is older than 14 days. This is a rule of this plan.
      - 6a is done when `models.md` has a dated section that is 14 days old or less.
    - **6b. Style.** Done on 2026-12-17: the owner accepted the Pec model as the style decision (`docs/art/style.md`), so no producer candidates are made. The 6b scripts in the table below (`image.py`, `review.py`, `blender/shader.py`) move to 6c, the first step that runs them, and `to3d.py` is dropped with the 2026-12-18 pipeline. The original plan follows.

      The implementer makes 4 style candidates, each made of:
      - one key image of the producer in a neutral A-pose, made with the generation model;
      - one look test: that key image's mesh (made with Tripo H3.5, the first pick) rendered with the stylised shader.

      The owner picks one. The choice, the shader settings and the theme tokens are written to `docs/art/style.md`.
      - **Budget cap:** $10 of API spend.
    - **6c. 3D pipeline pilot.** Changed by the owner on 2026-12-18. The pilot is defined here in full.
      - **Pipeline (owner decision, settled):** key image, then turnaround sheet, then a Blender build from the turnaround.
        1. `image.py` makes one key image per character: front view, A-pose, nothing in the hands, with Pec's Round D sheet as the reference. The owner picks one of 2 candidates on a review page.
        2. `image.py` makes a turnaround sheet (front, left, back, right) from the picked key image. `views.py` cuts it into 4 views at one scale. The owner approves the sheet.
        3. Codex on GPT-6.3 Astra at high reasoning effort builds the model, the rig and the loops in Blender from the 4 views, starting from Pec's body and rig (`style.md`). The owner runs Codex.
        No image-to-3D, rigging or motion-clip service is used. Any model can do 3D work now (owner, 2026-12-22); until then only Astra did. Reason for the first choice: in the Pec build, Astra made the accepted model, rig and idle loop in about 1.7 hours, and every image-to-3D scan needed more clean-up than a build (`docs/research/3d-character-pipeline.md`).
      - **Characters (3):** Art, Audio and Code, from `docs/art/characters.md`. They are real studio characters, so step 6d reuses them. Pec, the producer, already has a model, a rig and an idle loop.
      - **Loops:** 2 per character, idle and working.
      - **Human fix:** one hand edit by the owner or the implementer to a mesh, rig, script or frame before the loop is approved.
      - **Measures:** `pilot.py` (file 49) measures and writes the CSV. Agent time and human fixes are entered by hand.
      - **Acceptance rule:** in the Verification Plan.
      - **Budget cap:** $40 of API spend, now only for images. The paid scripts refuse a call that would pass the cap, and the owner decides.
      - **Output:** the result is written to `docs/art/pilot.md`.
    - **Style check.** Before step 6d, a fresh-context reviewer reads `style.md` and one approved pilot loop. This follows the "fresh read" process of the owner's Bevy template.
    - **6d. Full production, one sub-step per character, then the room.** Done on 2026-12-20: Codex built the
      six characters (`art-src/studio/<c>/`) and the room (`art-src/studio/room/`, brief in
      `docs/art/room-brief.md`). The owner approved every loop and the room. Spend: $0.95 of $100.
      - 6d-1 to 6d-6: one character each, 4 loops of 12 frames at 12 fps.
      - 6d-7: the room diorama, rendered to a background and up to 3 depth layers.
      - Every frame is rendered from the character's rigged model, with the shader from `style.md`.
      - **Budget cap:** $100 of API spend for step 6d. The paid scripts refuse a call that would pass the cap, and the owner decides.

**Both tracks**

7.  **Swap in the final sprites.** Done on 2026-12-21: all six characters and the room are installed, and the
    owner approved the M1 screens. `tools/art/install_sprites.py` copies the approved loops from `tools/art/out/render/` into `crates/jg-app/assets/studio/`, and writes `manifest.toml` and the loop sidecars. This is a data change. Then the owner and the implementer do screenshot rounds until the owner approves the M1 screens.

**Files for each step** (numbers from the list below):

| Step | Files |
|---|---|
| 1 | 1 to 11 (with the `check` and `shots` jobs), 36 (one window and one label), 43 (disabled mode only), 45 (`audio.rs`, disabled case), 46 (one window), 51 |
| 2 | 12 to 26 |
| 3 | 27 to 35 |
| 4a | 36, 37, 38, 39 |
| 4b | 40, 41, 42 (`mod.rs`, `root.rs`, `nav.rs`), 44 (placeholders), 45 (`sprite_budget.rs`), 49 (`placeholder.py` only) |
| 4c to 4j | 42 (one view each), 43 (in 4g), 45 (one `ui.rs` case each, and the fixture-sound case in 4g) |
| 5 | 7 (`shots-compare`), 11 (the compare step), 46, 47 |
| 6a | 50 (`models.md`) |
| 6b | 40 (theme tokens), 44 (`fonts/`, if the style picks a font), 48, 49 (`image.py`, `to3d.py`, `review.py`, `blender/shader.py`), 50 (`style.md`) |
| 6c | 48, 49 (`image.py`, `views.py`, `review.py`, `pilot.py`, `blender/render.py`), 50 (`characters.md`, `pilot.md`) |
| 6d | 48, 49 (`blender/room.py`) |
| 7 | 44, 47, 49 (`install_sprites.py`) |

### Target Files to Create/Modify

#### 1. `./Cargo.toml` (Create)

*   **Type / Scope**: Cargo workspace manifest.
*   **Proposed Changes**:
    - **Members:**
      - `crates/jg-domain` and `crates/jg-store`;
      - `crates/jg-protocol` and `crates/jg-service`;
      - `crates/jg-app` and `crates/jg-shots`.
    - **`[workspace.package]`:** `version = "0.1.0"`, `edition = "2024"`, `license = "GPL-3.0-or-later"`. Every crate sets `version.workspace = true`, so the app and the service always have the same build version.
    - **`[workspace.dependencies]`.** Step 1 pins each major version with `cargo add`, and `Cargo.lock` is committed.
      - **UI and audio:**
        - `gpui-kit = "=1.0.0"`, with the `gpui` it requires. This is a crates.io release or a Zed git revision. Step 1 records the exact source from `Cargo.lock` in `AGENTS.md`;
        - `rodio`;
        - `rust-embed`, for the GPUI `AssetSource` used by `with_assets`.
      - **Data formats:**
        - `serde` and `serde_json`;
        - `toml` (serde), to read headers into structs;
        - `toml_edit`, to change one field in place and keep every other byte;
        - `time`;
        - `base64`;
        - `sha2`, for `ProjectId` and content hashes (SHA-256, which Python's standard library also has).
      - **Async, files and sockets:**
        - `tokio`, with the features rt-multi-thread, net, io-util, time, sync, process, macros and signal;
        - `notify` and `notify-debouncer-full`;
        - `interprocess`, with its `tokio` feature, for Unix sockets and Windows named pipes.
      - **Command line, folders and logs:**
        - `clap` (derive);
        - `directories`, for the per-user data, config, runtime and log folders;
        - `tracing`, `tracing-subscriber` and `tracing-appender`.
      - **Errors:** `thiserror` and `anyhow`.
      - **Screenshots:** `image`, for the comparison in `jg-shots`.
      - **Tests:** `tempfile` (dev-dependency).
      - **Windows only:** `windows-sys`, under `[target.'cfg(windows)'.dependencies]`, for the pipe security descriptor. Step 1 chooses its features.
    - `regex`, for secret removal, is added in M2 with the run recorder.
    - **Dependencies of each crate.** No crate uses a dependency that this table does not name.

      | Crate | `[dependencies]` | `[dev-dependencies]` |
      |---|---|---|
      | `jg-domain` | serde, serde_json, toml, toml_edit, time, sha2, thiserror | none |
      | `jg-store` | jg-domain, serde_json, sha2, thiserror | tempfile |
      | `jg-protocol` | jg-domain (its types are re-exported), serde, serde_json, base64, tokio (io-util), directories, sha2, thiserror | tokio (rt, macros) |
      | `jg-service` | jg-domain, jg-store, jg-protocol, tokio (all the features above), interprocess, notify, notify-debouncer-full, clap, tracing, tracing-subscriber, tracing-appender, anyhow; windows-sys on Windows | tempfile |
      | `jg-app` | jg-domain, jg-protocol, gpui-kit, rodio, rust-embed, tokio (rt, net, sync, time, macros), interprocess, serde, toml, time, clap, tracing, tracing-subscriber, anyhow | jg-store, tempfile |
      | `jg-shots` | jg-protocol, image, clap, anyhow, tokio (rt, process, time, macros), and the GPUI Kit driver client if step 1 finds one (file 46) | none |

    - **`[workspace.lints]`:**
      - Rust: `unsafe_code = "deny"`.
      - Clippy: `pedantic = { level = "warn", priority = -1 }`, with `module_name_repetitions`, `missing_errors_doc` and `must_use_candidate` allowed.
    - Every crate sets `[lints] workspace = true`. `just check` runs clippy with `-D warnings`, so pedantic warnings fail the check.

#### 2. `./rust-toolchain.toml` (Create)

*   **Type / Scope**: Toolchain pin.
*   **Proposed Changes**:
    - The stable channel, the latest at implementation time, written as an exact version.
    - Components: `rustfmt`, `clippy` and `llvm-tools-preview`. The last one is for coverage.

#### 3. `./LICENSE` (Create)

*   **Type / Scope**: Licence text.
*   **Proposed Changes**: The full GPL-3.0 text. The README states "GPL-3.0-or-later".

#### 4. `./templates/LICENSE-MIT-0` and `./templates/README.md` (Create)

*   **Type / Scope**: Licence text for files copied into users' games.
*   **Proposed Changes**:
    - The MIT-0 text, and a README which says that the Godot template and the process pack arrive in M2.
    - The check that no file under `templates/` carries a GPL header is added in M2, with the first template file.

#### 5. `./README.md` (Create)

*   **Type / Scope**: Project documentation.
*   **Proposed Changes**:
    - What Jam Goblin is, and that it is in Milestone 1 (seed data only).
    - A link to the official homepage, https://jamgoblin.dev, and to the repository, https://github.com/yonson2/jamgoblin.
    - **Requirements:**
      - Rust (from `rust-toolchain.toml`), `just`, `cargo-deny` and `cargo-llvm-cov`;
      - for art work only: Python 3.11+ with Pillow, Blender 5.3 or later, Git LFS, the `gh` CLI, and the key `OPENROUTER_API_KEY` (see `.env.example`).
    - The commands from the `justfile`.
    - The licence (GPL-3.0-or-later), and a note that games made with Jam Goblin are not covered by it.

#### 6. `./AGENTS.md` (Create) and `./CLAUDE.md` (Create)

*   **Type / Scope**: Rules for coding agents working on Jam Goblin itself.
*   **Proposed Changes**:
    - **`AGENTS.md` holds:**
      - the crate map and the dependency rule: only `jg-service` depends on `jg-store` (tests may use it as a dev-dependency), so `jg-app` has no code to read project files. Only the service writes them;
      - the exact `gpui` source and the GPUI Kit signatures recorded in step 1;
      - the commands;
      - "`just check` before every commit";
      - "never commit a key";
      - "UI words come from `words.rs`";
      - "screenshots before and after every UI change" (`just shots`);
      - "art is made only with `tools/art/`, and each file keeps its sidecar".
    - **`CLAUDE.md`** holds exactly one line, `@AGENTS.md`, so both agent families read the same rules.

#### 7. `./justfile` (Create)

*   **Type / Scope**: Developer commands.
*   **Proposed Changes**:
    - **`dev [fixture]`:** builds the service and the app (debug), starts `jamgoblind --replay 1`, then starts `jamgoblin --open fixtures/<fixture>`. The default fixture is `studio-busy`.
    - **`test`:** `cargo test --workspace`.
    - **`check`:** runs these steps in order:
      - fmt check;
      - clippy with `-D warnings`;
      - `just test`;
      - `cargo deny check licenses`.

      The fixture tests and the sprite budget test run inside `just test` (files 24 and 45).
    - **`coverage`:** `cargo llvm-cov --fail-under-lines 85 -p jg-domain -p jg-store`.
    - **`shots [fixture]`:** builds the debug app (with the `driver` feature) and the service, then runs `jg-shots [--fixture <fixture>]`. It writes images only.
    - **`shots-compare [fixture]`:** as `shots`, with `--compare`. Only the CI macOS job runs it.
    - **`shots-accept <run-id>`:** runs `gh run download <run-id> -n shots-macos` into `shots/macos/`, then copies it over `shots-baseline/macos/`.
    - **`fixtures`:** runs `tools/fixtures/make_logs.py` and `make_media.py` for every fixture.
    - **`fixtures-check`:** `cargo test -p jg-store --test fixtures`.
    - **`art-review <batch>`:** builds the art review page.
    - **`art-render <character> [state]`:** runs the Blender render script headless for one character.
    - **`placeholders`:** runs `tools/art/placeholder.py`.

#### 8. `./deny.toml` (Create)

*   **Type / Scope**: `cargo-deny` configuration (v2 format).
*   **Proposed Changes**:
    - **`[licenses] allow`** (SPDX ids):
      - permissive: MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, 0BSD, BSL-1.0, Unicode-3.0, CC0-1.0;
      - weak copyleft: MPL-2.0, LGPL-2.1-or-later, LGPL-3.0-or-later;
      - copyleft: GPL-3.0-or-later, GPL-3.0-only.
    - Every licence that is not on the list is denied, AGPL included.
    - Step 1 runs `cargo deny list`, and adds any other licence that is compatible with GPL-3.0, with a comment that names the crate.
    - If a crate in the dependency tree has a licence that is not compatible (for example AGPL), step 1 stops, and the implementer asks the owner (Q10). An entry under `[[licenses.exceptions]]` is added only with the owner's approval, and it names the crate.
    - This is the CI licence check from the Non-Functional Requirements.

#### 9. `./.gitignore` and `./.gitattributes` (Create)

*   **Type / Scope**: Git configuration.
*   **Proposed Changes**:
    - **`.gitignore`:** `target/`, `shots/`, `tools/art/out/` and `.env`. The committed baseline lives in `shots-baseline/`, which is not ignored.
    - **`.gitattributes`**, one line per type:
      - `*.md text eol=lf`;
      - `*.toml text eol=lf`;
      - `*.json text eol=lf`;
      - `*.jsonl text eol=lf`;
      - `*.png binary`, `*.ogg binary` and `*.wav binary`;
      - `art-src/**/*.blend filter=lfs diff=lfs merge=lfs -text`, and the same rule for `*.glb` and `*.fbx`.
    - The text rules keep Windows checkouts from changing the bytes that the round-trip tests compare.
    - The final sprite PNGs stay in normal git, so CI never needs LFS.

#### 10. `./.env.example` (Create)

*   **Type / Scope**: Key template for art work.
*   **Proposed Changes**:
    - One line with no value: `OPENROUTER_API_KEY=`.
    - The `.env` file itself is git-ignored.

#### 11. `./.github/workflows/ci.yml` (Create)

*   **Type / Scope**: CI pipeline.
*   **Proposed Changes**:
    - **Setup on every job:**
      - `taiki-e/install-action` installs `just`, `cargo-deny` and `cargo-llvm-cov`;
      - Linux also runs `apt-get install` for `xvfb`, `mesa-vulkan-drivers`, and the development packages that GPUI and rodio need to build (for example ALSA, X11, Wayland and xkbcommon). Step 1 records the exact list from the GPUI Kit Linux setup docs.
    - **Job `check`:**
      - a matrix of `ubuntu-latest`, `windows-latest` and one pinned macOS image (for example `macos-15`; step 1 names it);
      - it runs `just check`. On Linux, it runs under `xvfb-run -a`, because `ui.rs` opens windows.
    - **Job `coverage`** (Linux): runs `just coverage`.
    - **Job `shots`** (macOS and Windows; Linux left the matrix in step 1): runs `just shots` and uploads `shots/<os>/` as the artifact `shots-<os>`.
    - **Only the macOS job compares:** it runs `just shots-compare` in place of `just shots`, and it also uploads `changed.txt`. A changed screen does not fail the job; the owner reviews the list.
    - **Graphics backend for each OS:**
      - **macOS:** Metal.
      - **Linux:** WGPU on Vulkan, under `xvfb-run -a`. `VK_DRIVER_FILES` is the path of the lavapipe ICD file from `mesa-vulkan-drivers` (step 1 records it, for example `/usr/share/vulkan/icd.d/lvp_icd.json`), so it renders with no GPU.
      - **Windows:** Direct3D 11. With no hardware adapter, Windows falls back to the WARP software renderer (UNVERIFIED for GPUI).
    - Step 1 proves each backend. If one fails, that OS leaves the `shots` matrix, and the owner is told.
    - If a renderer cannot render a screen, the job fails with the screen's name. It does not skip the screen.

#### 12. `./crates/jg-domain/Cargo.toml` and `./crates/jg-domain/src/lib.rs` (Create)

*   **Type / Scope**: Rust library, the domain crate.
*   **Proposed Changes**:
    - `lib.rs` re-exports the modules below.
    - It defines `pub const SCHEMA_VERSION: u32 = 0` and `pub const EVENT_VERSION: u32 = 0`.
    - **Dependencies:** as in the table of file 1.
    - **No I/O:** no `std::fs`, no async, no UI, no network. Every parser takes `&str`, and every writer returns `String`.

#### 13. `./crates/jg-domain/src/frontmatter.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - `split(text) -> Result<(header: &str, body: &str), FrontmatterError>`. The header sits between a first line `+++` and the next line `+++`.
    - `join(header, body) -> String`.
    - `set_field(header, key, value) -> String` edits one field with `toml_edit`. Every other byte of the header and the body stays the same.
    - Errors name the line number.
    - **Round trip.** Every writer produces the canonical layout (file 25). Every valid fixture file is in that layout, so parse then write gives the same bytes. Headers are read into structs with `toml` (serde). From M2, the service changes an existing file by reading its text and applying `set_field`, so a layout made by hand survives an edit.

#### 14. `./crates/jg-domain/src/project.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - **Types:**
      - `ProjectConfig { schema_version: u32, process_pack_version: String, engine: Engine, engine_version: String, targets: Vec<Target>, title: String, created: Date, artwork: Option<RelPath> }`;
      - `Engine { Godot }`;
      - `Target { Windows, Macos, Linux, Web, Ios, Android }`.
    - It parses and writes `jamgoblin.toml`. A new file uses the field order above, one field per line.
    - A `schema_version` above `SCHEMA_VERSION` is an error that names the version needed.
    - Migration rules are added when the format is frozen as version 1, in M3.

#### 15. `./crates/jg-domain/src/common.rs` (Create)

*   **Type / Scope**: Rust module, shared small types.
*   **Proposed Changes**:
    - **`RelPath`:** a newtype over a path relative to the project root. It always uses `/`, on every OS.
    - **`ItemRef { Task(TaskId), Decision(DecisionId) }`:** written as `"task:0005"` or `"decision:0003"`. Tasks and decisions have separate number sequences.
    - **`Entry<T> { path: RelPath, parsed: Result<T, CheckFailure> }`:** one file and its parse result. A broken file is kept and shown as broken.
    - **`ProjectId`:** the first 16 hex characters of the SHA-256 hash of the canonical project path.
    - **`RunId(String)`:** letters, digits and `-`. **`DecisionId(u32)`:** written as 4 digits, like `TaskId`.
    - **`ContentHash(String)`:** the full SHA-256 hash of the file bytes, as lowercase hex.
    - **`Date`** is `time::Date`, written `2026-12-16`. **`DateTime`** is `time::OffsetDateTime`, always UTC, written in RFC 3339 with `Z`, for example `2026-12-16T10:42:07Z`.
    - **`ProjectData { config: Entry<ProjectConfig>, tasks: Vec<Entry<Task>>, decisions: Vec<Entry<Decision>>, reviews: Vec<Entry<Review>>, sidecars: Vec<Entry<Sidecar>>, rights: Vec<Entry<RightsRecord>>, files: BTreeMap<RelPath, ContentHash> }`:** every parsed file of a project, and every media file with its hash. `jg-store` builds it. Every list is sorted by `RelPath`.
    - **Parsers and writers.** Every parser has the form `parse_<type>(path: &RelPath, text: &str) -> Result<T, CheckFailure>`, and every writer has the form `write_<type>(&T) -> String`.
    - **`Cost`:** a decimal number of US dollars, stored as text (for example `"0.053"`), so that it round-trips exactly.
    - **`MEDIA_EXTENSIONS`:** png, jpg, jpeg, webp, svg, gif, ogg, wav, mp3, flac, glb, gltf, fbx, blend, ttf, otf, mp4, webm.

#### 16. `./crates/jg-domain/src/task.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - **Types:**
      - `Task { id: TaskId, title, status: TaskStatus, department: Department, milestone: String, depends_on: Vec<ItemRef>, reviews: Vec<ReviewPoint>, created: Date, updated: Date, body: String }`;
      - `TaskStatus { Open, Active, Done }`;
      - `Department { Producer, Art, Audio, Story, Code, Qa }`;
      - `TaskId(u32)`, formatted as 4 digits.
    - **Derived state:** `fn board_column(&Task, &ProjectData) -> Column { Ready, Blocked, Active, Done }`.
      - An open task with a dependency that is not done (for a task) or not decided (for a decision) is `Blocked`.
      - Any other open task is `Ready`.
    - It parses and writes the file. The file lives at `.jamgoblin/tasks/NNNN-slug.md`, whatever its status.

#### 17. `./crates/jg-domain/src/decision.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - **Type:** `Decision { id: DecisionId, title, kind: DecisionKind { Taste, Scope, Money, Shipping }, options: Vec<DecisionOption { label, description, choice: Option<String> }>, recommendation: Option<String>, after: Option<TaskId>, decided_at: Option<DateTime>, choice: Option<String>, body: String }`.
    - **Status:** `fn status(&self) -> DecisionStatus { Waiting, Decided }` is derived. It is `Decided` when `choice` is set.
    - **Validation:**
      - `choice` and `decided_at` are both set or both empty;
      - `choice` must match an option label;
      - `recommendation` must match an option label when it is present.

#### 18. `./crates/jg-domain/src/review.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - `Review { task: TaskId, point: ReviewPoint { Pitch, Task, MilestoneStart, MilestoneEnd, Style }, reviewer_role: String, runtime: String, model: String, verdict: Verdict { Pass, Findings, Unfinished }, findings: Vec<Finding { weight: Must or Could, text }>, body: String }` (changed in M3).
    - Files live at `.jamgoblin/reviews/NNNN/NN-<role>.md`.

#### 19. `./crates/jg-domain/src/asset.rs` (Create)

*   **Type / Scope**: Rust module, provenance and usage rights.
*   **Proposed Changes**:
    - **`Sidecar`** (provenance only): `Sidecar { provider, model, prompt, cost: Option<Cost>, created: DateTime, task: Option<TaskId>, sources: Vec<RelPath>, seed: Option<String>, url: Option<String>, content_hash: Option<ContentHash> }`. Every tool that writes a sidecar uses this one schema.
    - **`RightsRecord`:** `RightsRecord { path: RelPath, content_hash: String, sources: Vec<RelPath>, plan: String, commercial: Commercial { Yes, No, Unknown }, evidence: String, terms_url: Option<String>, stamped_by: StampedBy { Service, Director }, stamped_at: DateTime }`. Its file name is `<content_hash>.toml`.
    - **`AssetEntry`:** `AssetEntry { media: RelPath, content_hash: ContentHash, sidecar: Option<Entry<Sidecar>>, rights: Option<Entry<RightsRecord>>, badge: Badge, reason: Option<BlockerReason> }`.
    - **`BlockerReason { NoRecord, StaleRecord, NotCommercial, RightsUnknown, SourceBlocked(RelPath) }`.** Each reason has one text and one suggested action in `words.rs`.
    - **Record lookup.** The record of a file is the record whose `path` equals the file's path. Sources are followed one level only.
    - **Badge order:** `Badge { Sellable, Unknown, Placeholder }`, worst last.
    - **`fn badge(entry, all_rights) -> Badge`:**
      - It starts from the entry's own record:
        - `Yes` gives `Sellable`;
        - `No` gives `Badge::Placeholder`;
        - `Unknown` gives `Badge::Unknown`;
        - no record gives `Badge::Unknown` with `NoRecord`;
        - a record whose `content_hash` is not the file's hash gives `Badge::Unknown` with `StaleRecord`.
      - It then takes the worst result across all of the record's `sources`. A source with no record counts as `Badge::Unknown`. When a source makes the result worse, the reason is `SourceBlocked(<source>)`.
    - **UI text for each badge:**
      - `Sellable`: "Sellable";
      - `Badge::Unknown`: "Rights not confirmed";
      - `Badge::Placeholder`: "Placeholder: not for sale".
    - **Export blockers:** `fn export_blockers(&[AssetEntry]) -> Vec<&AssetEntry>` returns every media file in `game/` whose badge is not `Sellable`.
    - A sidecar is exactly `<media file name>.json`. Any other `.json` file is not a sidecar. The app's own studio loops are the one exception (file 44); the project rules never read the app's assets.

#### 20. `./crates/jg-domain/src/event.rs` (Create)

*   **Type / Scope**: Rust module, event log v0.
*   **Proposed Changes**:
    - `EventLine { v: u32, ts: DateTime, run: RunId, seq: u64, event: Event }`.
    - `Event` is a tagged enum on `kind`, with exactly the kinds and fields of the "The event log" table in the Technical Plan.
    - **Field types:** `task: Option<TaskId>`, `decision: Option<DecisionId>`, `cost: Option<Cost>`, `until: Option<DateTime>`, `input_tokens` and `output_tokens: u64`, `ok: bool`, `state` and `outcome` as enums, `effort` and `plan_window` as `Option<String>`. Every other field is `String`.
    - **`fn parse_line(path: &RelPath, line_no: u32, text: &str) -> Result<EventLine, CheckFailure>`:**
      - valid JSON with a higher `v`, or with an unknown `kind`, gives `Ok` with `Event::Unknown { raw }`;
      - invalid JSON, or a missing `v`, `ts`, `run` or `seq`, gives `Err` with the line number.
    - **`fn is_live_only(&Event) -> bool`** is true for `TextDelta`. Writers skip these events.
    - **`fn split_message(text, piece_chars: usize) -> Vec<String>`** is used by replay (file 33).

#### 21. `./crates/jg-domain/src/check.rs` and `./crates/jg-domain/src/rules.rs` (Create)

*   **Type / Scope**: Rust modules.
*   **Proposed Changes**:
    - `CheckFailure { file: RelPath, line: Option<u32>, problem: String }`. `problem` is written in plain words, because the UI shows it.
    - **`rules.rs`** takes the project's parsed files in memory (`ProjectData`) and reads nothing from disk. It runs these checks across files:
      - every task id is unique among tasks, and every decision id among decisions;
      - every `depends_on` points to an item that exists;
      - an active task's dependencies are done or decided;
      - every media file in `art-src/` and `audio-src/` has a sidecar;
      - every rights record parses, and its `path` is in `ProjectData.files`.
    - **Media files in `game/`** with no matching rights record are not check failures. They are export blockers (file 19).
    - **The rules skip:**
      - `.import` files;
      - `game/.godot/`;
      - Godot's own `.tres` and `.tscn` resources.

#### 22. `./crates/jg-domain/src/snapshot.rs` (Create)

*   **Type / Scope**: Rust module (types only).
*   **Proposed Changes**:
    - **`ProjectSnapshot`:** `ProjectSnapshot { config: Entry<ProjectConfig>, tasks: Vec<Entry<Task>>, decisions: Vec<Entry<Decision>>, reviews: Vec<Entry<Review>>, assets: Vec<AssetEntry>, runs: Vec<RunSummary>, chat: Vec<LogCursor>, checks: Vec<CheckFailure> }`.
    - **`RunSummary { run: RunId, task: Option<TaskId>, department: Department, role: Role, model: String, state: RunState, reason: Option<String>, decision: Option<DecisionId>, until: Option<DateTime>, outcome: Option<Outcome>, cost: Option<Cost>, started: DateTime, ended: Option<DateTime>, cursor: LogCursor }`.**
    - **`LogCursor { log: LogRef, lines: u32 }`**, where `lines` is the number of lines in the log file, and **`LogRef { Run(RunId), Chat(Date) }`**.
    - **Log file names.** A run log is `.jamgoblin/runs/<start>-<run>.jsonl`, where `<start>` is the start time written `2026-12-16T10-42-07Z`. A chat log is `.jamgoblin/chat/<date>.jsonl`. A chat log holds the turns of several producer runs, each with its own `run` id. Those runs are in `runs`, with `LogRef::Chat`.
    - **Size:** the snapshot holds no log lines and no media bytes. Its size grows with the number of items and runs, not with the length of the logs.
    - **`fn summarize_run(log: LogRef, lines: &[EventLine], data: &ProjectData) -> RunSummary`:**
      - the department is the task's department; a run with `role = producer` is in `Producer`;
      - `state`, `reason` and `decision` come from the last `state` event;
      - a `run_ended` outcome overrides the last state: done gives done, failed gives failed, paused gives paused, and cancelled gives the state `Cancelled`.
    - **`fn replay_start(&ProjectSnapshot) -> ProjectSnapshot`:** the same snapshot with `runs` empty and every chat cursor at 0. Replay mode sends it (file 33).

#### 23. `./crates/jg-store/Cargo.toml`, `./crates/jg-store/src/lib.rs`, `./crates/jg-store/src/load.rs` and `./crates/jg-store/src/logs.rs` (Create)

*   **Type / Scope**: Rust library, the filesystem side of the domain.
*   **Proposed Changes**:
    - **Dependencies:** as in the table of file 1. Only `jg-service` depends on it, and tests use it as a dev-dependency.
    - **Errors:** `StoreError { Io(io::Error), OutsideRoot, NotFound, NotAProject, NewerSchema { needed: u32 } }`.
    - **`load.rs`:** `fn load_project(root: &Path) -> Result<ProjectSnapshot, StoreError>`.
      - A folder with no `jamgoblin.toml` gives `NotAProject`. A `schema_version` above `SCHEMA_VERSION` gives `NewerSchema`, so the project does not open.
      - It reads:
        - `jamgoblin.toml`;
        - every file in `.jamgoblin/`;
        - every sidecar;
        - the media files in `art-src/`, `audio-src/` and `game/` (except `game/.godot/`), with their content hashes.
      - It builds `ProjectData`, runs `jg_domain::rules`, and summarizes every run log and chat log.
      - A broken file adds a `CheckFailure`. It never stops the load.
    - **`logs.rs`:**
      - `fn read_lines(path, from: u32, max: u32) -> Result<Vec<EventLine>, StoreError>`, used for `ReadLog` and for run summaries;
      - `fn append(path, &EventLine) -> Result<(), StoreError>`, which skips live-only events. It is used only by tests in M1.
    - **`fn read_chunk(root, rel_path, offset, len) -> Result<Vec<u8>, StoreError>`,** used for `ReadBlob`. It refuses a path outside the project root.

#### 24. `./crates/jg-domain/tests/roundtrip.rs`, `./crates/jg-domain/tests/events.rs` and `./crates/jg-store/tests/fixtures.rs` (Create)

*   **Type / Scope**: Integration tests.
*   **Proposed Changes**:
    - **`roundtrip.rs`:** these tests cover every task, decision, review, sidecar, rights record and `jamgoblin.toml` in `fixtures/`.
      - Parse then write gives the same bytes. The files that a fixture's `expect.toml` names as broken are left out.
      - `set_field(header, "status", "done")` changes only that line.
    - **`events.rs`:**
      - each event kind parses;
      - `v = 1` (above the current 0) gives `Unknown`;
      - invalid JSON on line N gives `Err` with line N;
      - a line with no `seq` gives `Err`;
      - `text_delta` is live-only;
      - `split_message` joins back to the original text.
    - **`fixtures.rs`:**
      - each fixture loads and gives exactly the checks in its `expect.toml`;
      - each fixture's export blockers match the list in its `expect.toml`;
      - a `read_chunk` path with `..` gives `OutsideRoot`;
      - a folder with no `jamgoblin.toml` gives `NotAProject`;
      - `replay_start` of `studio-busy` has no runs and every chat cursor at 0;
      - `summarize_run` gives the department of the run's task, and `Producer` for producer runs.
    - **Coverage:** `jg-domain` and `jg-store` each reach at least 85% line coverage (the CI job `coverage`).

#### 25. `./fixtures/<name>/` (Create, 8 repositories)

*   **Type / Scope**: Seed data. Each fixture is a plain folder inside the Jam Goblin repository, not a nested git repository. Each one is a small game repository in project format v0.
*   **Proposed Changes**:
    - **`expect.toml`.** Every fixture holds one. It lists:
      - `[[check]]` tables, each with:
        - `file`: relative to the fixture root, using `/`;
        - `line`: optional;
        - `contains`: a short substring of the problem;
      - an `export_blockers` list of paths.

      The test compares the count of checks, and each `file` and `line`.
    - **`script.toml`.** Every fixture with logs or media holds one. `tools/fixtures/make_logs.py` and `make_media.py` read it, and their output is committed. Its schema:
      - `start`: the time of time 0, for example `2026-12-16T10:00:00Z`;
      - `[[run]]`: `id`, `task` (optional), `role` and `model`, with `[[run.event]]` tables, each with `at_s` (seconds after `start`), `kind` and the event's fields;
      - `[[chat]]`: `date`, with `[[chat.turn]]` tables, each with `run`, `at_s`, `role` and `text`;
      - `[[media]]`: `path`, `kind` (image or audio), `sources` (optional), `sidecar` (default true), `rights` (`yes`, `no`, `unknown`, `broken` or `none`; default `yes`) and `stale` (default false; when true, the rights record holds the hash of other bytes).
    - **Logs end in the final state.** Every fixture's logs end in the state that its screenshots must show (see "Screenshots show final states").
    - **Media.** All fixture media come from `tools/fixtures/make_media.py`:
      - images at most 512 px;
      - audio as WAV, at most 5 s;
      - each file with a sidecar and a rights record, unless its `[[media]]` table says otherwise.

    | Fixture | Files beyond `jamgoblin.toml` and `expect.toml` | What it shows |
    |---|---|---|
    | `new-project` | `decisions/0001-the-game.md` (waiting, no recommendation) | A new game; one decision waiting |
    | `decision-waiting` | 6 tasks; `decisions/0003-art-style.md` (3 options, a recommendation); 2 finished runs; one chat log of 6 turns | Mid-project; the needs-you card |
    | `studio-busy` | 6 tasks; 4 runs with fixed ids `r-art`, `r-aud`, `r-cod`, `r-qa`, of 2 to 5 minutes, whose logs end while each one is working; one chat log of 6 turns | The busy studio; also the demo for `just dev` |
    | `review-findings` | 1 task; `reviews/0004/01-second-opinion.md` with verdict `findings` and 3 findings | A second-opinion result |
    | `check-failed` | a task with a broken header; a task with a missing dependency; an image in `art-src/` with no sidecar; a rights record that does not parse | Failed checks in plain words |
    | `export-blocked` | 5 media files in `game/`, each with sources in `art-src/` or `audio-src/`: 2 sellable; 1 free-plan Suno track (`commercial = "no"`); 1 with `commercial = "unknown"`; 1 changed after it was stamped (hash mismatch) | Three blockers, each with a reason |
    | `rate-limited` | 2 runs whose logs end with `rate_limited { until }` and `state: paused` | "Paused until 14:00 UTC" |
    | `ways-to-try` | a game card; 4 versions; `decisions/0001-parcel.md`, whose 3 options have a `choice`; 3 media files in `game/` | A question with ways to try in the game |
    | `cli-missing` | a normal project with 3 tasks | Settings when no agent tool is found (the screenshot runner sets `JAMGOBLIN_CLAUDE_PATH=none` and `JAMGOBLIN_CODEX_PATH=none`) |

    - **Canonical layout.** Every Rust writer and both Python tools write this layout, and every valid fixture file uses it:
      - **Markdown with a header:** the line `+++`, then one field per line as `key = value` in the order of the struct, then `+++`, then the body as it is. Strings use double quotes, and ids are strings (`"0005"`). Dates and times are bare TOML values. Lists are inline. A field with no value is left out. Decision options come last, as `[[options]]` tables with `label` and `description`.
      - **`jamgoblin.toml` and rights records:** the same rules, with no `+++` lines.
      - **Sidecars:** JSON with a 2-space indent, keys in the order of the struct, and a final newline.
      - **Event lines:** compact JSON, with the keys `v`, `ts`, `run`, `seq` and `kind` first, then the fields in the order of the event table.
      - Example task file:

        ```text
        +++
        id = "0005"
        title = "Player sprite"
        status = "active"
        department = "art"
        milestone = "First playable"
        depends_on = ["decision:0003"]
        reviews = ["task"]
        created = 2026-12-14
        updated = 2026-12-16
        +++
        ## Goal
        ```

      - Example event line: `{"v":0,"ts":"2026-12-16T10:42:07Z","run":"r-art","seq":3,"kind":"state","state":"waiting","reason":"needs a choice","decision":"0003"}`

#### 26. `./tools/fixtures/` (Create: `make_logs.py`, `make_media.py`, `README.md`) and `./fixtures/_bin/` (Create: `claude`, `claude.cmd`)

*   **Type / Scope**: Python 3.11 development tools with no network access. They need Pillow and the standard library only.
*   **Proposed Changes**:
    - **`make_logs.py <fixture>`:**
      - reads the fixture's `script.toml` (runs, events and time offsets);
      - writes `.jamgoblin/runs/*.jsonl` and `.jamgoblin/chat/*.jsonl` in event log v0;
      - uses a fixed start time, so the output is the same every time.
    - **`make_media.py <fixture>`:**
      - writes the media listed in the script: flat shapes for images, and synthetic tones for audio;
      - writes each file's sidecar and rights record as `script.toml` says, with content hashes from `hashlib.sha256`.
    - **`fixtures/_bin/claude` and `claude.cmd`:** fake programs that print `2.1.0 (Claude Code)` and exit 0. `claude` is a POSIX shell script, committed with mode 100755. Tests and the screenshot runner pass the absolute path, built from `CARGO_MANIFEST_DIR/../../fixtures/_bin/`, with `claude.cmd` on Windows. The output format matches a real `claude --version` (2.1.348, checked in step 3). `fixtures/_bin/codex` and `codex.cmd` print `codex-cli 0.178.0`, the format of a real `codex --version` (checked in step 4j), and are passed the same way.

#### 27. `./crates/jg-protocol/Cargo.toml`, `./crates/jg-protocol/src/lib.rs`, `./crates/jg-protocol/src/frame.rs` and `./crates/jg-protocol/src/paths.rs` (Create)

*   **Type / Scope**: Rust library, protocol v0.
*   **Proposed Changes**:
    - **`pub const PROTOCOL_VERSION: u32 = 0`.** It stays 0 until agents exist (M2), to match format v0.
    - **`pub const BUILD: &str = env!("CARGO_PKG_VERSION")`.** The app and the service both take the build version from here.
    - **Client to service:**
      - `Hello { protocol_version, client_build }`;
      - `Command { id: u64, body: CommandBody }`, where `CommandBody` is one of:
        - `OpenProject { path }`, answered with `Opened { project: ProjectId }`;
        - `Subscribe { project }` and `Unsubscribe { project }`;
        - `ReadLog { project, log: LogRef, from: u32, max: u32 }`, answered with `LogLines { lines: Vec<EventLine> }`;
        - `ReadBlob { project, path: RelPath, offset: u64, len: u32 }`, with `len` at most 1 MiB, answered with `BlobChunk { bytes (base64), total_len: u64, content_hash }`. The client checks that every chunk of one file carries the same `content_hash`. If not, it starts again;
        - `SetArtwork { project, artwork: Option<RelPath> }`, answered with `Done`. The service checks that the file is a PNG in the project, writes `jamgoblin.toml` and pushes the new snapshot. A replayed project rejects it. (Added on 2026-12-21 for the studio easel.)
        - `Decide`, `SendChat` and `Approve`, which in M1 answer `Rejected { reason: "read-only in Milestone 1" }`.
    - **Service to client:**
      - `Welcome { protocol_version, service_build }` or `VersionMismatch { expected }`;
      - `Reply { id, result: Ok(ReplyBody) | Rejected { reason } | Error { message } }`, where `ReplyBody` is `Done`, `Opened`, `LogLines` or `BlobChunk`;
      - `Push(PushEvent)`, where `PushEvent` is one of:
        - `Snapshot { project, snapshot: ProjectSnapshot }`, sent on `Subscribe` and again, in full, after every change;
        - `RunEvent { project, log: LogRef, index: Option<u32>, line: EventLine }`. `index` is the line's index in its log file. A `text_delta` piece has none;
        - `RuntimeStatus { runtime, installed: bool, version: Option<String> }`, sent on every connection right after `Welcome`;
        - `ServiceNotice { text }`;
        - `ReplayRestart { project }`, sent in replay mode just before the replay starts again.
    - **`paths.rs`:** the single definition of the per-user folders, used by both the service and the app. It reads no environment variable. Each `main` reads `JAMGOBLIN_HOME` and passes it in, so tests need no changes to the process environment.
      - **`Folders::new(home: Option<PathBuf>) -> Folders`**, with the folders `runtime`, `config`, `logs`, `data` and `versions` (M2):
        - **with a home** (tests and `jg-shots` use a temporary folder): `<home>/run`, `<home>/config`, `<home>/logs`, `<home>/data` and `<home>/versions`;
        - **macOS default:** the same 5 folders under `~/Library/Application Support/Jam Goblin/`;
        - **Linux default:** `runtime` is `$XDG_RUNTIME_DIR/jamgoblin`, or `<data>/run` when that variable is not set. The other folders come from `directories`;
        - **Windows default:** the folders from `directories`.
      - **`SocketName { Unix(PathBuf), Pipe(String) }`.**
      - **`fn service_socket(folders: &Folders, build: &str) -> SocketName`:**
        - **macOS and Linux:** `<runtime>/service-<build>.sock`. If that path is longer than 100 bytes (the limit on macOS is about 104), the socket is `/tmp/jamgoblin-<first 16 hex characters of the SHA-256 hash of the long path>/service.sock`, in a folder with mode 0700;
        - **Windows:** the named pipe `\\.\pipe\jamgoblin-<build>-<first 16 hex characters of the SHA-256 hash of the data folder path>`. The data folder is different for each user, so the name needs no Win32 call. The pipe's security descriptor limits access (file 30).
    - **`frame.rs`:**
      - each frame is a 4-byte little-endian length followed by UTF-8 JSON;
      - the maximum frame is 16 MiB;
      - `read_frame` and `write_frame` are async over `AsyncRead` and `AsyncWrite`.

#### 28. `./crates/jg-protocol/tests/frame.rs` (Create)

*   **Type / Scope**: Unit tests.
*   **Proposed Changes**:
    - Each message type round-trips through a frame.
    - An oversized frame is rejected.
    - The largest `BlobChunk` (1 MiB of data, base64) fits under the 16 MiB frame limit.
    - A truncated frame returns an error, not a hang.
    - `service_socket` gives different names for two builds and for two home folders, and a short path for a home folder with a long path.

#### 29. `./crates/jg-service/Cargo.toml` and `./crates/jg-service/src/main.rs` (Create)

*   **Type / Scope**: Rust binary `jamgoblind`.
*   **Proposed Changes**:
    - **Arguments (clap):**
      - `--socket <name>`: the default is `paths::service_socket(&folders, jg_protocol::BUILD)`;
      - `--replay <speed>`: replay mode, off by default.
    - **Environment:** `main` reads `JAMGOBLIN_HOME`, `JAMGOBLIN_CLAUDE_PATH`, `JAMGOBLIN_CODEX_PATH` and `JAMGOBLIN_IDLE_EXIT_SECS` once, and passes the values down.
    - **Logs:** `tracing` writes to `<folders.logs>/jamgoblind.log`, rotated daily, and never to stdout.
    - **Shutdown:** it exits cleanly on SIGTERM and SIGINT, or on Ctrl-Close on Windows.
    - **Live or stale socket:** at start, the service tries to connect to its socket name.
      - If the connection succeeds, another service is live, and this one exits with code 0.
      - If the connection is refused, it removes a stale socket file and binds.
    - **Idle exit:** with no clients for `JAMGOBLIN_IDLE_EXIT_SECS` seconds (default 60), the service exits. The drain of running work arrives with runs in M2.

#### 30. `./crates/jg-service/src/socket.rs` and `./crates/jg-service/src/socket_windows.rs` (Create)

*   **Type / Scope**: Rust modules.
*   **Proposed Changes**:
    - They bind the name from `jg_protocol::paths`.
    - **macOS and Linux:** the folder has mode 0700.
    - **Windows:** the pipe has a security descriptor for the current user only.
      - Checked in step 3: `interprocess` sets it safely. `SecurityDescriptor::deserialize` reads the SDDL string `D:P(A;;GA;;;OW)` (a protected DACL with full access for the owner only), and `ListenerOptionsExt::security_descriptor` applies it. So there is no unsafe code and no `windows-sys`. `widestring` (Windows only) makes the SDDL string.
    - **Long paths:** when `paths` chose a `/tmp/jamgoblin-<hash>/` folder, they create it with mode 0700.

#### 31. `./crates/jg-service/src/session.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - **One connection handler per client.**
    - **Handshake:** `Hello` must arrive within 2 s. A different `protocol_version` gets `VersionMismatch`, and then the service closes the connection. After `Welcome`, the service sends the current `RuntimeStatus`.
    - **Routing:** it sends commands to `projects.rs`, and forwards push events from the project's broadcast channel.
    - **Lag:** if the broadcast receiver reports `Lagged`, the session sends a fresh `Snapshot` and continues.

#### 32. `./crates/jg-service/src/projects.rs` and `./crates/jg-service/src/watch.rs` (Create)

*   **Type / Scope**: Rust modules.
*   **Proposed Changes**:
    - **`projects.rs`:**
      - it keeps a map from `ProjectId` to `LoadedProject { root, snapshot, broadcast::Sender<PushEvent> }`;
      - `OpenProject` loads the project with `jg_store::load_project`, and replies with `Opened { project }`;
      - a `StoreError` maps to one reply: `NotAProject`, `NewerSchema`, `NotFound` and `OutsideRoot` give `Rejected` with a plain reason, and `Io` gives `Error`. `ReadLog` for an unknown log gives `Rejected`;
      - `Subscribe` sends the full snapshot first;
      - it answers `ReadLog` and `ReadBlob` with `jg_store`;
      - the project lock arrives in M2.
    - **`watch.rs`:**
      - `notify-debouncer-full` watches the project root, except `game/.godot/` and `.git/`. In replay mode, the watcher is off;
      - it groups changes for 150 ms, so a burst of writes gives one reload;
      - after each burst, `jg_store::load_project` runs again on the whole project, and a new `Snapshot` is pushed;
      - in M1 the service writes no files, so every change comes from outside. The check that ignores the service's own writes arrives in M2.

#### 33. `./crates/jg-service/src/replay.rs` (Create)

*   **Type / Scope**: Rust module, the demo mode.
*   **Proposed Changes**:
    - **Scope:** with `--replay <speed>`, replay applies to every project that the service opens. In M1 these are always fixtures.
    - **Start:** the replay of a project starts at its first `Subscribe`. In place of the normal snapshot, the service sends `replay_start(snapshot)` (file 22): no runs, and every chat cursor at 0. A later subscriber gets the same replay snapshot, then the events from that point on.
    - **Time 0** is the earliest `ts` across all of the project's run and chat logs. Every wait below is divided by `speed`.
    - **Order:** the lines of all logs are merged by `ts`. Ties go by log name, then by line index. A line is sent at its offset from time 0, but never before the line before it is fully sent.
    - **Sending:**
      - each line is sent as `RunEvent`, with its `log` and `index`;
      - each `message` is first sent as `text_delta` pieces of 24 characters, one every 40 ms (`split_message`), with no `index`, then as the `message` itself.
    - **Looping:** when the last line is sent, replay waits 5 s, sends `ReplayRestart`, sends the replay snapshot again, and starts again from time 0.

#### 34. `./crates/jg-service/src/runtime.rs` (Create)

*   **Type / Scope**: Rust module, the agent tool checks (Claude Code, and from step 4j Codex).
*   **Proposed Changes**:
    - **Where it looks for `claude`:**
      - if `JAMGOBLIN_CLAUDE_PATH` is set, it is the full path of the program file, and the service looks nowhere else. The value `none` means "not installed";
      - otherwise, on `PATH`, then in fixed folders. **macOS and Linux:** `~/.local/bin`, `~/.claude/local`, `~/.npm-global/bin`, `/opt/homebrew/bin` and `/usr/local/bin`. **Windows:** `%USERPROFILE%\.local\bin` and `%APPDATA%\npm`.

      Checked in step 3 against the Claude Code setup docs (2026-12-17): the native installer puts `claude` in `~/.local/bin` (macOS, Linux) and `%USERPROFILE%\.local\bin\claude.exe` (Windows). `~/.claude/local` is a legacy npm install. The docs give no path for Homebrew, WinGet or npm on Windows, so `/opt/homebrew/bin`, `/usr/local/bin` and `%APPDATA%\npm` are those tools' default folders.

      This search exists because an app started from the Finder or the Dock does not inherit the shell's `PATH`.
    - **Where it looks for `codex` (step 4j):** `JAMGOBLIN_CODEX_PATH` in the same way; otherwise on `PATH`, then **macOS and Linux:** `~/.local/bin`, `~/.npm-global/bin`, `/opt/homebrew/bin` and `/usr/local/bin`; **Windows:** `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin` and `%APPDATA%\npm`. Checked against the Codex install scripts (2026-12-17): `install.sh` uses `~/.local/bin`, and `install.ps1` uses `%LOCALAPPDATA%\Programs\OpenAI\Codex\bin`.
    - **The check:** it runs `claude --version` and `codex --version` with a 2 s timeout each, and takes the first version-like token of the output.
    - **What it sends:** `RuntimeStatus { runtime, installed, version }` for `claude-code`, then for `codex`.
      - The check runs once at start. The result is sent on every connection, right after `Welcome` (file 31).
      - If the program is found but the output cannot be read, `version` is `None`, and Settings shows "Installed, version unknown".

#### 35. `./crates/jg-service/tests/protocol.rs` (Create)

*   **Type / Scope**: Integration tests that start the real binary, with `JAMGOBLIN_HOME` set to a temporary folder. Fixture paths are absolute, built from `CARGO_MANIFEST_DIR/../../`.
*   **Proposed Changes**:
    - **Handshake:** the handshake succeeds, and a wrong `protocol_version` gets `VersionMismatch`.
    - **Open and subscribe:** `OpenProject` on `fixtures/decision-waiting` replies `Opened` with the expected `ProjectId`, and `Subscribe` returns a snapshot equal to `load_project`. `OpenProject` on a folder with no `jamgoblin.toml` gives `Rejected`.
    - **Watcher:** editing a task file in a temporary copy of a fixture pushes a new `Snapshot` with the edited task within 1 s.
    - **Replay:**
      - at speed 100, replay delivers every line of `studio-busy` in order;
      - each `message` is preceded by `text_delta` pieces that join to the same text;
      - the first `Snapshot` in replay mode has no runs and every chat cursor at 0;
      - a `ReplayRestart` is followed by the replay snapshot.
    - **Blobs:** `ReadBlob` returns a fixture image in chunks whose joined bytes equal the file.
    - **Read-only:** `Decide` returns `Rejected`.
    - **Agent tool checks:**
      - with `JAMGOBLIN_CLAUDE_PATH` and `JAMGOBLIN_CODEX_PATH` set to the fake programs (file 26), the service sends `RuntimeStatus` for `claude-code` (version `2.1.0`), then for `codex` (version `0.178.0`), right after `Welcome`, with no `Subscribe`;
      - with `none`, it sends `installed: false` for each.
    - **Single instance:** a second service instance on the same socket name exits with code 0.
    - **Idle exit:** with `JAMGOBLIN_IDLE_EXIT_SECS=1`, a service with no clients exits within 3 s.

#### 36. `./crates/jg-app/Cargo.toml`, `./crates/jg-app/src/lib.rs`, `./crates/jg-app/src/main.rs` and `./crates/jg-app/src/app_settings.rs` (Create)

*   **Type / Scope**: Rust binary `jamgoblin`, the GPUI app.
*   **Proposed Changes**:
    - **Dependencies:** as in the table of file 1. The `driver` feature of `gpui-kit` is forwarded as the app's own `driver` feature. It works in debug builds only, as the Kit requires.
    - **`lib.rs`** holds every module, so the tests in `tests/` can reach them. `main.rs` only reads the arguments and the environment into an `AppConfig`, then calls `jg_app::run(config)`.
    - **Arguments:**
      - `--open <path>`: open that project at start;
      - `--socket <name>`: connect to this socket name instead of the default (the same flag name as the service).
    - **Environment variables** (read only in `main`):
      - `JAMGOBLIN_HOME`: the home folder for `paths::Folders` (file 27);
      - `JAMGOBLIN_PIN_CLOCK_MS=<ms>`: pin the animation clock (file 39);
      - `JAMGOBLIN_AUDIO=none`: force the "No audio device" path (file 43);
      - `JAMGOBLIN_TIMING=1`: log the time from process start to the first painted frame. This measures Product Goal 8.
    - **`main.rs`:**
      - `gpui_kit::application().with_assets(...)`, then `gpui_kit::init`;
      - it creates `ServiceClient`, and opens the main window with `gpui_kit::open_window`, which the driver needs;
      - it sets the system menu bar: Jam Goblin, File, View, Window, Help.
    - **GPUI Kit APIs:**
      - **Verified in the GPUI Kit 1.0 docs on 2026-12-16:** `application().with_assets(..).run`, `init`, `open_window`, the `driver` feature with `GPUI_KIT_DRIVER` (debug assertions only), the virtual list, and Markdown.
      - **Checked in step 1, each with a fallback:**
        - streaming Markdown (fallback: render the Markdown again on each change);
        - the theme API (fallback: constants in `theme.rs`);
        - headless test windows (fallback: `ui.rs` runs through the driver, file 45);
        - the driver: the `GPUI_KIT_DRIVER=socket:` format, its client crate or wire format, and the commands that `jg-shots` uses (click on an element id, wait for idle, move the pointer, screenshot). If one is missing, the owner is told, as for a runner that cannot render;
        - `img()` from embedded bytes and from bytes in memory, and whether GPUI's image cache keeps frames that `sprites.rs` releases (fallback: `sprites.rs` paints from its own decoded buffers with `canvas`).
    - **`app_settings.rs`:** reads and writes `<folders.config>/settings.toml` with `toml`. It holds the recent projects and `reduce_motion` (default false). This is the app's own config, not project state.

#### 37. `./crates/jg-app/src/service_client.rs` (Create)

*   **Type / Scope**: Rust module, the GPUI entity.
*   **Proposed Changes**:
    - **How tokio runs next to GPUI:** the client runs a small tokio runtime on one background thread, for the socket only. Messages cross to GPUI through an async channel, which a future started with `cx.spawn` reads on GPUI's own executor.
    - **Connect:** it connects to `--socket`, or to `paths::service_socket(&folders, jg_protocol::BUILD)`.
      - If nothing answers, it starts `jamgoblind` from the app's own folder (in M1), and tries every 100 ms for up to 3 s.
      - It never stops another service.
    - **Handshake:** it sends `Hello`.
      - A `VersionMismatch` can only come from a damaged install. The client then shows one error screen with one action: "Reinstall Jam Goblin".
    - **Lost connection:** if the connection drops while the app is open:
      - the app shows a "Reconnecting…" banner;
      - the client starts and connects every 1 s, for up to 10 s;
      - when it succeeds, it sends `OpenProject` and `Subscribe` again, and receives a full snapshot;
      - otherwise, the app shows the one-action error screen.
    - **Data:** it fetches images and audio with `ReadBlob`, and older log lines with `ReadLog`.
    - **Routing:** each `Push` updates the `ProjectModel` whose `ProjectId` it names, or the `RunModel` of its run. `RuntimeStatus` updates the `ToolsModel`. `ServiceNotice` shows as a banner.
    - **`BlobSource`:** the client implements the `BlobSource` trait (`read_blob(project, path) -> bytes`), which the views use. Tests use a version that reads fixture files (file 45).

#### 38. `./crates/jg-app/src/models/` (Create: `mod.rs`, `project.rs`, `run.rs`, `chat.rs`, `tools.rs`)

*   **Type / Scope**: GPUI entities.
*   **Proposed Changes**:
    - **`ProjectModel`:**
      - it holds the latest `ProjectSnapshot`, and replaces it whole on each `Snapshot` push. Tests build it with `ProjectModel::from_snapshot`;
      - it derives:
        - the needs-you list: waiting decisions, check failures and export blockers;
        - the board columns: Ready, Blocked, Active, Done;
        - each department's state, from the department's `RunModel`s.
    - **`RunModel`:**
      - **Run state.** A `RunModel` starts from its `RunSummary` in the snapshot, or empty when a `RunEvent` names a run that the snapshot does not hold. It applies each `RunEvent` of its log whose `index` is at or after the cursor's `lines`, and drops the others. A `text_delta` has no `index` and is never dropped. On `ReplayRestart`, the project removes all of its `RunModel`s.
      - **Text.** It loads earlier lines with `ReadLog`. It joins live `text_delta`s into Markdown, and replaces them with the `message` when it arrives. It keeps the `usage` totals.
    - **`ChatModel`:** the producer chat of one chat log. It loads the log with `ReadLog`, then appends the events of the chat runs. `chat.rs` reads it.
    - **`ToolsModel`:** the latest `RuntimeStatus` of each runtime. Settings and first run read it.
    - **State mapping** (event `state`, then character state, then status line):

      | Run state | Character state | Status line |
      |---|---|---|
      | working | working | Working: `<task title>` |
      | waiting | waiting | Needs you: `<decision title>` (the `decision` of the `state` event) |
      | paused | waiting | Paused until `<HH:MM UTC>`: plan limit reached (or the `reason`) |
      | failed | idle | Stopped: `<reason>` |
| cancelled | idle | Cancelled: `<task title>` |
      | done | done | Done: `<task title>` |
      | no run | idle | Idle |

    - **Several runs in one department.** The department shows its most urgent run, in this order: waiting, paused, working, failed, done. Ties go to the latest start. The status line adds "+N more" when N > 0, where N counts the other runs that are still working, waiting or paused (step 4a: finished runs only added noise, such as "Done: Chat with you +2 more").

#### 39. `./crates/jg-app/src/clock.rs` (Create)

*   **Type / Scope**: GPUI entity.
*   **Proposed Changes**:
    - **`AnimationClock { ms: u64, pinned: bool }`.** `AnimationClock::running()` advances with real time. `AnimationClock::pinned(ms)` stays at `ms`. `main` uses `pinned` when `JAMGOBLIN_PIN_CLOCK_MS` is set.
    - Every animated view computes its frame from this clock, never from its own timer.
    - While the clock is pinned, the app shows every time in UTC.

#### 40. `./crates/jg-app/src/theme.rs`, `./crates/jg-app/src/words.rs` and `./crates/jg-app/src/ids.rs` (Create)

*   **Type / Scope**: Rust modules.
*   **Proposed Changes**:
    - **`theme.rs`:**
      - the Jam Goblin theme, on top of GPUI Kit's theme system, in light and dark;
      - its colours, font and radius come from the theme-token TOML table in `docs/art/style.md` once step 6b decides the style;
      - until then, it uses GPUI Kit's defaults and the bundled font (file 44).
    - **`words.rs`:**
      - every user-facing string, in one table;
      - it uses the studio words (Decision, Task, Second opinion, Usage rights, the department names), and none of the banned words (issue, gate, ledger, commit);
      - a unit test fails if a banned word appears in the table.
    - **`ids.rs`:** stable element ids for the driver and the tests.

#### 41. `./crates/jg-app/src/studio/mod.rs`, `./crates/jg-app/src/studio/character.rs` and `./crates/jg-app/src/studio/sprites.rs` (Create)

> **Removed (2026-12-24):** the clay studio and `jg-clip` are gone. See the [new screens plan](new_screens_plan.md), file 26. This section stays as a record.

*   **Type / Scope**: GPUI views.
*   **Proposed Changes**:
    - **`studio/mod.rs`:**
      - it lays out the room background and the 6 department spots, with the producer in the centre. The producer is one of the 6 departments, not a 7th character;
      - each spot is a `Character` view plus a plain-text status line (file 38);
      - clicking a spot opens that department's view.
    - **`character.rs`:**
      - **Clips.** A character plays one clip at a time: `idle`, `mood`, `waiting`, `done`, `working`, `go`, `home` or `visit-<department>`. Idle and done change between two acts.
      - **State change.** It goes to another clip only in a frame of the loop's `exits` or at its end, so no movement is cut. Between the idle spot and the workstation it plays `go` or `home`. When the clock is pinned, or "reduce motion" is on, it shows the loop of the state at once.
      - **Repaint.** It asks for the next screen refresh, at most 60 times per second, only while the studio is visible and the clock is not pinned. GPUI slows down for an inactive window and in low power mode.
      - **Reduce motion.** With "reduce motion" on (the app setting in file 36), it shows the first frame of each loop only.
      - **Decoding.** `jg-clip` decodes each playing clip on its own thread, 3 frames ahead. The last picture stays until the next one is ready.
    - **`sprites.rs`:** it loads `crates/jg-app/assets/studio/manifest.toml` (schema in file 44), the room and the footstools.
    - **`life.rs`:** the small movements of the room: the candle, the steam, the dust in the sun, the arcade and the music.

#### 42. `./crates/jg-app/src/views/` (Create: `mod.rs`, `root.rs`, `nav.rs`, `department.rs`, `chat.rs`, `needs_you.rs`, `tasks.rs`, `assets.rs`, `rights.rs`, `settings.rs`, `first_run.rs`)

> **Removed (2026-12-24):** the screens are now the shelf, a new game, Play, Parts and Settings. There is no sidebar. See the [new screens plan](new_screens_plan.md), file 26. This section stays as a record.

*   **Type / Scope**: GPUI views.
*   **Proposed Changes**:
    - **`root.rs`:** the window root. It holds the sidebar, the current screen, the "Reconnecting…" banner, the notice banner, and the error screens (damaged install, newer project format).
    - **`nav.rs`:** a sidebar with Studio, Chat, Needs you (with a count badge), Tasks, Assets, Usage rights and Settings.
    - **`department.rs`:** that department's tasks, its runs (with streamed text), and its assets.
    - **`chat.rs`:**
      - the producer chat;
      - it shows the chat log, and streams `text_delta`s with GPUI Kit's streaming Markdown (or its fallback, file 36);
      - the input box is visible but disabled in M1, with the tooltip "Available when agents are connected".
    - **`needs_you.rs`:**
      - waiting decisions appear as cards (options, recommendation, context);
      - check failures and export blockers appear in plain words, with one suggested action each;
      - the action buttons are disabled in M1.
    - **`tasks.rs`:** a board with the columns Ready, Blocked, Active and Done. Each column uses GPUI Kit's virtual list.
    - **`assets.rs`:** an image grid and an audio list. The bytes arrive through `ReadBlob`. Audio plays through `audio.rs`. Each asset shows its usage-rights badge (file 19).
    - **`rights.rs`:**
      - a table of every media file in `game/`, with its sources, plan, commercial status, evidence and badge;
      - the summary "Ready to sell", or "Blocked: N files".
    - **`settings.rs`:**
      - the connected-tools list from `RuntimeStatus`: Claude Code and Codex each show "Installed 2.1.0", "Installed, version unknown" or "Not installed". A last row, "API key or OpenRouter", shows "Coming in a later version" (R2);
      - the "Reduce motion" switch, which writes the app settings.
    - **`first_run.rs`:**
      - it shows when the app starts with no `--open` and no recent project;
      - it holds the welcome text, the tool-check list (the same list as Settings), and the "Make a new game" button;
      - when the service reports that neither Claude Code nor Codex is installed, it says that Jam Goblin needs one of them, and that API keys and OpenRouter come in a later version. It never names one vendor as required;
      - the button is disabled in M1, with the same tooltip as the other M1 actions.
    - **Disabled in M1:** Decide, Approve, Send and "Make a new game". These are listed in `words.rs` and checked in `ui.rs`.

#### 43. `./crates/jg-app/src/audio.rs` (Create)

*   **Type / Scope**: Rust module.
*   **Proposed Changes**:
    - Audio playback with `rodio` on its own thread: play, pause and stop, one sound at a time.
    - It reports progress to the asset view 10 times per second.
    - `Audio::new(AudioMode)`, where `AudioMode` is `Output` or `Disabled`. `main` uses `Disabled` when `JAMGOBLIN_AUDIO=none` is set.
    - It reports "No audio device", and does not panic, when no output device exists or the mode is `Disabled`.

#### 44. `./crates/jg-app/assets/studio/` and `./crates/jg-app/assets/fonts/` (Create)

> **Removed (2026-12-24):** `assets/studio/` is gone. The crew is in `assets/crew/`, cut by `tools/art/crew.py`. See the [new screens plan](new_screens_plan.md), file 26. This section stays as a record.

*   **Type / Scope**: Committed art and fonts, embedded with `rust-embed`.
*   **Proposed Changes**:
    - **Studio files:**
      - `manifest.toml`;
      - `room/`, the background and up to 3 depth layers;
      - `<character>/<state>.ivf`: the clips at 60 frames per second, AV1 with the colour in the top half and the transparency in the bottom half, 2 pixels per point;
      - `<character>/stool.png`: the footstools;
      - one sidecar per clip, in the `Sidecar` format, written by `install_sprites.py`. Its `sources` list the files in `./art-src/studio/<character>/` that the loop was rendered from: the key image, the GLB, the rigged FBX and the `.blend`.
    - **`manifest.toml` schema:**
      - `[room]`: `width` and `height`, the layout size in room pixels (the units of `anchor`), and `layers`, a
        list of tables with `file`, `width` and `height` (image pixels; a layer can have 2 pixels per room pixel);
      - `[[character]]`: `id` (a department), `display_size` (points) and `anchor` (`[x, y]` in room pixels), with `[[character.loop]]` tables, each with:
        - `state`, `frames` and `fps`;
        - `x`, `y`, `width` and `height`, the part of the 384-pixel sprite square that the pictures show;
        - `exits` for a loop, `path` (one position per frame) for a trip, and `anchor` for a loop at a workstation.
    - **Licence of the studio art:** set by open question Q14 before the first public release.
    - **`fonts/`:** Bagel Fat One and Figtree (OFL-1.1). The CI macOS baseline depends on the bundled font, not on the fonts installed on the system.

#### 45. `./crates/jg-app/tests/ui.rs` and `./crates/jg-app/tests/audio.rs` (Create)

*   **Type / Scope**: GPUI Kit UI integration tests, run in headless test windows, or through the driver if step 1 finds no headless test windows.
*   **Proposed Changes**:
    - **`ui.rs`.** Each fixture snapshot is loaded with `jg_store::load_project` (a dev-dependency) and given to `ProjectModel::from_snapshot`. A test `BlobSource` serves the fixture files with `jg_store::read_chunk`. The clock is `AnimationClock::pinned(60000)`. Values are read through the element ids of `ids.rs`. Then:
      - every screen renders without a panic;
      - the needs-you count matches `ProjectModel`'s derived list;
      - the studio shows each department's status line, as given by the table in file 38;
      - the M1 actions listed in file 42 are disabled;
      - with the clock pinned, a state change switches the loop at once;
      - after a replay snapshot, a replayed `state` event changes the department's status line.
    - **`audio.rs`.** With `AudioMode::Disabled`, `audio.rs` reports "No audio device", and nothing panics (step 1). In step 4g, playing a fixture sound in the asset view shows the same text.
    - **Driver fallback.** If step 1 finds no headless test windows, `ui.rs` starts the service and the app as `jg-shots` does, and reads the same values through the element ids.

#### 46. `./crates/jg-shots/Cargo.toml` and `./crates/jg-shots/src/main.rs` (Create)

*   **Type / Scope**: Rust binary, the screenshot runner.
*   **Proposed Changes**:
    - **Command line:** `jg-shots [--fixture <name>] [--compare]`. With no `--fixture`, it runs every fixture. It finds the workspace root from `CARGO_MANIFEST_DIR/../..`, and every path it passes is absolute.
    - **Driver connection:** through the GPUI Kit driver client crate if the Kit ships one, or else through the driver socket's wire format from the Kit docs. Step 1 decides which.
    - **Setup for each run:**
      - set `JAMGOBLIN_HOME` to a new temporary folder;
      - set `JAMGOBLIN_PIN_CLOCK_MS=60000`, `TZ=UTC` and `JAMGOBLIN_AUDIO=none`;
      - set `JAMGOBLIN_CLAUDE_PATH` and `JAMGOBLIN_CODEX_PATH` to the absolute paths of `fixtures/_bin/claude` and `codex` (`.cmd` on Windows), or both to `none` for `cli-missing` and `first-run-cli-missing`;
      - start `jamgoblind` with no replay;
      - start the debug `jamgoblin` with `GPUI_KIT_DRIVER=socket:<driver socket>` and `--open fixtures/<fixture>`;
      - move the pointer outside the window before each capture.
    - **Screens:**

      | Screen id | Route |
      |---|---|
      | `play` | `--open` starts here |
      | `parts`, `settings`, `shelf`, `new-game` | Click from the screen before it |
      | `first-run`, `first-run-cli-missing` | Two extra runs, with no `--open` and an empty `JAMGOBLIN_HOME`: the empty shelf with Claude Code found, then Settings with `none` |

    - **Capture.** For each screen, the runner follows the route, waits for the window to be idle, and sends `screenshot shots/<os>/<fixture>/<screen>.png`.
    - **Comparison (only with `--compare`, which `just shots-compare` passes; CI uses it on macOS):**
      - each image is compared with `shots-baseline/macos/<fixture>/<screen>.png`;
      - an image has changed when more than 0.1% of its pixels differ by more than 8 in any channel;
      - the runner writes `shots/macos/changed.txt` with the screens that changed or are new.
    - **Exit.** It exits non-zero if any screen fails to render, and names the screen. A changed image is not a failure.

#### 47. `./shots-baseline/macos/` (Create)

*   **Type / Scope**: Committed baseline images.
*   **Proposed Changes**:
    - One PNG per fixture and screen, made by the CI macOS job.
    - After the owner approves a screenshot round, `just shots-accept <run-id>` downloads that run's artifact, and the implementer commits it here.
    - It is the reference for the list of changed images.

#### 48. `./art-src/studio/` (Create, Git LFS for `.blend`, `.glb` and `.fbx`)

> **Removed (2026-12-24):** the clay sources are only in the git history. The ink crew is in `art-src/brand/crew/`. See the [new screens plan](new_screens_plan.md), file 26. This section stays as a record.

*   **Type / Scope**: Source art for the app's own studio.
*   **Proposed Changes**:
    - One folder per character, holding:
      - the approved key image;
      - the approved turnaround sheet and its 4 views;
      - the `.blend` file with the model, the rig and the loops;
      - `build.py`, the Blender script that Astra wrote, so the build can be read and repeated.
    - Each file has its own `<file>.json` sidecar in the `Sidecar` format (file 19), with `seed`, `url` and `content_hash` filled.
    - The room has its own folder.

#### 49. `./tools/art/` (Create: `common.py`, `image.py`, `views.py`, `review.py`, `pilot.py`, `placeholder.py`, `install_sprites.py`, `models.toml`, `README.md`, and `blender/`)

> **Removed (2026-12-24):** only `common.py`, `image.py`, `crew.py`, `review.py`, `models.toml` and `blender/digits.py` are left. See the [new screens plan](new_screens_plan.md), file 26. This section stays as a record.

*   **Type / Scope**: Python 3.11 development tools, plus Blender Python scripts.
    - **Dependencies:** Pillow and the standard library.
    - **Keys:** `OPENROUTER_API_KEY`, read from the environment or from `.env`, and never printed.
    - **Spend:** every paid script takes a required `--step 6b|6c|6d`. It reads the call's price from `price_usd` in `models.toml`, and refuses a call that would pass that step's cap: $10 for 6b, $40 for 6c and $100 for 6d. It adds the cost to that step's total in `tools/art/out/spend.json`. The owner can raise a cap with `--cap <usd>`, which is recorded in `spend.json`.
*   **Proposed Changes**:
    - **Reuse of the owner's Bevy template** (`github.com/yonson2/bevy_new_mobile_game_2d`, `tools/`):
      - **copied and adapted:**
        - `image.py`, changed to write the `Sidecar` schema of file 19;
        - `review.py`, which keeps the template's "Copy verdicts" button;
        - the shape of `models.toml`;
      - **not used:**
        - `pixellab.py`, `audio.py` and `encode.py` (they belong to M4);
        - `sheet.py`;
        - `ledger.py` (replaced by the rights records here);
        - `check-docs.py`;
      - **new:** `common.py`, `views.py`, `pilot.py`, `placeholder.py`, `install_sprites.py` and `blender/`.
    - **`models.toml`:** the dated picks, read by the scripts:
      - key images and turnaround sheets: `openai/gpt-image-2.6-sunburst` at `high`, through OpenRouter;
      - drafts: MAI-Image-2.7-Flash;
      - `price_usd` for each preset, so a script knows a call's cost before it makes the call.
    - **The scripts and their command lines:**
      - **`image.py <prompt or @file> --out <dir/name> --step 6c [--preset key|turnaround|draft] [--n N] [--ref <image> ...]`:** generates images through the OpenRouter images API, and writes each PNG with its sidecar.
      - **`views.py <sheet>`:** cuts a turnaround sheet into 4 square views (front, left, back, right) at one scale and one ground line, each with its sidecar. Astra and `pilot.py` compare renders with these views.
      - **`placeholder.py`:** writes the placeholder silhouettes, the manifest and their sidecars (file 44). It needs no network.
      - **`install_sprites.py`:** copies the approved loops from `tools/art/out/render/` into `crates/jg-app/assets/studio/`, and writes `manifest.toml` and the loop sidecars (step 7).
    - **`blender/`:** Blender Python scripts, run headless with `blender -b <file> -P <script> -- <args>`.
      - Each character's model, rig and loops come from Astra's own `build.py`, kept in `art-src/studio/<character>/`. The loops follow these rules:
        - 4 loops: idle, working, waiting and done;
        - hands use IK onto fixed prop targets: keyboard, brush, desk;
        - each loop has 12 distinct frames, 0 to 11. The pose that would come after frame 11 equals frame 0, and it is not rendered, so the loop closes with no repeated pose.
      - **`render.py`:** renders each loop with these settings:
        - a fixed orthographic sprite camera, facing the character's front, 30 degrees above horizontal, the same
          camera as the room (owner, 2026-12-20; it was 15 degrees);
        - one scale and one ground line for every character, so relative heights show; it stops if a mesh leaves the frame (owner, 2026-12-18);
        - with `--blink`, the blink action too, keeping only the frames that differ from the idle as `blink-NN.png`;
        - the shared 4-light rig from `style.md`;
        - transparent film;
        - 384 × 384 frames, 12 per loop;
        - output to `tools/art/out/render/<character>/<state>/`. Only `install_sprites.py` writes the app's assets.
      - **`room.py`:** builds the room diorama and renders it to a background and up to 3 depth layers.

      These scripts are the reproducible path. The official Blender Lab MCP is used only to explore and to look up the API. Every result must end up in a script.
    - **`pilot.py`:** measures the outputs of the step 6c pilot and writes a CSV. It generates nothing. The measures:
      - silhouette overlap (IoU) of the model against each of the 4 turnaround views, rendered at the same orthographic angle;
      - the loop seam: the motion from frame 11 to frame 0, against the average motion between neighbouring frames;
      - render seconds per frame;
      - spend;
      - agent minutes and human fixes per loop, entered by hand.

      People rate the pattern fidelity, and the skinning defects at the wrist and the elbow, on the review page.
    - **`review.py <batch>`:**
      - it builds a static HTML page for each batch, with key images, mesh turntables, and looping sprite previews at the manifest fps on light and dark tiles;
      - it has approve and re-roll buttons, and a note for each item;
      - "Copy verdicts" copies the verdicts as JSON, and the owner pastes them into `tools/art/out/verdicts/<batch>.json`.

#### 50. `./docs/research/models.md`, `./docs/art/style.md` and `./docs/art/pilot.md` (Create)

*   **Type / Scope**: Documentation.
*   **Proposed Changes**:
    - **`models.md`:**
      - dated sections, with the 2026-12-16 investigations first (from research sections 8 and 9);
      - the rule of this plan: re-check before a production batch if the last section is older than 14 days.
    - **`style.md`:** written in step 6b. It holds:
      - the chosen style;
      - its key prompt fragments;
      - its palette;
      - the shader settings;
      - the theme tokens for `theme.rs`, as a TOML table.
    - **`pilot.md`:** written in step 6c. It holds:
      - the metrics table and the owner's ratings;
      - the agent and the pipeline that was used;
      - the cost and the time per approved loop.

#### 51. Existing planning files (Move)

*   **Type / Scope**: Documentation housekeeping.
*   **Proposed Changes**:
    - `concepts_brief.md` moves to `docs/designs/jam_goblin_brief.md`.
    - `research_findings.md` moves to `docs/research/2026-12-16-findings.md`.
    - The links and the section citations in this design are updated to match.

### Verification Plan

*   **Compilation/Build:** `cargo build --workspace` on macOS, Windows and Linux in CI.
*   **Unit and integration tests:** `just test` covers:
    - the domain round trips and the fixture expectations;
    - event parsing;
    - the protocol frames;
    - the service behaviour against the real binary (including the Claude Code check with the fake program);
    - the UI render tests;
    - the audio test.
*   **Static analysis and linting:**
    - `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings`;
    - `cargo deny check licenses`;
    - the banned-words test in `words.rs`;
    - the sprite memory budget check.
*   **Test coverage requirement:**
    - `jg-domain` and `jg-store` each reach at least 85% line coverage (the CI job `coverage`).
    - The other crates have no numeric target in M1.
*   **E2E and visual:**
    - `just shots` produces every screen for every fixture on all 3 OSes in CI, kept as artifacts.
    - The CI macOS job lists the changed screens.
    - The owner reviews the list of changed macOS images and the running app (`just dev`).
    - The code track is done when the owner approves the screens of all 8 fixtures and both first-run screens.
    - M1 is done when steps 1 to 7 are done and the owner approves the M1 screens with the final sprites. **Done on
2026-12-21:** the owner approved the M1 screens with the final sprites and the room.
*   **Performance (Product Goal 8, measured on the owner's Mac; each line passes at its number):**
    - cold start to the first frame under 1 s, with `JAMGOBLIN_TIMING=1`, median of 5 runs;
    - idle memory (RSS) of the app and the service together under 200 MB, measured after 60 s with `decision-waiting` open;
    - the studio with 6 animated characters below 5% of one core on Apple Silicon (a proposed target, part of Q11);
      - Measured on 2026-12-23, optimized build, M1 Pro, `studio-busy`: 82% of one core and 0.57 W at 60 fps. The 12 fps loops took 14% and 0.03 W, so they missed the target too. The owner chooses the new number (Q11).
    - the 10,000-item scrolling target is measured in M3, when real task volumes exist.
*   **Art acceptance:**
    - **Step 6c** is done when `pilot.md` records the choices.
      - The pipeline goes ahead only if at least 2 of the 3 pilot characters each get 2 approved loops, with 2 or fewer human fixes (defined in step 6c), at most 2 hours of agent time for each model and rig, and at most 1 hour of agent time per loop, within the $40 cap.
      - If the pipeline fails the rule, the owner decides again between this method and image-model frames.
    - **Step 6d** is done when:
      - every character and state has a sidecar;
      - the owner has approved every loop on the review page;
      - the spend is within the $100 cap, or the owner approved more.

*Drafted with EGM*
