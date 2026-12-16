# Jam Goblin: an AI game studio for people who cannot code

* **Author:** Peter
* **Date:** 2026-12-16
* **Inputs:** `research_findings.md` (all research, with sources), the owner's template `yonson2/bevy_new_mobile_game_2d`, the `saas-animation` skill, and a review by 7 independent Goldfish reviewers.

## Overview

Jam Goblin is a free, open-source desktop app. A person with no coding or game-development experience uses it as the **game director** of an AI game studio. The app shows the studio: art, music, story and code departments, a general chat, and a queue of decisions that only the director can make. AI agents do the work: design, code, art, sound, voice, story, and at the end a promo website and a trailer.

The agents run on the user's own AI subscriptions. The app starts each vendor's official, unmodified command-line tool (Claude Code, Codex), and that tool holds the login, the same way T3 Code does it. Users without a subscription can use API keys or OpenRouter. Media comes from MCP servers: PixelLab (2D art), fal (images, 3D meshes, video), ElevenLabs (voice and sound effects), Suno (music) and Blender (3D).

The app is built in Rust with GPUI and GPUI Kit 1.0 (the UI framework behind Zed). macOS is tested first. Windows and Linux are built from day one.

**Why it is useful:** a game needs art, story, music, code and game feel, and today's agents need much steering to get there. The owner's template already writes this steering down as rules for one agent: gates where the owner decides, one issue per commit, independent second readers, an asset licence ledger, review pages. Jam Goblin turns that process into a studio that a non-programmer can run. As models improve, the same studio produces better games.

**Users, in order:** the owner, then a programmer friend, then friends, then the public through GitHub and a website.

## Analysis

### The biggest objections (ranked)

**1. The "producer agent" should not run the studio.** All 7 reviewers raised this.
- **What fails:** on a subscription, one long producer session is one vendor CLI session. Its context grows and is compacted, so decisions get lost. If it crashes, the whole studio stops. It also cannot hold all the context and still keep the reviewers independent.
- **Proposed fix:** plain Rust code in the app owns the loop. It schedules tasks, decisions and reviewers from the project's tracker files. The LLM is called for short planning steps: turning the director's answers into tasks at the start of a milestone, and summing up at the end. It writes only through the tracker, using a tool the app provides (for example `jg task close`).
- **Open question:** what would a standing producer decide that the decisions and the tracker do not decide already?

**2. One subscription is shared by many agents.**
- **The risk:** parallel Opus or Fable workers plus reviewers (each reviewer reads, re-reads and checks) can use up a weekly limit in hours. The owner's view is that this is manageable with model tiers. The reviewers' point is about the *number of calls*, not the model tier.
- **Proposed fix:** a quota scheduler in the app.
  - Default to one worker plus the planning step.
  - Show a usage bar for each agent.
  - On a rate-limit signal, pause and save state. Do not switch to a weaker model without asking.
  - Optionally run reviewers on a second vendor. This adds quota and makes reviews more independent.
- **Not verified:** whether Fable 5.2 is available on subscription plans, and whether the CLIs report usage in their streamed output.

**3. The seed-data UI has no data model under it yet.** Without a fixed project format and event format, the seed data becomes throwaway work.
- **Proposed fix:**
  - A game is a git repository with an engine-neutral layout, plus a `jamgoblin.toml` file (schema version, template version, engine, pinned engine version). Any app database is only a cache that can be rebuilt from the repository.
  - Agent runs produce one versioned, append-only event log (JSONL).
  - Seed data is a set of example repositories and event logs, loaded through the real parser. One example state each for: a decision waiting, review findings, a failed check, an export blocked by licence, a CLI missing or rate-limited, and "the director is needed".

**4. The UI milestone does not test the core bet.** A UI on seed data tests the look. It does not test "a non-programmer can direct agents to a game they can ship". The best agent completes only 41.5% of whole-game tasks on a Godot benchmark.
- **Proposed fix:** run a test called "R0" next to the UI work. Port the template's process to Godot as a template plus skills. Then have a non-programmer make one jam-sized game with Claude Code alone. That run also produces real seed data for the UI.

**5. The process is written for developers.**
- **The problem:** setup can mean 1 to 2 CLIs, Godot, 4 to 5 media accounts, the Android NDK and Xcode. The template also expects the owner to push commits and run `just check`.
- **Proposed fix:**
  - The first session needs one AI sign-in. Ask for each other tool the first time it is needed, in studio words.
  - Keep git hidden behind Decisions, Tasks, Versions and Publish.
  - Every error says what stopped and gives one action. Raw logs go behind "Details for a programmer".
