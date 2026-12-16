# Jam Goblin: research findings

* **Author:** Peter
* **Date:** 2026-12-16
* **Status:** Input for the brainstorm. Not a design.

Sources were read on 2026-12-16. "Unverified" marks a point that no source confirmed.

## 1. Your template (bevy_new_mobile_game_2d)

The template already holds most of the *process* that Jam Goblin wants to sell:

- Gates where the owner decides (issue 001 "Gate: the game": pitch, player, pillars, scope).
- One issue, one commit. Milestones with an intake and a consolidation.
- Fresh reads: a second agent with no history reviews the work at fixed points.
- An asset pipeline (OpenRouter images, PixelLab pixel art, ElevenLabs audio), a sidecar for each generation, a licence ledger, and review pages where the owner approves art and sound.
- "Eyes for the agent": screenshots with no window, scripted touches, a seeded replay check.
- A dated model investigation (`docs/research/models.md`) that says picks go stale in weeks.

**Implication:** the hard part of Jam Goblin (steering) is already written down as text rules for one agent. A GUI could show these same objects (gates, issues, review pages, builds) as screens. The open question is whether Jam Goblin is "a GUI over this process" or a new system.

## 2. Using the user's subscriptions (like T3 Code)

**How T3 Code does it:** Electron desktop app with its own local server. It runs each vendor's **own, unmodified CLI**, and that CLI holds the login. T3 Code never touches the tokens and does not resell usage. It has dedicated drivers for Claude Code and Codex, and a generic driver for any ACP agent. License: MIT (branding excluded).

**What each vendor allows (late 2026):**

| Vendor | Subscription in a third-party app | Source |
|---|---|---|
| Anthropic | Allowed only if the end user signs in to the **unmodified Claude Code binary**. Not allowed: your own Claude.ai login, routing plan credentials, storing tokens. Agent SDK in a product should use API keys. You may say "runs Claude Code" in text, not in your name or logo. | code.claude.com/docs/en/legal-and-compliance |
| OpenAI | "Sign in with ChatGPT" program. Open-source partners get plan usage. Closed or paid apps need an interest form (limited trial). Token goes to a local `codex app-server`. No resale, no charging for plan use, your own branding. | developers.openai.com/siwc, openai.com/policies/sign-in-with-chatgpt-terms |
| Google | **Not allowed.** Using Gemini/Antigravity CLI OAuth through third-party software can get the account suspended. API keys only. | geminicli.com ToS, Google AI forum (staff status unverified) |
| GitHub Copilot | Copilot SDK (GA June 2026) is built for embedding; `copilot --acp` exists. Redistribution terms unverified. | GitHub changelog |

**History:** OpenCode removed its Claude Pro/Max login after legal requests from Anthropic (early 2026).

**ACP (Agent Client Protocol):** JSON-RPC over stdio. About 50 agents in the Zed/JetBrains registry. It is a usable common layer, but T3 Code still keeps dedicated drivers for the big vendors because ACP loses some vendor features.

**Implication for "pick a model per role":** with subscriptions, you do not pick a *model*. You pick a *vendor CLI*, and that CLI runs its own agent loop. Mixing roles across vendors (Claude orchestrates, Codex codes) means one CLI session talks to another through MCP or through Jam Goblin. Free per-role model choice is only possible on the API-key / OpenRouter path.

## 3. Model benchmarks per role

There is **no benchmark for Bevy or for Rust game work.** The Rust task sets are small and test old models. GameDevBench (Godot) is the closest. It shows that visual feedback (screenshots) raises success by about 11 points, and 2D-graphics tasks are the hardest.

Current leaders (vendor-reported scores, high contamination risk on SWE-bench-family boards, harness changes scores a lot):

