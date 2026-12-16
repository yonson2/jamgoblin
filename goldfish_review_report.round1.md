# Goldfish Annotated Review Report

**Status: resolved (2026-12-16).** All items were applied to `docs/designs/jam_goblin.md` in one batch. A backup of the design before this batch is at `/private/tmp/claude-502/s/630296297425/scratchpad/jam_goblin.before-stage9.md`.

| Item | Result |
|---|---|
| DECISION 1 | (a) Screenshots from the final state, with a pinned app clock. `Replay` command, `--freeze-at` and `ReplayClock` removed. Replay is a demo mode with synthetic `text_delta` pieces. State mapping table added (file 38). |
| DECISION 2 | (a) Real `claude --version` check (file 34), with the install-folder search and a fake `claude` for tests. `fixtures` feature and `fixture.toml` removed. |
| DECISION 3 | (b) Thin slice first. R1 milestone table M1 to M4 added under Goals. Every "later milestone" now names its M or R number. |
| DECISION 4 | (a) Rights records in `.jamgoblin/rights/<content hash>.toml`. Sidecars hold provenance only. `record_asset` declares sources. |
| DECISION 5 | (a) Socket name carries the build version. Versioned service folders from M2. Protocol renamed v0. |
| DECISION 6 | (a) $40 cap for 6c, $100 cap for 6d. The art scripts enforce the caps. |
| [B], [C], [H], [I], [1] to [24], Nits | Applied. |
| [10] contest | Kept: the producer is one of the 6 spots. |

**Changes from the proposals in this report:**
- The folder override is named `JAMGOBLIN_HOME`, not `JAMGOBLIN_RUNTIME_DIR`, because it also covers the config folder (needed for the first-run screenshots).
- No `--screen <id>` app argument. The screenshot runner reaches each screen by the routes in the screen table (file 46).
- Rights records (DECISION 4) replace the sidecar `rights` and `exports` fields, so the `export-blocked` fixture now shows a hash mismatch, not an agent-only stamp.
- The plan was renumbered: 51 file items.

**Counts:** 6 decisions applied, 0 escalated, 0 declined, 1 partial contest kept.

**Still open (architecture, outside this pass):** group D trust model (critic design-1-1 Blocker: worker permission and sandbox model), group F lifecycle details and Q13, the Risks table, the diagram fix (structural-1-3), and the other Stage 7 critic findings.

**Target:** `docs/designs/jam_goblin.md` (DetailedRange, lines 587 to 1155, plus the one-line FeatureRange fixes that Stage 8 placed "before Stage 9")

**Sources:** `implementation_readiness_report.md` (Stage 9, round 1), and groups A, B, C, G, H and I of `intermediate_zoom_out_report.md`.

**How to read this:**
- **DECISION:** a "PROPOSE FIX" item that needs the owner's choice. "Auto accept" does **not** apply these items. They are listed first.
- **PROPOSE FIX:** the critique is valid. The edit is described.
- **CONTEST:** the critique is wrong. The evidence is cited.
- **DECLINE:** a Nit, recorded with no edit.

**Not in this pass.** These belong to the FeatureRange and the architecture. They stay open for architecture approval:
- group D (trust model);
- group F (run lifecycle);
- the Risks table;
- the diagram fix;
- the critic findings on concurrency and security.

---

## Owner decisions (not applied by "auto accept")

### [DECISION 1] Source of the screenshots (group A) - Severity: Major
* **Affected scope:** items 24 and 30 (protocol, replay), 34a (clock), 36 (character), 41 (jg-shots); CUJ 6; "One clock" in the seed-data section.
* **Discrepancy:** the frozen replay causes about 12 findings:
  - the snapshot and the replay disagree;
  - t = 0 is not defined;
  - a character cannot change state while the clock is frozen;
  - one global freeze time misses the states at the end of the logs;
  - the `Replay` command duplicates the CLI flags.