- **Rename in the UI:** Gate becomes Decision, Issue becomes Task, Fresh read becomes Second opinion, Ledger becomes Usage rights. Use "director" only, not "owner".

### Secondary risks

- **Vendor CLI changes.** The output formats change, and the CLIs update themselves.
  - Write one driver per vendor, each with a tested version range and tests that replay recorded transcripts.
  - Unknown output shows as plain text and never crashes the app.
  - Keep ACP as the generic fallback.
- **Plan detection may not exist.** Suno has no public API, and plan detection is not verified for ElevenLabs, PixelLab or fal.
  - When an asset is made, record the provider, the plan and the evidence in its sidecar file. An unknown plan blocks a commercial export.
  - Show a "sellable" badge at creation time, not as a surprise at export. Treat free-plan assets as placeholders.
- **GPUI Kit gaps.**
  - There is no audio or video player, but music, voice, SFX and trailer review all need one. Candidates: rodio or symphonia for audio; the OS player or an ffmpeg helper for video.
  - Kit 1.0 is 2 days old, and GPUI is pinned to a Zed git commit.
  - Some Zed crates are GPL or AGPL, so check the licence of every dependency.
- **Too many combinations.** Agent runtimes x media providers x engines x target platforms x host OSes.
  - Use small interfaces (`AgentRuntime`, `MediaProvider`, `EnginePack`) and a published support table. Cut every combination that has no automated test.
  - iOS builds need a Mac and a paid Apple developer account, and the app cannot install Xcode for the user.
- **The process is written in two places.** Prose rules for the agents and a Rust state machine will drift apart. Keep one versioned "process pack": decisions, states, review points and reviewer roles in TOML, prose in markdown with stable IDs, and generate the agent instructions from the pack.
- **Agents conflict when they write at the same time.**
  - Godot scene and project files conflict under parallel writes. Give each task its own git worktree and merge one at a time.
  - Media departments write only to raw asset folders.
  - Kill whole process trees (process groups on Unix, Job Objects on Windows). Give Blender and trailer renders an exclusive slot.
- **Rules are not enforced, only asked for.** Reviewer read-only limits depend on the agent obeying them, CLI permission prompts mean nothing to a non-programmer, and the Blender MCP can delete data.
  - Start reviewers with read-only tools, and let the app run the git guard itself and log what it reverted.
  - Translate permission prompts into plain words, and take a restore point before risky steps.
- **Media spend and tracing.**
  - Route media calls through one metering layer with a budget per project and per task, and ask before costly calls.
  - Give every action one trace id: decision, task, run, tool call, asset, usage-rights row, export.
  - Add a "send diagnostics" bundle with keys removed. No telemetry by default.
- **Smaller points.**
  - Keep model names and tiers as dated data, not in code.
  - Confirm the licences of the `saas-animation` skill, `godot-mcp` and the community Blender MCP. The template's demo art and sound cannot be reused.
  - The product name and logo cannot contain "Claude".
  - The trailer step adds Node, Chrome and opencv to the install list, and the skill does not name Linux.

### Contradictions and how to resolve them