| Role | Top picks | Cheaper / open-weight |
|---|---|---|
| Orchestrator / director | Claude Fable 5.2 (AA index #1, $26.5/task), GPT-6.3 Astra (1 point lower, about 1/4 cost), Claude Opus 5.5 (GDPval-AA #1, METR horizon top) | Kimi K3.1 Pro (GDPval-AA #2) |
| Coder | Claude Fable 5.2 / Opus 5.5 (coding agent index), GPT-6.3 Astra (Vibe Code Bench #1), Sonnet 5.5 | GPT-6.2 Sol ($3.2/test), Kimi K3.1 Pro, DeepSeek V4.1 Flash for bulk edits |
| Writer (story, dialogue) | Gemini 4 Carbon (Arena #1), GPT-6 Astra (EQ-Bench #1), Claude Fable 5.x | Kimi K3.1 Pro (EQ-Bench #2) |
| Vision reviewer (screenshots) | Gemini 4 Carbon, GPT-6.3 Astra, Claude Fable 5.2 | no verified cheap open-weight option |

**Implication:** boards will not tell you which model makes good Bevy games. Jam Goblin needs its own small eval (does it compile, do the checks pass, what does a screenshot judge say). That eval could become something only Jam Goblin has.

## 4. The media MCP servers

| Server | Type and auth | Output rights | Verdict |
|---|---|---|---|
| Blender (official Blender Lab) | Local add-on, Blender 5.1+, no auth | User owns renders | Needed only if v1 does 3D. Runs Python that can delete project data. Community server (ahujasid) has more tools but an unauthenticated socket and telemetry on by default. |
| PixelLab | Remote, API token, 120+ tools (characters, animations, tilesets, maps, music, SFX) | User owns output, business use allowed | Strongest fit for 2D. |
| OpenRouter | Remote, OAuth key (7 days, $10 default cap) | Follows each model's terms (unverified) | Useful as the LLM router. Duplicates fal for media. |
| fal.ai | Remote, OAuth | Per model: "Commercial use" vs "Research only" badge | Covers about 70% of media alone (image, 3D mesh, video, audio). |
| ElevenLabs | Remote, OAuth per workspace | Free plan: no commercial use. Paid: commercial. Music: indie games allowed (under $500k revenue), "Studio Games" need Enterprise. | Best for voice and SFX. |
| Suno | Remote OAuth, beta, no public API | Free/Basic: non-commercial. Pro/Premier: commercial within the monthly download allowance. | Higher quality music, but hard to build a product on. Redundant with ElevenLabs music. |

**Implication:** with per-user OAuth, the right to ship an asset depends on **the user's own plan**, not on Jam Goblin. A user on a free Suno or ElevenLabs plan can make a game they cannot legally sell. The template's ledger already tracks licence terms. Jam Goblin would need to enforce it before export.

## 5. Motion graphics skill (saas-animation v2)

Builds 8 to 20 second ads as code (three.js / 2D puppet / Blender), renders 4K with a headless browser, adds sound. It forces a numbered storyboard and owner approval before any build. Paid audio tools run only when the user asks.

**Implication:** it fits as a late "launch kit" step (trailer and site intro). Its storyboard gate is the same pattern as the template's gates. It is not part of making the game.

## 6. UI framework: Crux vs nsh.dev

| Option | What it is | Fit |
|---|---|---|
| **Crux** (redbadger) | Shared Rust core in Elm style. **No UI layer.** You write a separate shell per platform (SwiftUI, Compose, React...). Side effects (spawn a process, stream output, read files) are custom effects coded on both sides. Pre-1.0, since 2022. | Poor as the main choice. It solves "share logic across native mobile and web". It does not solve your hard parts: rich desktop UI and heavy local process I/O. You still need a UI framework. |
| **nsh.dev** (Native Shell, Longbridge) | Rust engine that renders with native widgets on each platform. Apps in TSX or Rust. Has WebView, Video, AudioPlayer. No built-in subprocess API. **Repo is 2 months old**, v0.10 today, releases every few days. | Promising on paper, very high risk now. Revisit in 6 to 12 months. |
| Tauri 2 | Rust backend (tokio, processes, PTYs, file watching) + web UI | Best fit. Mature web parts exist for chat, diffs, terminals, media. Bevy WASM can run in the webview (unverified in WKWebView) or as its own window. |
| Electron | What T3 Code and pixel-agents use | Most mature, heavy, Rust needs a sidecar. |
| Dioxus, GPUI, egui, Bevy UI | | Dioxus is a possible all-Rust option. GPUI desktop only. egui and Bevy UI are not polished enough for non-programmers. |

### 6b. Deep dive: Crux vs nsh.dev (owner rejects web wrappers; choice is between these two)

| Question | Crux | nsh.dev |
|---|---|---|
| UI codebases for macOS + Windows + Linux | 3 (SwiftUI, WinUI 3 in C#, and no native Linux shell exists: only Tauri or a terminal UI) | 1 |
| Custom look | Depends on each shell, built 3 times | Full. Native views, but `nsh/base` is unstyled and the app owns the look: Tailwind 4 classes resolved natively, shadows, gradients, transitions, springs, custom fonts. Linux draws no backdrop blur. |
| Custom drawing (pixel-art office) | Per shell (SpriteKit, Win2D, ...) | `Canvas` (Canvas2D subset, sprite-sheet slicing, animated values redraw with no JS), WGSL `Shader`, `gpuView` with your own wgpu renderer. **No nearest-neighbour scaling option found**: pixel art may blur on Canvas. |
| Built-in widgets | None | Virtualized List/Tree/DataTable, streaming Markdown `TextView`, `Editor`, `DiffView`, `RichEditor`, `Video`, `AudioPlayer`, `Terminal` |
| Processes | Custom effect coded per shell, or Rust middleware ("may change more") | `process.spawn` streams stdout, kills the process tree. Its gallery "AI Chat" demo already spawns Claude and Codex CLIs. No PTY and no file watching: about 100 to 200 lines of Rust (estimate). |
| Bevy preview | Per shell | Hosts native views and wgpu. Sharing a wgpu device with Bevy needs the same wgpu version (nsh uses wgpu 30): unverified. Safe path: Bevy in its own window. |
| Screenshot loop | Per-platform tools | `nsh test --target macos/windows/linux` drives real windows and saves PNGs; `--fps`; `--attach` to a running session |
| Agent support | Good mdBook docs, no llms.txt | llms.txt, docs as `.md`, AGENTS.md, skills |
| API churn | Low (1 to 3 breaking items per recent release) | High: 8 to 25 breaking items per release, 6 releases in about 5 weeks |
| Production users | Proton, Photoroom (vendor claim) | None confirmed. Longbridge's own desktop app uses GPUI, not nsh. |
| Performance (vendor numbers) | n/a | macOS window on screen in 146 to 165 ms (raw AppKit 132 to 139 ms), 26 MB footprint, 100k-row table at p95 2 to 4 ms per frame |

**Crux core + nsh shell:** no example exists. It works in principle, but Crux pays off only when several different shells share one core. With one nsh shell, a plain Rust domain crate gives most of the same benefit.

**Recommendation:** nsh.dev, "mixed" template (TSX + Tailwind for the UI, Rust modules for orchestration, PTY and file watching). Pin the version.

**Proposed 1 to 2 day spike (proves or kills the choice):**
1. A Rust module spawns `claude -p --output-format stream-json` and streams into a Markdown `TextView`.
2. A Canvas with 10 animated sprite-sheet characters at 4x scale. Check that pixels stay sharp. Fallback: `gpuView` with a nearest-neighbour sampler.
3. Bevy inside `gpuView`, or Bevy as its own window.
4. A virtualized `Tree` with 10,000 files.
5. `nsh test --fps` with screenshots on macOS, Windows and Linux. Pass: sharp pixels, 60 FPS, smooth streaming, screenshots match on all 3.

### 6b-2. nsh.dev: per-platform native look

- **Native at no extra cost:** menu bar, context menus (`Menu.popup`), tray, file dialogs, notifications, alert sheets, window chrome (traffic lights, snap layouts), and backdrops (macOS vibrancy and Liquid Glass on macOS 26; Windows 11 Mica, Mica Alt, Acrylic). Text input is NSTextField on macOS.
- **Drawn by nsh, look is your work:** Button, Checkbox, Switch, Select, Tabs, Toolbar, Slider, Dialog, Popover, Tooltip, and more. On Windows everything is drawn with Direct2D: no Win32 or WinUI controls. On macOS there is no NSButton and no unified NSToolbar.
- **No macOS or Fluent theme ships.** There are no `macos:` or `windows:` Tailwind prefixes. Tools to build them exist: `platform.os`, `platform.select`, `macos={{}}` / `windows={{}}` props, `setTheme()`, `accentColor()`, `colorScheme()`, `reduceMotion()`.
- **Cost:** a design system with two looks (macOS guidelines and Fluent 2) for about 15 to 25 controls. Hello-world footprint is about 23 MB, 4 to 8 MB more than raw AppKit.

### 6b-3. Wider survey: other native (non-web) UI toolkits

| Toolkit | Look on Mac / Windows | Rich widgets for this app | Rust | Agent tooling | Verdict |
|---|---|---|---|---|---|
| **GPUI + GPUI Kit 1.0** (Zed; Kit by Longbridge, 1.0 on 2026-12-14, 23k stars) | Custom-drawn, Zed-like | 75+: virtual list/tree/table, code editor (LSP), diff, Markdown, dock. No video/audio player | Pure Rust | `gpui_kit::driver` drives windows, screenshots without focus; ships CLAUDE.md, skills | Best on widgets, speed, Rust, agents. Fails "Mac controls on Mac" literally. Used by Zed and Longbridge Pro. |
| **Qt 6 / QML + cxx-qt** | macOS style drawn with native frameworks (some controls fall back); Fluent WinUI 3 emulated | TreeView, Multimedia, Markdown; diff/kanban custom | Via cxx-qt 0.10 (0.x); official Rust bridge only a preview | Huge training data, stable API, offscreen shots (unverified) | Closest to platform look in one codebase. Three languages (QML, C++, Rust), LGPL bundling. Branding removes the native look anyway. |
| Slint | Fluent default everywhere since 1.16; Cupertino/native styles being phased out | No tree, editor or video | Yes | Built-in MCP: screenshots, element tree, input | Native look deprecated. |
| React Native macOS + Windows | AppKit on Mac; Windows drawn with Composition (not WinUI) | Good | No | Good | No Linux. |
| Flutter, Avalonia, Compose | Custom-drawn | Good | No | Good | Not Rust, not native; Flutter 200+ MB, Compose 500 MB RSS. |
| Iced, Dioxus Blitz | Custom / HTML | Few | Yes | Some | Too immature. |
| SwiftUI + WinUI 3 + GTK | Most native | Per platform | Via UniFFI | Per platform | 3 UIs: same objection as Crux. |

**Signal:** Longbridge makes both nsh and GPUI Kit, and its own desktop product (Longbridge Pro) is built on GPUI, not nsh.

## 6c. Game engine for agent-built games

| | Godot 4.8 | Bevy 0.20 | Web (three.js / Phaser) | Defold 1.14 | Unity 6 | Unreal 5.8 |
|---|---|---|---|---|---|---|
| Project as text | Yes (`.tscn`, `.tres`, `project.godot`) | Yes, all Rust code (text `.bsn` files still planned) | Yes | Mostly (unverified) | YAML + GUIDs, brittle | Binary `.uasset` |
| Headless checks | CLI export, `--script`, `--write-movie`; real screenshots need a non-headless run; MCP servers (godot-mcp 7.1k stars) | `cargo build/test`, offscreen shots in code; no mature MCP | Browser automation | Unverified | `-batchmode`, official MCP is beta and needs a subscription | Official MCP experimental, Windows only |
| Iteration | No compile (GDScript) | 2 s rebuild with dynamic linking, slow first build, hot-patching | Instant | Fast | Slow domain reload | Slow C++ builds |
| Agent evidence | GameDevBench (Godot only): Opus 5.5 xhigh 70.6%. GameCraft-Bench (Godot, whole games): best 41.5%, weak on presentation | None | Most public vibe-coded games | None | None | None |
| API stability | Stable | 3 breaking releases in 2026: model knowledge goes stale | Stable | Stable | Stable | UE6 announced |
| Consoles | Free from 2027 (W4 tech donated 2026-12-04), only for licensed console developers | None | None | Switch, PS4/5, Xbox, free after approval | Official programs | Official programs |
| Web export | WebGL2 only, no C# on web | WASM, WebGL2/WebGPU | Native | Yes | Yes | No |
| Licence | MIT | MIT / Apache-2.0 | Varies (MIT) | Free, own licence | Free to $200k, then $2,310/seat/yr | 5% above $1M |
| Install | One binary, about 100 to 150 MB | rustup + platform toolchain (GBs) | Node | Small | GBs + account | Tens of GBs + account |

**Research recommendation:** Godot 4.8 + GDScript as the default engine. Web stack second (cheap to add). Bevy as an opt-in advanced track, with a pinned version per project and migration guides bundled for the agents. Two engines double the harness, skills, export, installer and CI work.

### 6c-2. Deeper check of Unity and Unreal (corrects parts of the table above)

[V] verified in an official or primary source, [R] third-party report, [U] unverified.

**Unity 6.7 LTS (2026-12-09; Unity 7 with CoreCLR targets Q1 2027)**
- **Official agent path is GA and free [V].** Unity CLI 1.0 (GA 2026-11-12, now 1.3.0) runs on Windows, macOS and Linux. It installs editors, creates projects (`--no-cloud`), opens in batch mode with no display, runs tests (JUnit), builds, and has `unity setup claude|codex`. `unity mcp` gives `eval` (run C# in the live editor) and capture tools. Official Unity plugins for Claude Code and Codex shipped in September 2026 with about 30 skills. MCP through the CLI is free and uses no credits. The earlier "needs a subscription" claim is out of date.
- **Terms risk [V].** ToS section 17.2(ff) (updated 2026-11-16) bans access by AI agents or MCP clients unless it is "Authorized Agentic Access" through a Unity-designated interface. Unity can revoke this at any time. Unity support said on Reddit that it covers only cloud services and the Asset Store [R], but the text does not say so. Jam Goblin would have to use only the official CLI and MCP.
- **Open point:** the pricing page lists MCP connection limits per plan (3 Pro, 5 Enterprise, possibly 1 for Personal [U]). This conflicts with "no concurrency limits".
- **Agent evidence [V].** UnityBench-Mini3D (Oct 2026): GPT 5.6 Sol + Codex 72.5%, Claude Opus 5 + Claude Code 71.8%. Scene building and asset wiring are the weakest category. A cross-engine benchmark (3AGameFactory, Dec 2026) says Unity and Unreal projects often miss scene files and misconfigure components.
- **Headless screenshots:** batch mode does not render by default; workaround is a RenderTexture or a GPU run [R].
- **Install:** account needed; editor about 9 GB, about 30 GB free space to install [R]. Personal free under $200k, Pro $2,310/year, no runtime fee.
- **Targets:** WebGL2 and WebGPU, mobile, consoles. Strong 2D and high 3D ceiling.

**Unreal 5.8 (5.9 in preview; UE6 Early Access end of 2027)**
- **Official MCP is experimental [V]**, local HTTP with no authentication, with toolsets for actors, Blueprints, materials, tests and scene capture. The editor's Assistant panel runs Claude Code or Codex over ACP. The docs do not limit it to Windows: the earlier "Windows only" claim is not supported.
- **Field reports [R]:** lost sessions, saves that report success but save nothing, very large outputs, no simulated input.
- **EULA [R]:** update 23 (2026-12-10) explicitly allows use through AI agents.
- **Agent evidence [V]:** GameEngineBench (UE5 C++) best 46.4%. C++ beats Blueprints by 30 to 43 points.
- **Install:** about 70 GB unpacked on Linux [R], no official unattended install [U]. Web export experimental in 5.9 (WASM + WebGPU). Paper2D (2D) gets no new features.

**Head-to-head** (benchmarks use different tasks, so the numbers are not directly comparable)

| | Godot 4.8 | Unity 6.7 | Unreal 5.8 |
|---|---|---|---|
| Project as text | Yes | YAML; edit through editor API | Binary |
| Official agent path | Community MCP only | Official CLI + MCP, GA, free | MCP + ACP panel, experimental |
| Terms for agents | MIT, none | Only through Unity-authorized interfaces, revocable | Agents explicitly allowed |
| Headless screenshots | Needs a non-headless run | Needs a GPU or RenderTexture | Offscreen unreliable on Linux |
| Agent benchmark | 70.6% (GameDevBench) | about 72% (UnityBench) | 46% (C++) |
| Install / account | about 150 MB, none | 9 to 30 GB, account | about 70 GB, account |
| Web | WebGL2 | WebGL2 / WebGPU | Experimental (5.9) |
| 2D / 3D ceiling | Strong / medium | Strong / high | Weak / highest |

**Updated ranking:** Godot 1, Unity 2 (now a better second engine than Bevy for mobile and high-end 3D, inferred), Unreal 3 (3D-only option for later).

**Consoles:** an open-source tool cannot ship console SDKs (NDA). Jam Goblin can make a project ready to port. The user needs their own approved developer account and devkit.

## 7. agent-office and pixel-agents

- **pixel-agents** (10.7k stars, MIT, VS Code extension + `npx` web app): agents are pixel characters whose animation follows real activity (typing = editing, speech bubble = needs you). It reads Claude Code hooks, falls back to JSONL transcripts, runs agents in real PTYs and worktrees, and gives agents an MCP to launch and message each other. Claude Code only, on purpose.
- **agent-office** (25 stars, MIT, Python + vanilla JS): watches 5 CLIs through hooks. Very wide, very shallow (Gemini gives only busy/idle), and crowded with decoration (arcade, aquarium, XP).

**Borrow:** animation driven by real events; one "needs you" queue; a context-left bar and a plan-usage bar per agent; save/keep/discard per worktree; a tutorial run by a real agent.
**Avoid:** decoration that hides the game's status; raw terminals and "skip permissions" toggles for non-programmers; many runtimes supported badly.

## 8. Image models for the studio sprite frames (read 2026-12-16)

Sources: OpenRouter `GET /api/v1/images/models` (68 models), fal `GET /v1/models` (652 models with licence tags), Artificial Analysis text-to-image and editing boards (no date shown), Arena text-to-image, image-edit and multi-image-edit boards (dated 2026-12-08).

| Role | Model | Price at 1K | Alpha | Ranks | Notes |
|---|---|---|---|---|---|
| Generation (key images, rooms) | `openai/gpt-image-2.6-sunburst`, high | about $0.053 | Yes | AA T2I #1, Arena T2I #2 | Testers find its illustration output richer than NB3's |
| Edit (frames) | `google/nano-banana-3` edit ("NB3") | about $0.034 | Native, kept through edits | AA edit #5, Arena edit #4, multi-image #2 | Best consistency evidence: character-consistency Elo 1053 vs 1016 for GPT 2.5 (secondary source); 1.1% vs 24.5% pixels changed on a one-object edit. 14 references. SynthID watermark |
| Edit runner-up | GPT Image 2.6 Sunburst edit | $0.043 to $0.053 plus input tokens | Yes | AA edit #2, Arena edit #3 | OpenAI says it "may occasionally struggle" with recurring characters |
| Drafts | MAI-Image-2.7-Flash (about $0.010, alpha) or FLUX 3 Klein ($0.009, no alpha) | | | | Bulk style exploration |
| Background removal | `bria/rmbg-3` ($0.018) or `recraft/remove-background` ($0.01) | | | | No independent board ranks these |

**Rule:** make every frame from the key image, never from the previous frame. Identity degrades under chained edits (PHOTA, arXiv 2609.04151).

**Pilot to choose the edit model:** 3 characters (humanoid with a prop, patterned costume, non-humanoid goblin) × 4 states × 4 frames, 2 seeds, plus one chained 8-frame run to measure drift. Under $15. Measure: identity (blind 1 to 5 rating), palette drift, bounding-box and baseline jitter, alpha edge quality, pose adherence, loop flicker, accept rate, cost per accepted frame. Choose the higher accept rate; if close, the lower drift.

**Not verified:** provider output licences beyond fal's "commercial" tag; the NB3 consistency figure (secondary source); exact per-edit prices that depend on input tokens.

## 9. 3D sprite pipeline: image to 3D, rig, animation, shader (read 2026-12-16)

| Stage | Pick | Alternates | Price (fal) | Notes |
|---|---|---|---|---|
| Image to 3D | Tripo H3.5 | Meshy 7.5 (rig built in), Hunyuan v3.6, Seed3D 3.0 (new today) | $0.40 to $0.60 textured | Boards disagree: Top3D.ai has Tripo H3.5 first (about 170 matches each); Crafiq has Hunyuan 3.6 first (snippets only); 3D Arena is out of date |
| Auto-rig | Hyper3D Rigging | Tripo rig (v3.0 humanoid, v2.5 quadruped and other shapes), Meshy (biped and quadruped only) | $0.20 to $0.25 | Hyper3D takes custom skeletons from text, which suits the goblin. UniRig needs an NVIDIA GPU. Mixamo has no API and its terms ban AI/ML use |
| Animation | Preset base clip plus procedural Blender keyframes (IK hands on props, exact loop closure) | HY-Motion text-to-motion ($0.08), Tripo v1.0 presets (90+) | | Libraries have waves, cheers and idles, but no typing or painting clips |
| Shader | EEVEE light nodes in Blender 5.3 (for toon shading) plus an inverted-hull outline | Shader to RGB, Grease Pencil Line Art | | Render time on Apple Silicon not measured |
| Agent path | Scripts in git, run with `blender -b -P` | Official Blender Lab MCP (GPL-3.0, v1.0.3) for exploration | | |

- **Licences:** Meshy and Tripo paid plans give ownership of the output. fal tags these endpoints "commercial". Tencent's open weights exclude the EU, UK and South Korea.
- **Storage:** GLB and `.blend` files are tens of MB each, so they go to Git LFS (10 GiB storage and 10 GiB bandwidth free per month). Final PNGs stay in normal git.
- **Cost:** about $50 to $100 of API spend for 6 characters, 4 loops and 1 room, with about 3 tries per step.
- **Riskiest stage:** contact actions (hands on keyboard or brush). Generated meshes often fuse fingers and props into the body.
- **Which agent writes Blender scripts best:** not proven.
  - Preprints: BlenderWorld (Oct 2026) GPT-6 Astra 79.9 vs Opus 5 73.0. Frontier3DBench (Nov 2026): GPT-6.1 Sol best overall.
  - Neither tests GPT-6.3 Astra, Opus 5.5 or Fable 5.2.
  - One anecdote (2026-12-12) calls Astra, Fable 5.2 and Gemini 4 Neon nearly tied.
  - Test both agents in the pilot.