* **Contradiction note:** option (a) below reverses part of the D2 fix that you approved in Stage 5 (the frozen replay for screenshots).
* **Options:**
  - **(a) Screenshots from the final snapshot, no replay.** `jg-shots` opens each fixture with no replay. The app pins its animation clock at a fixed time, applies state changes at once, and shows times in UTC. `--replay <speed>` stays as a demo and development mode only, and the service owns it. The service splits each `message` into synthetic `text_delta` pieces (a fixed size of 24 characters at 40 ms), so M1 Goal 3 still holds. This removes the `Replay` command, `--freeze-at` and the "frozen" state of `ReplayClock`.
    - *Trade-off:* simpler, and the images are the same on every run. The screenshots never show mid-run states unless a fixture's logs end in that state.
    - *Fails when:* a screen only makes sense in the middle of a stream (for example, half a chat reply). You then need a fixture that ends there.
  - **(b) Keep the frozen replay and specify it fully.**
    - t = 0 is the earliest `ts` across all of the project's logs.
    - A `freeze_at_ms` per fixture is set in `fixture.toml`, and its default is the end of the logs.
    - The snapshot summaries and `ReadLog` are built only from the lines released so far.
    - Duplicates are removed by `(run, seq)`, and the state resets on each loop.
    - While frozen, state changes apply at once.
    - *Trade-off:* any moment can be captured. More code in M1, and more rules to keep right.
    - *Fails when:* the code that releases log lines and the snapshot disagree. The images are then wrong, and nothing reports it.
* **Both options add the state mapping table:**

  | Event `state` | Character loop | Status line |
  |---|---|---|
  | working | working | Working: `<task title>` |
  | waiting | waiting | Needs you: `<decision title>` |
  | paused | waiting | Paused until `<HH:MM UTC>`: plan limit reached (or the reason given) |
  | failed | idle | Stopped: `<reason>` |
  | done | done | Done: `<task title>` |
  | (no run) | idle | Idle |

### [DECISION 2] How `RuntimeStatus` finds Claude Code (Stage 8 NF8; readiness-1-4, -1-10; comprehension 22) - Severity: Major
* **Affected scope:** items 23 (`cli-missing`), 26 (service arguments), 37 (`settings.rs`), and `just check`.
* **Options:**
  - **(a) A real version check.** The service runs `claude --version` (with a 2 s timeout) on start and on `Subscribe`, and parses the result.
    - The `cli-missing` fixture becomes a test that puts a fake `claude` script first on PATH (and leaves it out for the "not installed" case).
    - The `fixtures` cargo feature and `fixture.toml` are removed.
    - *Trade-off:* this is the real code path, and it removes a feature flag. M1 then starts one local process, which is not an agent run and makes no network call.
    - *Fails when:* `claude --version` is slow or prints in a format that changes. The status then shows "Unknown version".
  - **(b) Report from fixtures only.** Without the `fixtures` feature, the M1 service sends `RuntimeStatus { installed: unknown }`, and Settings shows "Checked when agents are connected".
    - Tests and `jg-shots` use the feature through `required-features`, and `just test` passes it.
    - *Trade-off:* M1 runs no outside process at all. The feature flag and two code paths remain.
    - *Fails when:* a build without the feature runs the screenshot or service tests. Those tests then do not run, so `just test` must always pass the feature.

### [DECISION 3] List of the R1 milestones (group G; comprehension 16; Stage 8 NF2) - Severity: Major
* **Affected scope:** the header (line 7), a new short section after "Delivery stages", and every "later milestone" reference (for example lines 80, 257, 319, 342, 654 and 1147).
* **Proposed list (edit as you wish):**
  - **M1:** UI on seed data (this plan).
  - **M2:**
    - the Claude Code driver;
    - the run recorder (secret removal, logs on `jamgoblin/runs`);
    - the `jg` MCP tools;
    - the producer chat;
    - format v1, frozen with migrations;
    - the project lock and the drain.
  - **M3:**
    - the Godot `EnginePack` (scaffold, check, screenshot, web and desktop export);
    - the scheduler with one worker and its reviewer;
    - reviewer worktrees.
  - **M4:**
    - media through the service (PixelLab, ElevenLabs);
    - usage-rights stamping;
    - budgets;
    - the commercial export block.