| Contradiction | Resolution |
|---|---|
| Strict process vs a user who cannot code | The director sees only taste, scope, money and shipping decisions. Every other check runs by itself and reaches the director only through one "needs you" queue. "Not verified" is shown honestly. |
| A producer that holds all context vs independent reviewers | Turn it around: code owns the loop, the LLM only plans. |
| Bevy (owner's preference) vs Godot (agent evidence) | Put an engine contract (create, check, screenshot, replay, export) between the app and the engine. Ship one engine first. (Resolved 2026-12-16: Godot for v1, Bevy dropped.) |
| Best models vs limited quota | Keep the model tier and control the number of calls. Queue work into usage windows. A pause becomes the director's review time. |
| Strict licence rules vs easy creation | Check when a provider is connected, record at creation, block only a commercial export. |
| A polished UI vs fast iteration | The core has no UI and GPUI is only the view. `gpui_kit::driver` screenshots let agents see the app they are building. |
| "All in" scope vs a very small team | Departments are plugins over shared objects (task, asset, decision, build), added one at a time on top of one working slice. |

### Ideal final result

The director makes only the decisions that belong to them. Every other step schedules itself, checks itself, proves its usage rights and builds itself. The studio *is* the game repository. Jam Goblin is a window onto it that enforces its rules, and it adds little that the template, the vendor CLIs and the engine do not do already.

## Goals vs. Non-Goals

The owner decided on an "all in" scope. The reviewers propose an order of delivery. They do not remove any scope.

| Stage | First user | In scope |
|---|---|---|
| R0 | owner | No app. The template process ported to Godot as template plus skills. One jam-sized game made with Claude Code. |
| R1 | owner | GPUI app, tested on macOS, Windows and Linux built in CI. Godot 2D, desktop and web export. Claude Code driver. Decisions, tasks, "needs you" queue, review of images and audio. PixelLab and ElevenLabs. Usage rights block commercial export. UI built first on seed data from R0. |
| R2 | programmer friend | Codex driver, API key and OpenRouter path, toolchain installer, Windows and Linux tested, diagnostics bundle. |
| R3 | friends | 3D (Blender, fal), Suno music, story department, promo website and trailer. |
| R4 | public | Mobile export, possibly a second engine (Unity is the candidate), parallel department agents if one agent's speed proves to be the bottleneck. |

* **In-scope goals (whole project):** 2D and 3D games; PC, mobile and web targets chosen per game; story, art, music, voice, SFX; promo website and trailer; subscriptions through vendor CLIs and API keys; toolchain check and guided install; independent reviewer personas for each phase; usage-rights tracking; a polished, fast desktop UI on macOS, Windows and Linux.
* **Out-of-scope non-goals:**
  - Console builds. An open-source tool cannot ship console SDKs. Jam Goblin can make a game ready to port, but the user needs their own approved developer account and devkit.
  - Holding or routing users' subscription logins. This is forbidden by Anthropic and Google.
  - Reselling AI usage.
  - Telemetry by default.
  - Strict OS-native controls.
* **Non-goals for R1 only:** mobile, 3D, a second engine, Suno, parallel departments, hand-offs between vendors.
* **Success measure:** a friend who cannot code goes from an idea to a shared web build without opening a terminal. Track: hours to first playable build, how often a programmer had to rescue the game, decisions passed with no rescue, money spent per game, and how often a check passes on the first try.

## Alternatives Weighed

**UI toolkit**
- **Tauri 2 or Electron:** rejected by the author. These are web wrappers, and the author wants a native-feeling, fast, resource-efficient app. (T3 Code and pixel-agents use web UIs.)
- **Crux:** rejected by the author after research. It has no UI layer, so a desktop app needs 3 separate UIs (SwiftUI, WinUI in C#, and nothing native for Linux). Every process and file action is coded on both sides of the bridge.
- **nsh.dev:** chosen first, then rejected by the author after research.
  - It is 2 months old and ships 8 to 25 breaking changes per release, every week.
  - Agents know almost nothing about it.
  - It ships no platform themes, so a Mac look and a Windows look mean two design systems.
  - Its maker, Longbridge, builds its own desktop product on GPUI instead.
- **Qt 6 / QML with cxx-qt:** rejected by the author. It needs three languages (QML, C++, Rust) over a 0.x bridge and LGPL bundling. Branded controls remove the native look anyway.
- **Slint, React Native macOS/Windows, Flutter, Avalonia, Compose, Iced, Dioxus Blitz:** rejected. Slint is deprecating its native styles. React Native has no Linux support. Flutter, Avalonia and Compose are not Rust and use more memory. Iced and Blitz are too immature.

**Engine**
- **Bevy:** rejected by author (2026-12-16) after the engine research. Godot is the v1 engine.
  - **Against it:** 3 breaking releases in 2026 make the models' knowledge stale. It has no mature MCP server, no console path, and no agent benchmark data.
  - **For it:** all code is text, it supports WebGPU on the web, and the template's harness already exists.
  - The decision is open (see below).
- **Unity (corrected 2026-12-16 after a deeper check):** a strong second engine.
  - **For it:** an official Unity CLI and MCP (GA, free), first-party Claude Code and Codex plugins, about 72% on a Unity agent benchmark, mobile and console support, and a high 3D ceiling.
  - **Against it as the first engine:** the ToS allows agents only through Unity-authorized interfaces, and Unity can revoke that. It also needs an account, a 9 to 30 GB install, and has an unresolved MCP connection limit on the Personal plan.
- **Unreal:** agents are now explicitly allowed in the EULA, and the official MCP is not Windows only. But the MCP is experimental with field bugs, assets are binary, the install is about 70 GB, it is weak at 2D, and its web export is experimental. It is a 3D-only option for later.
- **Web stack (three.js / Phaser):** a cheap second engine for web games later. It has no console path.

**Architecture and media**
- **A Bevy-specific model benchmark:** rejected by the author ("the best models perform best"). The reviewers still suggest a small check of first-try pass rates, as a quality metric rather than a model ranking.
- **Google subscriptions through the Gemini or Antigravity CLI:** rejected. Google forbids it and can suspend the account. Gemini models are reachable through API keys only.
- **ElevenLabs for music:** rejected by the author in favour of Suno. ElevenLabs music stays a possible fallback behind one music interface.
- **Forking T3 Code:** rejected. It is Electron. Read its driver code for reference instead.
- **A Godot editor plugin instead of an app:** rejected by the reviewers. GDScript is weak at supervising processes, and the Godot editor intimidates people who cannot code.
- **Proposed, not yet decided:**
  - "The repo is the studio": no producer agent, the tracker becomes an MCP server, and any CLI works the tasks.
  - One CLI session as the producer, with departments as subagents or skills.
  - "Play and pin": the main screen is the running game, and pins on frames become tasks.
  - Template plus skill pack inside the vendor desktop apps (fits R0).

## Key Decisions & Staging for Next Steps

**Decided by the owner**
1. Free and open source, distributed from its own website.
2. "All in" scope, with every target platform chosen per game.
3. UI: Rust, GPUI + GPUI Kit 1.0. Strict OS controls are not required. The UI comes first, built with seed data and improved from screenshots.
4. Cross-platform from day one, with macOS tested first.
5. Subscriptions through unmodified vendor CLIs (T3 Code model), plus API keys and OpenRouter. OpenAI partner program if needed.
6. Model tiers: orchestration on Opus 5.5 or Fable 5.2, most work on Opus 5.5, the hardest tasks on Fable 5.2. Other vendors join when connected.
7. ElevenLabs for voice and SFX. Suno for music. The app checks plans and tells the user when a paid plan is needed.
8. The app checks the toolchain and installs it with the user's permission.
9. A studio view with departments and a general chat. The art direction is open (not pixel art).
10. An independent review loop with personas for each phase of making a game.
11. (2026-12-16) Plain Rust code in the app runs the loop. LLMs are called for short planning steps, not as a standing producer session. The role of the "producer" the director chats with is still to define (see open decision 2).
12. (2026-12-16) Fix the project format (git repo + `jamgoblin.toml`) and the versioned agent event log before the seed-data UI. Seed data = example repos and event logs loaded through the real parser.
13. (2026-12-16) Rejected by author: R0 before or next to the UI. Order is UI first (on seed data), then test the core bet with a real game.
14. (2026-12-16) Engine: Godot only for v1. Bevy is dropped. All engines sit behind one engine interface (create, check, screenshot, replay, export). Unity is a candidate second engine, not decided.

**Open: the owner must decide before `/egm-draft`**
1. ~~Is R0 accepted?~~ Resolved: no, UI first.
2. ~~Producer role?~~ Resolved (2026-12-16): each chat message starts a short, new agent session. The app loads the current state (decisions, tasks, recent results) from the project files. The session answers, changes tasks and decisions through the app's tools, and ends. The producer keeps the judgement calls (re-plan after a playtest, settle a conflict between departments).
3. ~~Engine for v1?~~ Resolved: Godot. Still open: how the seeded replay check works in Godot (its physics is not known to be deterministic).
4. Source of truth: repository files only, with the app database as a cache?
5. Freeze the event schema and `jamgoblin.toml` before the seed-data UI?
6. Default plan assumption and the default number of agents running at once.
7. Budget caps: who sets them, and what happens when a cap is reached?
8. If a plan cannot be detected: block only a commercial release, or every build?
9. Supported CLI version ranges, and whether to turn off CLI auto-update.
10. Which host OS can build which target platform?
11. Audio and video playback in GPUI.
12. Can the director talk to a department directly? Do they ever see the Godot editor or a terminal?
13. Who publishes, and to where, when git is hidden?
14. Licences: the `saas-animation` skill, the GPUI dependency tree, `godot-mcp`.

**Spikes proposed before full build**
- **S1:** a GPUI shell with driver screenshots and audio playback on 3 OSes.
- **S2:** Claude Code and Codex drivers, with recorded transcripts and cancel.
- **S3:** a pinned Godot install, web export, and window-free screen capture.
- **S4:** plan detection for each media provider.
- **S5:** a round-trip parse of the template's issues and ledger.