* **Also:** every "later milestone" in the design is replaced by its M number.

### [DECISION 4] Shape of the usage-rights record (group E; N6; design-1-9; Stage 8 NF3) - Severity: Major
* **Affected scope:** "Asset sidecar" in the format section, and items 17 (`asset.rs`), 19 (`rules.rs`), 23 (`export-blocked` fixture) and 40 (studio art sidecars).
* **Contradiction note:** option (a) replaces the drafting line "There is no separate ledger file".
* **Options:**
  - **(a) Rights records kept by the service (your template's ledger shape).**
    - The service writes `.jamgoblin/rights/<content-hash>.toml` for each shipped file in `game/`. Each record holds the file path, `sources` (the paths of the source files) and `stamped_by`.
    - The badge is the worst badge among the sources.
    - Sidecars hold provenance only.
    - Agents cannot write `.jamgoblin/`, so they cannot forge a stamp.
    - *Trade-off:* this closes N6 and design-1-9. It adds one folder and one rule: a shipped file whose hash has no record is a blocker.
    - *Fails when:* a shipped file changes after it is stamped. Its hash then has no record, and the file shows as blocked until the service stamps it again.
  - **(b) Keep sidecars as the only record, and extend them.**
    - Add `sources: Vec<RelPath>` and `content_hash` to `Sidecar`.
    - A stamp counts only when the service has recorded the same hash in its own cache.
    - *Trade-off:* no new folder. The rule is split between the sidecar and the service cache, and an agent can still edit the sidecar text.
    - *Fails when:* the service cache is lost (for example, a fresh clone). Every stamp then counts as unknown.

### [DECISION 5] What the socket name and the install folder are keyed on (group F item 2; Stage 8 NF5; re-audit N8; design-1-7) - Severity: Major
* **Affected scope:** "Handshake" in the service section, the NFR "Compatibility" bullet, and items 24 (`paths.rs`), 26, 33 and 10 (CI).
* **Contradiction note:** this refines your D5 option B. It keeps "drain, never kill", and changes only what the name carries.
* **Options:**
  - **(a) Build version.**
    - The socket is `service-<build>.sock`.
    - Each build installs into its own versioned folder, so a Windows update never overwrites a running exe, and old agents keep their own `jamgoblin-mcp`.
    - The protocol version stays as a check in the handshake.
    - The protocol is renamed v0 until agents exist, to match format v0.
    - *Trade-off:* this closes N8 and half of design-1-7. Every patch update starts a new service next to the old one.
    - *Fails when:* old versioned folders pile up. The rule "delete when nothing runs from it" needs a cleanup step in M2.
  - **(b) Protocol version, as now.**
    - Add an explicit `Drain` message that a newer app sends to an older service of the same protocol version.
    - Install in place.
    - *Trade-off:* one service for each protocol version. Patch updates need the `Drain` message and a restart.
    - *Fails when:* the installer cannot replace a running exe on Windows.

### [DECISION 6] Budget cap for the art pilot, step 6c (codebase-1-8) - Severity: Major
* **Proposed:** a cap of **$40** of API spend for step 6c. The research estimates $50 to $100 for the whole set of 6 characters. The pilot covers 3 characters with several models.
* **If the cap is reached:** the pilot stops and the owner decides.
* **Options:**
  - accept $40;
  - give another number.

---

## Prioritized findings and suggestions

### [B] Screenshot harness wiring (group B: N3, N7, comprehension 3, 5, 20, 22, style-1-10) - Severity: Major
* **Scope:** items 10, 24 (`paths.rs`), 26, 32, 33, 41, 41a; justfile.
* **AI suggestion:** PROPOSE FIX.
* **Edit:**
  - **Runtime folder override:** the environment variable `JAMGOBLIN_RUNTIME_DIR` sets the folder of the socket, the lock and the logs. `paths.rs` reads it first. The app, the service and `jg-shots` all use it. Tests set it to a temporary folder.
  - **New app arguments:**
    - `--open <path>` opens that project at start;
    - `--screen <id>` starts on one screen. It is for `jg-shots`, and only in builds with the `driver` feature.
  - **Item 41:** a fixed table of screens, giving the id and the route of each screen:
    - sidebar label;
    - studio spot click;
    - start with no `--open` (first run).
  - **Baseline:** it is compared only in the CI macOS job, which runs on a pinned runner image (named in `ci.yml` in step 1, not `macos-latest`), with bundled fonts (item 35 adds `crates/jg-app/assets/fonts/`, an OFL font chosen in step 6b; until then Inter, OFL-1.1).
  - **`just shots-accept <run-id>`:** downloads the CI artifact with `gh run download` and copies it over `shots-baseline/macos/`.
  - **Local `just shots`:** writes images only. It does not compare.
  - **Remove** the claim that Linux and Windows images are "not compared because software". The real reason: only the pinned macOS image is the reference.

### [C] M1 scope that grew from the Stage 5 fixes (group C: N5, N7 lock, N8 wording, N9, dead self-write hash, comprehension 9, 27) - Severity: Major
* **Scope:** items 26, 29, 31, 36, 39, 42; Technical Plan "Start", "Handshake" and "One writer".
* **AI suggestion:** PROPOSE FIX.
* **Edit:**
  - **Removed from the M1 items (they stay in the Technical Plan, tagged M2):**
    - the project lock (item 29, the test at line 953);
    - the self-write hash map (item 29).
  - **Item 26:** "Drain" is renamed "idle exit". The env var `JAMGOBLIN_IDLE_EXIT_SECS` (default 60) sets the time.
  - **Fixture media, made with no network:**
    - **New:** `tools/fixtures/make_media.py` (Pillow shapes and synthetic tones, made from `tone.py`).
    - **Moved:** `tone.py` moves there from `tools/art/`.
    - **Item 23:** fixtures no longer depend on the art track.
  - **Sprite budget formula (item 36):** current loops of the visible characters + at most 1 next loop at a time + room layers ≤ `decoded_budget_mib`.
    - The next loop is decoded for one character at a time; the others wait.
    - Worst case with the final art: 41 + 7 + about 12 (room, 4 layers at 1024 × 768) = about 60 MiB, under 64 MiB.

### [H] Precision of format v0 and the protocol (group H: comprehension 2, 10, 11, 12, 13) - Severity: Major
* **AI suggestion:** PROPOSE FIX.
* **Edit:**
  - **Item 24:**
    - Add `ReplyBody::Opened { project: ProjectId }` as the reply to `OpenProject`.
    - `ProjectId` is the first 16 hex characters of the blake3 hash of the canonical path. It is defined in `jg-protocol`.
  - **Items 1, 12, 13 and 22:**
    - Use `toml_edit` for every header and for `jamgoblin.toml`. A write that changes one field edits that field in place and keeps everything else byte for byte.
    - A new file uses a canonical layout: the fields in the order listed in the format section, one per line.
  - **Ids (format section, items 14 and 15):**
    - Tasks and decisions have separate sequences.
    - `ItemRef` is written as `"task:0005"` or `"decision:0003"`.
    - "Every id is unique" means unique within its kind.
  - **Status (format section, item 14, CUJ 2):**
    - The header stores `open`, `active` or `done`.
    - "Blocked" is derived: an open task with a dependency that is not done or decided.
    - "Ready" is derived: an open task that is not blocked.
    - CUJ 2 says "become ready".
    - The board shows the columns Open (ready), Blocked, Active and Done.
  - **Item 18:** `parse_line(line_no: u32, text: &str) -> Result<EventLine, CheckFailure>`.
    - Valid JSON with a higher `v`, or an unknown `kind`, gives `Ok(Event::Unknown { raw })`.
    - Invalid JSON, or a missing `v`, `ts`, `run` or `seq`, gives `Err` with the line number.

### [I] Editorial fixes Stage 8 placed before Stage 9 - Severity: Major
* **AI suggestion:** PROPOSE FIX.
* **Edits:**
  - **Line 22 to 24 (style-1-1):**
    - Name the source on each bullet: GameCraft-Bench for 41.5%, GameDevBench for "about 11 points".
    - Drop "usually ... cannot be sold" and "only".
  - **CUJ 1 (design-1-13):** tag it "R1 (detect) / R2 (install)". In R1, the app detects the tools and links to their install pages. The offer to install arrives in R2.
  - **Line 1133:** remove "secret removal" from the M1 test list.

### [1] readiness-1-1 - `expect.toml` schema - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit (item 23):** `expect.toml` holds a list of `[[check]]` tables, each with:
  - `file`: relative to the fixture root, using `/` on every OS;
  - `line`: optional;
  - `contains`: a short substring of `problem`.

  The test compares the count and each `file` and `line`. `CheckFailure.file` becomes a `RelPath`.

### [2] readiness-1-2 - Undefined types - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit (items 17 and 20):**
  - `Entry<T> { path: RelPath, parsed: Result<T, CheckFailure> }`, used for tasks, decisions and reviews.
  - `AssetEntry { media: RelPath, sidecar: Option<Entry<Sidecar>>, badge: Badge }`.
  - `RelPath`: a newtype over a relative path that uses `/`.
  - `cost: Option<String>`: a decimal number of US dollars as text, for example `"0.053"`. It is kept as text so that it round-trips exactly.
  - **The `badge()` table:**
    - `Yes` stamped by the service or the director gives Sellable;
    - `Yes` stamped by an agent gives `Badge::Unknown`;
    - `No` gives Placeholder;
    - `Unknown` gives `Badge::Unknown`.
  - **UI text for `Badge::Unknown`:** "Rights not confirmed".

### [3] readiness-1-3 - "Media file" - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit (items 17 and 19):**
  - **Media extensions:** png, jpg, jpeg, webp, svg, gif, ogg, wav, mp3, flac, glb, gltf, fbx, blend, ttf, otf, mp4, webm.
  - **A sidecar** is exactly `<media file name>.json`. Any other `.json` is not a sidecar.
  - **The `game/` check skips** `.import` files, `.godot/` and Godot's own `.tres` and `.tscn` resources.

### [4] readiness-1-4 - `fixtures` feature in tests - Major
* **AI suggestion:** PROPOSE FIX, tied to DECISION 2.
* **Edit:** with option (a), the feature is gone and so is this finding. With option (b), use `required-features = ["fixtures"]` on the service tests, and add `just test` = `cargo test --workspace --all-features`, which `just check` calls.

### [5] codebase-1-6 + readiness-1-5 - Dependency list - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit (item 1):**
  - **Features to add:**
    - tokio `signal`;
    - `interprocess` with its `tokio` feature.
  - **Crates to add:**
    - `base64`;
    - `clap` (derive);
    - `directories`, for the per-user data, log and runtime folders;
    - `tracing`, `tracing-subscriber` and `tracing-appender`, for logs written to `<data_local_dir>/Jam Goblin/logs/`;
    - `notify-debouncer-full`;
    - `rust-embed`, for the GPUI `AssetSource` behind `with_assets`;
    - `tempfile` (dev);
    - `blake3`;
    - `toml_edit`;
    - `image`.
  - **Versions:** step 1 pins each major version in `[workspace.dependencies]`.
  - **Item 33, how tokio runs next to GPUI:**
    - the app runs a small tokio runtime on one background thread, for the socket only;
    - messages cross to GPUI through an async channel, which a task started with `cx.spawn` reads on GPUI's executor.

### [6] codebase-1-5 - Lints - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit (item 1):**
  - **Unsafe code:** `unsafe_code = "deny"`. If `interprocess` cannot set a security descriptor for the current user safely (UNVERIFIED), only `crates/jg-service/src/socket_windows.rs` allows unsafe code, with `windows-sys`.
  - **Lint inheritance:** each crate sets `[lints] workspace = true`.
  - **Pedantic:**
    - set to `{ level = "warn", priority = -1 }`;
    - allow `module_name_repetitions`, `missing_errors_doc` and `must_use_candidate`;
    - pedantic warnings fail `just check` through `-D warnings`.

### [7] codebase-1-3 + readiness-1-6 + codebase-1-2 - CI - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit (items 2 and 10):**
  - **Toolchain:** add `llvm-tools-preview` to the components.
  - **Install steps:**
    - `taiki-e/install-action` installs `just`, `cargo-deny` and `cargo-llvm-cov`;
    - Linux runs `apt-get install xvfb mesa-vulkan-drivers`.
  - **Coverage job:** on Linux, runs `cargo llvm-cov --fail-under-lines 85 -p jg-domain -p jg-store`.
  - **Graphics backend for each OS:**
    - macOS: Metal;
    - Linux: WGPU on Vulkan, with lavapipe forced by `VK_DRIVER_FILES`;
    - Windows: Direct3D 11. WARP is used when no hardware adapter exists (UNVERIFIED).
  - **Step 1 proves each backend:** if one fails, that OS leaves the shots job, as step 1 already says.

### [8] codebase-1-1 - GPUI and GPUI Kit claims - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit (items 1, 32 and 40, and step 1):**
  - **Pin:** replace "pins gpui 0.3.0" with "`gpui-kit = "=1.0.0"` and the `gpui` it requires (a crates.io release or a Zed git revision); step 1 records the exact source from `Cargo.lock` in `AGENTS.md`".
  - **Verified in the GPUI Kit docs through Context7 on 2026-12-16 (as listed in Additional Resources):**
    - `application().with_assets(..).run`;
    - `init`;
    - `open_window`;
    - the `driver` feature, with `GPUI_KIT_DRIVER`, which works only with debug assertions;
    - the virtual list;
    - Markdown.
  - **To verify in step 1, with a fallback for each:**
    - streaming Markdown (fallback: re-render the Markdown on each change);
    - the theme API (fallback: constants in `theme.rs`);
    - headless test windows (fallback: `ui.rs` runs through the driver).

### [9] codebase-1-4 - `deny.toml` licence ids - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit (item 8):**
  - **SPDX allow list:** MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause, ISC, Zlib, 0BSD, BSL-1.0, MPL-2.0, Unicode-3.0, CC0-1.0, LGPL-2.1-or-later, LGPL-3.0-or-later, GPL-3.0-or-later and GPL-3.0-only.
  - **cargo-deny v2:** everything not on the list is denied, AGPL included.
  - **Step 1:** runs `cargo deny list` and adds any other licence that is compatible with GPL-3.0, with a comment.

### [10] readiness-1-7 + style-1-6 - Studio rules - Major
* **AI suggestion:** CONTEST in part, and PROPOSE FIX in part.
* **Contest:** the producer is one of the 6 spots. Item 36 says "6 department spots, the producer in the centre". `Department` (item 14) lists 6 values, producer included. There is no 7th character.
* **Fix (item 36):** when a department has several runs, its spot shows the most urgent one, in this order:
  - waiting;
  - paused;
  - working;
  - failed;
  - done.

  Ties go to the latest start. The status line adds "+N more" when N > 0.

### [11] readiness-1-8 - Fixture contents - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit (item 23):**
  - **File list:** a table that gives the full list of files for each fixture.
  - **New generator:** `tools/fixtures/make_logs.py` writes the run logs and chat logs from a short `script.toml` in each fixture, which lists the runs, events and offsets. The output is committed.
  - **`studio-busy`:**
    - 4 runs: art, audio, code and qa;
    - fixed run ids `r-art`, `r-aud`, `r-cod` and `r-qa`;
    - 2 to 5 minutes each.
  - **Chat logs:** `decision-waiting` and `studio-busy` each get a chat log of 6 turns.

### [12] readiness-1-9 - Reduce motion, first run, "Make a new game" - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit (items 36 and 37):**
  - **Reduce motion:** an app setting in Settings, off by default, stored in the app's config file (`<config_dir>/Jam Goblin/settings.toml`). Following the OS setting is a later improvement (UNVERIFIED whether GPUI exposes it).
  - **First-run screen:** shows when the app starts with no `--open` and no recent project.
  - **"Make a new game":** disabled in M1, with the same tooltip as the other M1 actions.

### [13] readiness-1-10 - `RuntimeStatus` - Major
* **AI suggestion:** PROPOSE FIX, decided by DECISION 2.

### [14] readiness-1-11 - Error behaviour - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit (items 28 and 33):**
  - **The service dies while the app is open:**
    - the app shows the banner "Reconnecting…";
    - it starts and connects every 1 s, for up to 10 s;
    - on success it subscribes again and receives a full snapshot;
    - otherwise it shows the one-action error screen.
  - **The session gets `Lagged` from the broadcast channel:** it sends a fresh `Snapshot` and continues.

### [15] readiness-1-12 - Store functions return no `Result` - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit (item 21):**
  - Add `StoreError { Io, OutsideRoot, NotFound }`.
  - `read_lines`, `append` and `read_chunk` return `Result<_, StoreError>`.
  - `max` is `u32` in both places.

### [16] readiness-1-13 + codebase-1-11 + style-1-11 - Placeholders and provenance - Major
* **AI suggestion:** PROPOSE FIX. Its final form depends on DECISION 4.
* **Edit (items 39 and 42):**
  - **New:** `tools/art/placeholder.py` (Pillow, no network). It writes for each character:
    - one flat silhouette, as a 2-frame loop per state;
    - the manifest;
    - the sidecars, with provider `jamgoblin-placeholder`, `commercial = yes` and `stamped_by = director`.
  - **`provenance.toml` is dropped:**
    - each GLB, FBX and `.blend` file in `art-src/studio/` gets a normal `<file>.json` sidecar;
    - the sidecar of each state folder lists its `sources`.
  - **Item 42:** add `art-src/studio/` as a created path.

### [17] readiness-1-14 - Steps too large - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit (order of work):**
  - **Step 4 is split:**
    - 4a: service client and models;
    - 4b: navigation and the studio;
    - 4c to 4j: one view each, each with its own `ui.rs` case.
  - **Step 6d is split** by character: 6d-1 to 6d-6, then the room.

### [18] codebase-1-7 - Audio test depends on the runner - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit:**
  - **Item 38:** `JAMGOBLIN_AUDIO=none` forces the "No audio device" path.
  - **Item 40:** add `crates/jg-app/tests/audio.rs`, which sets this variable and checks that there is no panic and that the message appears.

### [19] codebase-1-8 + style-1-3 - Pilot citation - Major
* **AI suggestion:** PROPOSE FIX. The claim was checked: research section 9 has no pilot.
* **Edit (step 6c and item 42):**
  - **Define the pilot here, in full:**
    - 3 characters × 3 image-to-3D models × 2 riggers × 2 loops;
    - the metrics already listed in `pilot.py`;
    - the acceptance rule;
    - the cap (DECISION 6).
  - **Fix the citations:**
    - research section 9 is cited for the pipeline picks only;
    - the 3 character types are attributed to section 8;
    - all citations use the new path, `docs/research/2026-12-16-findings.md`.

### [20] codebase-1-9 - Base clip source - Major
* **AI suggestion:** PROPOSE FIX. Hyper3D presets are UNVERIFIED.
* **Edit (items 42 and 6c):**
  - **Base clip source:** Tripo v1.0 presets, retargeted in Blender, or HY-Motion text-to-motion. Hyper3D is used for skinning only.
  - **The pilot records** which clip source each loop used.

### [21] codebase-1-10 + style-1-5 - Loop closure - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit (item 42, `loops.py`):**
  - **Frames:** render 12 distinct frames, 0 to 11. The pose that would come after frame 11 equals frame 0, and it is not rendered.
  - **Seam metric:** compare the motion from frame 11 to frame 0 with the average motion between neighbouring frames.
  - **Item 36:** says "frame 0 (`00.png`)".

### [22] codebase-1-12 - Reuse of the template tools - Major
* **AI suggestion:** PROPOSE FIX. The claim was checked: the template's review page has a "Copy verdicts" button.
* **Edit (item 42):**
  - **Template path:** `github.com/yonson2/bevy_new_mobile_game_2d`, `tools/`.
  - **Copied and adapted:**
    - `image.py`;
    - `review.py`, keeping "Copy verdicts": the owner pastes the result into `tools/art/out/verdicts/<batch>.json`;
    - the shape of `models.toml`.
  - **Not used:**
    - `pixellab.py`, `audio.py` and `encode.py`, which belong to the media milestone;
    - `sheet.py`;
    - `ledger.py`, replaced by sidecars;
    - `check-docs.py`.
  - **New:** `to3d.py`, `rig.py`, `pilot.py`, `placeholder.py` and `blender/*`.
  - **Command lines:** a usage line for each script.
  - **Add `./.env.example`** with `OPENROUTER_API_KEY=` and `FAL_KEY=`, and no values.

### [23] style-1-1 - Blank line before "Both tracks" - Major
* **AI suggestion:** PROPOSE FIX. Add a blank line before line 618.

### [24] style-1-2/4/7/8/9 - Naming - Major
* **AI suggestion:** PROPOSE FIX.
* **Edit:**
  - **Studio path:** always `crates/jg-app/assets/studio/`.
  - **Two words, defined once:** "state" is what a character is doing; "loop" is the frame sequence for a state.
  - **Item 28:** "one connection task per client".
  - **Item 29:** the struct `OpenProject` becomes `LoadedProject`.
  - **"The domain loader"** becomes `jg_store::load_project`.

## Nits

| Finding | Suggestion | Reason |
|---|---|---|
| Values with no number (style-1-12/13/14/22) | PROPOSE FIX | Pixel tolerance: a channel difference > 8 on more than 0.1% of pixels. Idle-exit variable: see [C]. Retry interval: 100 ms. Verdict path: see [22]. "The right entity": the `ProjectModel` named by `project`. "Disabled buttons are disabled": list them (Decide, Send, Approve, Make a new game). Performance pass and fail: the Goal 8 numbers. Theme tokens: a TOML table in `style.md`. Step 6a is done when `models.md` has a dated section of 14 days or less. |
| style-1-16, passive voice at line 599 | PROPOSE FIX | "The implementer tells the owner before step 2." The other 8 lines are left as they are. |
| style-1-17 + codebase-1-14, `.gitattributes` | PROPOSE FIX | Literal lines: `*.md text eol=lf`, `*.toml text eol=lf`, `*.json text eol=lf`, `*.jsonl text eol=lf`, `*.png binary`, `*.ogg binary`, `*.wav binary`, plus the LFS lines. |
| codebase-1-13 + style-1-19, the 14-day rule | PROPOSE FIX | The claim was checked: none of the 4 template files has a 14-day rule. Present it as this plan's own rule. |
| readiness, `jg-store` as a dev-dependency | PROPOSE FIX | The `AGENTS.md` rule becomes: "only `jg-service`, and tests as a dev-dependency". |
| readiness, live or stale socket | PROPOSE FIX | The service tries to connect to the existing socket. If the connection is refused, it removes the file and binds. If the connection succeeds, it exits 0. |
| style-1-23, "Product Goal 8" | PROPOSE FIX | Wording only. |
| style-1-24, `Badge::Unknown` | PROPOSE FIX | Covered by [2]. |
| style-1-25, "0.5625 MiB" | PROPOSE FIX | Wording only. |
| codebase-1-15, `CLAUDE.md` content | PROPOSE FIX | The exact content is one line: `@AGENTS.md`. |
| codebase-1-16, the template's style fresh read before 6d | PROPOSE FIX | Before step 6d, a fresh-context reviewer reads `style.md` and one loop from the pilot, as in the template's fresh-read process. |

---

## Counts

- **Owner decisions:** 6.
- **PROPOSE FIX:** 4 groups (B, C, H, I) + 24 Majors + 11 Nits.
  - Two of the Majors resolve through the decisions: [4] (DECISION 2) and [13] (DECISION 2).
  - [16] depends on DECISION 4.
- **CONTEST:** 1 (in part, [10]).
- **ESCALATE:** 0.
- **DECLINE:** 0.
