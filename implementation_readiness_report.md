# Stage 9: Implementation Readiness Test (round 2, re-audit)

* **Target:** `docs/designs/jam_goblin.md`, DetailedRange lines 614 to 1572 (the section "Detailed Implementation Plan (Milestone 1)" to the end). Lines 1 to 613 are the feature spec. Findings cite them only where the plan contradicts them.
* **Date:** 2026-12-16
* **Round:** 2 of 2 (the one allowed re-audit). The plan was rewritten after round 1.
* **Reviewers:**
  - egm-implementation-readiness, against `implementation-readiness-standard.md`;
  - egm-codebase-details, against `implementation-readiness-standard.md`;
  - egm-style, with no standard.
* **Context given to every reviewer:** `concepts_brief.md`, `research_findings.md`, `template-README.md`, `template-AGENTS.md`, `template-fresh-read.md` and `template-assets.md`.
* **Codebase note:** the repository has no code yet. The codebase reviewer checked the claims about libraries, tools and versions against the context files only. It did not mark a claim CONTRADICTED from memory.

## Reviewer status

| Reviewer | Status | Raw Blockers | Raw Majors | Raw Nits |
|---|---|---|---|---|
| egm-implementation-readiness | completed | 1 | 20 | 17 |
| egm-codebase-details | completed | 1 | 21 | 22 |
| egm-style | completed | 1 | 19 | 42 |

No reviewer needed a retry. Each reviewer worked in a fresh context. Each reviewer read the round 1 report only after it had reviewed the current text.

How this report was built:
- I merged the findings that overlap.
- I checked every Major against the target lines, and the cited spec and context lines.
- I moved 4 raw Majors down to Nit, because they do not block an M1 decision: the combined coverage number, the format-freeze milestone, the model re-check trigger, and the `decoded_budget_mib` placement. The manifest schema stays a Major.
- I dropped no finding as already answered by the text.

## Round 1 regression

The round 1 report had 24 Majors. All three reviewers agree on this status.

**Resolved (20):** readiness-1-1, 1-2, 1-3, 1-4, 1-5 (with codebase-1-6), 1-6 (with codebase-1-2 and 1-3), 1-7, 1-8, 1-9, 1-10, 1-11, 1-12 and 1-14; codebase-1-4, 1-7, 1-8, 1-9, 1-10 and 1-12; style-1-1.

Some of these fixes created new gaps, which this report lists as new findings:
- The fix for readiness-1-10 sends `RuntimeStatus` only to subscribers, so the first-run screen gets no data (Major 15).
- The fix for codebase-1-7 puts the audio test in step 1, before fixtures exist (Major 7).
- The fix for readiness-1-4 uses `fixtures/_bin/claude`, which cannot run on Windows (Major 17).

**Still present in part (4):**

1. **codebase-1-5 (lints against unsafe Win32 code).**
   - Fixed: `deny` instead of `forbid` (line 739), `priority = -1` (line 740) and `[lints] workspace = true` (line 741).
   - Still present: line 1108 builds "the named pipe `\\.\pipe\jamgoblin-<build>-<user SID>`" in `jg-protocol`. Line 1146 allows unsafe code only in `jg-service/src/socket_windows.rs`. See Major 16.
2. **readiness-1-13 + codebase-1-11 + style-1-11 (placeholders and provenance).**
   - Fixed: `placeholder.py` exists (line 1474), and `provenance.toml` is gone.
   - Still present: no step creates `placeholder.py`, but step 4 needs it (lines 637 and 658). See Major 7.
   - Still present: three sidecar shapes. Line 1378 ("`<character>/<state>.json`") breaks line 957, and line 1441 ("model, seed, URL, hash and cost") does not match the `Sidecar` type at line 941. See Major 26.
3. **codebase-1-1 (unverified GPUI Kit claims).**
   - Fixed: the contradicted "pins gpui 0.3.0" is gone (line 717). Lines 1237 to 1241 split verified APIs from step-1 checks with fallbacks.
   - Still present: the plan holds no exact signatures; line 650 defers them to `AGENTS.md`. The driver commands that `jg-shots` uses (lines 1407 to 1417) are on neither list. See Major 14.
4. **style-1-2/4/7/8/9 (one name for two things).**
   - Fixed: one studio path, defined "state" and "loop", `LoadedProject`, `jg_store::load_project`.
   - Still present: "task" for async work at line 1152 ("One connection task per client") and line 1248 ("a task started with `cx.spawn`"). See Nit 12.

## Blocker

### B1. Replay mode drops every replayed event, so `just dev` shows a static studio

* **Lines:** 1177 to 1183, 1273, 997, 1005 to 1011, 1260 and 1271. This contradicts spec lines 100 and 403.
* **Reviewers:** all three.
* **Problem:**
  - `load_project` reads the full logs. So each `RunSummary` and its `LogCursor` sit at the end of the log (lines 993, 997 and 1005).
  - Line 1183 says "replay does not change the snapshot".
  - Line 1273 says "Events at or before the cursor are dropped, by `(run, seq)`". Every replayed line is at or before the cursor, so the app drops all of them.
  - On `replay-restart`, the model "starts again from the snapshot", which is the same final state.
  - Result: no streaming chat and no moving departments. Spec line 403 ("The UI then shows streaming chat and moving departments") and M1 Goal 3 ("streamed from a recorded event log", line 100) fail.
  - The synthesized `text_delta` lines also have no `seq` of their own, so the dedupe rule can drop the real `message`.
* **Fix:**
  - With `--replay`, the service builds a replay snapshot. Every cursor is `lines: 0`, and each `RunSummary` holds only the state before its first line. The service sends it on `Subscribe` and again just before each restart.
  - The cursor rule ignores `text_delta` lines.
  - Department state comes from the run events, not only from the snapshot (line 1271).
  - Add a protocol test: in replay mode the first `Snapshot` has every cursor at 0. Add a `ui.rs` case: a replayed event after a replay snapshot changes the status line.

## Major

### Data model and formats

**1. Several types and their text forms are undefined.**
* **Lines:** 899, 910, 914, 923, 963, 965, 975, 976, 993 and 1105.
* **Problem:**
  - These are used but never defined: `ProjectData` (lines 914 and 976), `DecisionId`, `RunId`, `Date`, `DateTime` and `SocketName`.
  - `RunSummary` (line 993) is prose, with no field types.
  - The field types of each `Event` kind are missing, for example `until`, `cost`, and whether `task` is optional.
  - `content_hash` has no format (full blake3 hex or a prefix).
  - `parse_line(line_no, text)` returns a `CheckFailure`, which needs `file: RelPath`, but the function gets no path. No other `parse_*` signature is given.
  - `rules.rs` checks that a rights record's "`path` exists" (line 981), but the domain crate does no I/O and `ProjectData` holds no file list.
* **Fix:** write the Rust definitions in `common.rs`, `snapshot.rs` and `event.rs`:
  - `ProjectData { config, tasks, decisions, reviews, sidecars, rights, files: BTreeSet<RelPath> }`, built by `jg-store`;
  - `RunId(String)`, `DecisionId(u32)` as 4 digits, `ContentHash` as full blake3 hex;
  - `Date` and `DateTime` as named `time` types, with RFC 3339 UTC text;
  - every `Event` variant and every `RunSummary` field with types;
  - each parser, for example `parse_task(path: &RelPath, text: &str) -> Result<Task, CheckFailure>`.

**2. The byte-exact round trip has no mechanism.**
* **Lines:** 722, 879, 887, 910, 923, 941, 942 and 1023.
* **Problem:**
  - Line 1023 requires "parse then write gives the same bytes".
  - The typed structs keep no source text (line 910), and the plan does not say how a TOML header becomes a struct. `toml_edit` is the only TOML crate, and no serde bridge is named.
  - There is no canonical layout for decision `options`, dates, quoting, sidecar JSON indent and key order, or JSONL key order.
  - The Python tools write sidecars and rights records (line 1078), and nothing makes their bytes match the Rust writer.
* **Fix:**
  - Give one complete example file for each type: task, decision, review, `jamgoblin.toml`, sidecar, rights record, and one JSONL line for each event kind.
  - Choose one rule. Either each parsed item keeps its original header text and the writer applies `set_field` to it, or the writer rebuilds exactly the example layout and every fixture uses that layout.
  - Name the serde path: the `serde` feature of `toml_edit`, or the `toml` crate.

**3. Run summaries cannot get their department or decision.**
* **Lines:** 993, 997, 1279 to 1286, and 1338 to 1340. Spec lines 355 and 361.
* **Problem:**
  - `summarize_run(&[EventLine])` must output `department`, but `run_started` carries only `task` and `role`. Producer runs have no task.
  - The status "Needs you: `<decision title>`" (line 1280) needs a decision, but the `state` event carries only `state` and `reason`.
  - The plan does not say whether chat-log runs appear in `snapshot.runs`, or which model owns the chat (`RunModel` is per run, and a chat log spans several runs).
  - When the last `state` and the `run_ended` outcome disagree, no rule says which wins. No row in the table covers `cancelled`.
* **Fix:**
  - Change the signature to `summarize_run(lines, &ProjectData)`. A run takes its task's department, and `role = producer` maps to `Producer`.
  - Add `decision: Option<DecisionId>` to the `state` event and to `RunSummary`.
  - State that chat runs are in `runs` with `LogRef::Chat`, and name a `ChatModel` that `chat.rs` reads.
  - State that `run_ended.outcome` overrides the last `state`, and add a `cancelled` row.

**4. The log cursor and the run-to-file mapping do not fit together.**
* **Lines:** 994, 995, 1014, 1091 and 1273. Spec line 313.
* **Problem:**
  - `LogCursor.lines` counts lines in one file, but line 1273 deduplicates by `(run, seq)`.
  - A chat log holds several producer runs, each with its own `seq` (line 995). So a `seq` is not a line index.
  - `LogRef::Run(RunId)` needs a rule from run id to file name. The fixtures use `r-art` (line 1061), and spec line 313 shows `2026-12-16T10-42-07Z-r7f3.jsonl`.
* **Fix:**
  - Fix the run log name as `<start ts>-<run>.jsonl`.
  - Give `RunSummary` the `LogRef` of the file that holds it.
  - Deduplicate by `(LogRef, line index)`, and say so at line 1273.

**5. Replay timing is ambiguous.**
* **Lines:** 1177 to 1182 and 1207.
* **Problem:** the plan does not say:
  - whether the 40 ms piece interval and the 5 s restart wait are divided by `speed`;
  - whether a later line waits for the pieces of an earlier message, or interleaves with them;
  - whether replay starts at `OpenProject` or at the first `Subscribe`. If it starts at `OpenProject`, the events sent before `Subscribe` are lost.

  The test at line 1207 ("delivers every line in order" at speed 100) depends on all three.
* **Fix:** state each rule. For example:
  - replay starts at the first `Subscribe`;
  - the 40 ms interval and the 5 s wait are divided by `speed`;
  - the lines of one log go out in order, and a line waits until the pieces and the `message` before it are sent.

**6. The fixture tools contradict the fixture table.**
* **Lines:** 1050, 1055, 1063, 1064, 1070, 1077 and 1078. Line 725.
* **Problem:**
  - Only a fixture "with runs or chat" has `script.toml` (line 1050). But `make_media.py` writes "the media listed in the script" (line 1077). `export-blocked` and `check-failed` have media and no runs, so they have no input.
  - Line 1055 gives "each file with a sidecar and a rights record". But `check-failed` needs an image with no sidecar and a rights record that does not parse (line 1063). `export-blocked` needs `"no"`, `"unknown"` and a stale hash (line 1064).
  - Content hashes are blake3 (line 725), and the rights records are named by hash. Python's standard library has no blake3, and the tools may use "Pillow and the standard library only" (line 1070).
  - The `script.toml` schema is not given.
* **Fix:**
  - Every fixture with media or logs holds `script.toml`.
  - Define its schema, with per-file flags such as `sidecar = false`, `rights = "broken"`, `commercial = "no"` and `stale = true`.
  - Allow the `blake3` pip package, or add a small Rust binary that prints hashes for the tools.

### Order of work and file boundary

**7. Step 1 contains work that needs later steps.**
* **Lines:** 634, 637, 649, 658, 794 to 800 and 1396.
* **Problem:**
  - Every step must end with `just check` passing (line 634). In step 1, `check` already runs `fixtures-check` and the sprite budget check (lines 799 and 800). But `jg-store`, the fixtures and `manifest.toml` do not exist yet.
  - Step 1 adds "the audio test of file 45" (line 649). That test plays "a fixture sound" (line 1396), but fixtures arrive in step 2 and `audio.rs` in step 4g.
  - Step 4 uses "the placeholder art" (line 658), but `placeholder.py` is only in file 49 of the art track, and no step creates it.
* **Fix:**
  - State that each check joins `just check` in the step that creates its input.
  - In step 1, test only that `audio.rs` with `JAMGOBLIN_AUDIO=none` reports "No audio device". Move the fixture-sound case to step 4g.
  - Add "`tools/art/placeholder.py`, the placeholder frames and `manifest.toml` (file 44)" to step 1, or as the first item of step 4b.

**8. `fixtures-check` and the sprite budget check have no program to run them.**
* **Lines:** 800, 805, 1033 and 1330.
* **Problem:**
  - A `just` recipe cannot "run `jg_store::load_project`" (line 805) or "compute this worst case from the manifest" (line 1330). The plan names no binary, test or script for either.
  - `fixtures-check` also repeats the test in `crates/jg-store/tests/fixtures.rs` (line 1033), which `just test` already runs.
* **Fix:**
  - Drop the `fixtures-check` recipe, or define it as `cargo test -p jg-store --test fixtures`.
  - Make the budget check a named test, for example `crates/jg-app/tests/sprite_budget.rs`, that reads the manifest.

**9. No step lists its files.**
* **Lines:** 632 to 702, against 706 to 1531.
* **Problem:** the standard asks for a file list that can drive a write allowlist for each phase. The steps do not name their file numbers. Some examples:
  - whether the `ci.yml` shots job belongs to step 1 or step 5;
  - which step writes `models.md` (file 50);
  - which step does the move in file 51.
* **Fix:** add a table from each step and sub-step (1, 2, 3, 4a to 4j, 5, 6a to 6d, 7) to its file numbers.

**10. The dependency lists of single crates are missing or incomplete.**
* **Lines:** 1081, 1124, 1146, 1222 to 1224 and 1398.
* **Problem:**
  - `jg-protocol`, `jg-service` and `jg-shots` create a `Cargo.toml` with no dependency list.
  - `jg-app` (line 1223) lacks `jg-domain` (for `board_column`, `badge` and `export_blockers`), a TOML and serde path for `settings.toml` and `manifest.toml`, `time`, and `tracing` for `JAMGOBLIN_TIMING`.
  - `windows-sys` (line 1146) is not in `[workspace.dependencies]`.
  - The standard forbids dependencies that the plan does not name.
* **Fix:** give the exact `[dependencies]` and `[dev-dependencies]` of every crate. Add `windows-sys` with its features under `[target.'cfg(windows)'.dependencies]`. Say whether `jg-protocol` re-exports the `jg-domain` types.

**11. The `jg-app` tests cannot reach the app's code.**
* **Lines:** 1217, 1262, 1332 and 1386.
* **Problem:**
  - `tests/ui.rs` and `tests/audio.rs` use the models and views. `jg-app` is a binary with only `main.rs`, and integration tests can reach only a library target.
  - `src/models/mod.rs` and `src/views/mod.rs` are not in the file list, so a write allowlist would block them. No file holds the root view with the nav, the "Reconnecting…" banner and the error screen (lines 1253 to 1258).
* **Fix:** add these as Create: `crates/jg-app/src/lib.rs` (with `main.rs` as a thin caller), `models/mod.rs`, `views/mod.rs` and a root view file.

### Tests and tooling

**12. Edition 2024 and `unsafe_code = "deny"` block the tests that set environment variables.**
* **Lines:** 714, 739, 1122, 1229, 1230, 1395 and 1396.
* **Problem:**
  - In edition 2024, `std::env::set_var` is an `unsafe fn`, and the workspace denies unsafe code. (This comes from the Rust language rules, not from the context files. Step 1 should confirm it.)
  - These tests change behaviour only through environment variables:
    - two values of `JAMGOBLIN_HOME` in one process (line 1122);
    - `JAMGOBLIN_AUDIO=none` in the in-process `audio.rs` test (line 1396);
    - the pinned clock in `ui.rs` (line 1395).
  - Tests that change the process environment also race each other.
* **Fix:** read the environment only in `main`, and add pure seams for the tests:
  - `paths::service_socket_in(home: Option<&Path>, build: &str)`;
  - `AnimationClock::pinned(ms)`;
  - `Audio::new(AudioMode::Disabled)`.

**13. The `ui.rs` test mechanism is not defined.**
* **Lines:** 1241 and 1388 to 1396.
* **Problem:**
  - With the driver fallback (line 1241), a test cannot "put [snapshots] directly into the models" (line 1390), because the driver controls another process.
  - The assets screen needs `ReadBlob`, but `ui.rs` runs no service.
  - The plan does not say how a test reads the needs-you count from the rendered view.
* **Fix:**
  - Define a `BlobSource` trait with a test version that serves fixture files through `jg-store`, and a `ProjectModel::from_snapshot` constructor.
  - For the driver fallback, say that `ui.rs` starts the service and the app as `jg-shots` does, and reads values through named element ids.

**14. The driver commands and image APIs that the plan uses are not on the step-1 check list.**
* **Lines:** 650, 1237 to 1241, 1318, 1324 and 1407 to 1417.
* **Problem:**
  - `jg-shots` needs: the `GPUI_KIT_DRIVER=socket:` format, click by label, click on a studio spot, wait for idle, a pointer move, and the `screenshot` command. `research_findings.md` line 123 verifies only "drives windows, screenshots".
  - The plan does not say how `jg-shots` talks to the driver socket: through a Kit client crate or a raw wire format.
  - The studio spots have no stable element ids.
  - The studio needs `img()` from embedded assets and from `ReadBlob` bytes. `sprites.rs` assumes that it controls decoding and release (line 1324), and an image cache can defeat that.
* **Fix:** add each API to the step-1 list with a fallback. Add an `ids.rs` with element ids such as `nav-studio` and `spot-art`.

**15. The first-run screens never receive `RuntimeStatus`.**
* **Lines:** 1154, 1196, 1355, 1356 and 1415.
* **Problem:**
  - `RuntimeStatus` is sent "once at start, and again to each new subscriber" (line 1196). At service start, no client is connected yet.
  - The first-run screen opens no project, so it never subscribes. The session forwards only project broadcasts (line 1154).
  - So the tool-check list (line 1356) and the `first-run-cli-missing` screenshot (line 1415) get no data.
* **Fix:** the service sends `RuntimeStatus` on each connection right after `Welcome`. Add a protocol test for this.

### Platforms and CI

**16. The Windows pipe name needs unsafe code in a crate that denies it (round 1 codebase-1-5).**
* **Lines:** 739, 1108 and 1146.
* **Problem:** `paths.rs` in `jg-protocol` builds `\\.\pipe\jamgoblin-<build>-<user SID>`. Reading the SID needs Win32 calls, but only `jg-service/src/socket_windows.rs` may use unsafe code. "Hash of `JAMGOBLIN_HOME`" also names no algorithm and no length.
* **Fix:** compute the SID in `socket_windows.rs` and pass it into `service_socket`, or name a safe crate that returns it. Write "the first 16 hex characters of the blake3 hash of `JAMGOBLIN_HOME`".

**17. The fake `claude` program and its paths do not work as written.**
* **Lines:** 624, 1079, 1190, 1191, 1204, 1212, 1405 and 1407.
* **Problem:**
  - Tests and `jg-shots` pass `fixtures/_bin/claude` on every OS. Windows needs `claude.cmd`.
  - Line 1190 ("only there") does not say whether the value is a file or a folder.
  - The relative paths (`fixtures/_bin/claude`, `fixtures/decision-waiting`, `--open fixtures/<fixture>`) do not say what they are relative to. `cargo test` runs from the crate folder.
  - The script needs the executable bit in git.
  - The search places are Unix-only. "The npm global folder" (line 1191) has no location unless the service runs `npm`, which line 624 forbids.
* **Fix:**
  - The value is the full path of the program file. Tests and `jg-shots` build absolute paths from `CARGO_MANIFEST_DIR/../../`, with `claude.cmd` on Windows.
  - Commit `fixtures/_bin/claude` with mode 100755.
  - List the fixed search folders on each OS, including Windows, with the npm folder written out.

**18. Linux CI is not set up to build or run the app.**
* **Lines:** 850, 853, 859 and 1388.
* **Problem:**
  - Only `xvfb` and `mesa-vulkan-drivers` are installed. rodio (through cpal and ALSA) and GPUI on Linux need system development packages to compile. The context files name none, so the exact list is UNVERIFIED.
  - `VK_DRIVER_FILES` has no value.
  - Only the shots job runs under `xvfb-run`, but the `check` job runs `ui.rs`, which may need a display.
* **Fix:** step 1 records the exact apt list from the GPUI Kit Linux setup docs and the lavapipe ICD path in `ci.yml`. Run `just check` and `just shots` on Linux under `xvfb-run -a`.

**19. `paths.rs` leaves several cases open.**
* **Lines:** 1103 to 1108.
* **Problem:**
  - The folder layout under `JAMGOBLIN_HOME` is not given.
  - There is no Linux fallback when `$XDG_RUNTIME_DIR` is unset.
  - On macOS, the Unix socket path limit is about 104 bytes. A temporary `JAMGOBLIN_HOME` under `/var/folders/...` can pass it. (This is general knowledge, not from the context files.)
* **Fix:** give the layout, for example `<home>/run`, `<home>/config` and `<home>/logs`. Give the fallback, for example `/tmp/jamgoblin-<uid>` with mode 0700. Add a length check that falls back to a short path.

**20. The app and the service can compute different socket names.**
* **Lines:** 714, 1129 and 1249.
* **Problem:** both sides use `env!("CARGO_PKG_VERSION")`, in different crates. `[workspace.package]` sets no `version`, so the two crates can drift, and the app then never finds its service.
* **Fix:** add `version = "0.1.0"` to `[workspace.package]` and require `version.workspace = true` in every crate. Or define `pub const BUILD: &str` once in `jg-protocol`.

**21. The CI macOS job never runs the comparison.**
* **Lines:** 802, 855, 856 and 1418.
* **Problem:** the CI `shots` job "runs `just shots`" (line 855). Line 802 says `just shots` writes images only. A comparison happens only with `--compare` (line 1418), and no recipe or job passes it. So `changed.txt` is never made.
* **Fix:** add a `shots-compare` recipe (or `just shots --compare`), and make the macOS CI job call it. Define the command line of `jg-shots`, including how `[fixture]` reaches it.

**22. An AGPL crate in the GPUI tree would stop step 1, and the plan gives no next action.**
* **Lines:** 818 and 819. `concepts_brief.md` line 66; spec Q10.
* **Problem:** `concepts_brief.md` line 66 says "Some Zed crates are GPL or AGPL". `deny.toml` denies AGPL, and step 1 may add only licences that are compatible with GPL-3.0. If `gpui` pulls in an AGPL crate, `just check` cannot pass.
* **Fix:** state the action. For example: stop and ask the owner under Q10. Add a `[[licenses.exceptions]]` entry only with the owner's approval, and name the crate.

### Behaviour rules

**23. `load_project` cannot report that a folder is not a project, and a newer schema does not stop the open.**
* **Lines:** 891, 1005, 1092 and 1163. Spec line 590.
* **Problem:**
  - `load_project` returns no `Result` (line 1005). A missing folder, or a folder with no `jamgoblin.toml`, has no defined reply.
  - Spec line 590 says "An older app refuses to open a newer project". The plan makes the newer schema an error inside the snapshot, and does not say whether the open fails.
  - The plan does not say which reply (`Rejected` or `Error`) `ReadBlob` uses for `OutsideRoot`, `NotFound` and `Io`, or what `ReadLog` returns for an unknown run.
* **Fix:** return `Result<ProjectSnapshot, StoreError>`, with `NotAProject` and `NewerSchema { needed }`. Map each `StoreError` to a reply. The app shows one error screen for a newer schema.

**24. The badge lookup and the blocker reasons are not defined.**
* **Lines:** 942 to 951, 956, 1064 and 1344.
* **Problem:**
  - Records are stored as `<content_hash>.toml` (line 942). The case "a record whose `content_hash` does not match" (line 950) can only happen if records are found by `path`. The plan does not say which key is used, or whether sources are followed more than one level.
  - `export-blocked` must show "Three blockers, each with a reason" (line 1064), and needs-you shows "one suggested action each" (line 1344). `AssetEntry` has no reason field, so a stale record looks the same as a file that was never stamped.
* **Fix:**
  - Define the lookup. For example: the record whose `path` equals the media path. A hash mismatch gives `Badge::Unknown` with the reason `StaleRecord`. Sources are followed one level only.
  - Add `reason: Option<BlockerReason { NoRecord, StaleRecord, NotCommercial, RightsUnknown, SourceBlocked(RelPath) }>` to `AssetEntry`. Put the reason and action texts in `words.rs`.

**25. The sprite manifest has no schema.**
* **Lines:** 1323 to 1330 and 1379.
* **Problem:**
  - The manifest fields are prose only.
  - `decoded_budget_mib` is listed "for each loop", but it is one total of 64 MiB (line 1325; spec line 587).
  - The room layer sizes, which the formula needs, are not in the manifest.
* **Fix:** give the TOML schema. For example: a top-level `decoded_budget_mib = 64`, `[room]` with its layers and sizes, and `[[character]]` with `[[character.loop]]` tables. State the formula in terms of these fields.

### Art track

**26. Art sidecars have three shapes and two naming rules (round 1 readiness-1-13, in part).**
* **Lines:** 785, 941, 957, 1378, 1441 and 1453. Spec line 338.
* **Problem:**
  - The `Sidecar` type holds `provider, model, prompt, cost, created, task, sources` (line 941).
  - The `art-src/studio/` sidecars "record the model, seed, URL, hash and cost" (line 1441).
  - The copied template `image.py` writes the template's own sidecar format (line 1453).
  - Line 1378 names a sidecar `<character>/<state>.json`. That breaks line 957, "A sidecar is exactly `<media file name>.json`".
* **Fix:** use one schema: `Sidecar` plus optional `seed`, `url` and `content_hash`. Say that `image.py` is changed to write it. State the loop sidecar as a named exception that applies only to the app's own assets, or name it `<state>/00.png.json`.

**27. Step 7 has no tool and is not in the M1 done rule.**
* **Lines:** 639, 641, 700 to 702, 1487 and 1556.
* **Problem:**
  - `render.py` writes straight into `crates/jg-app/assets/studio/<character>/<state>/` (line 1487). So the pilot renders in 6c (characters that may not be department characters) and partial 6d renders overwrite the placeholders before step 7.
  - Line 639 calls the swap "a data-only change", but no script writes the final `manifest.toml` or the loop sidecars of file 44.
  - "M1 closes when both tracks are done" (line 641), and line 1556 repeats it. Step 7 sits under "Both tracks" and belongs to neither, so M1 can close before the final sprites are in the app.
* **Fix:**
  - `render.py` writes to `tools/art/out/render/<character>/<state>/`.
  - Step 7 runs a named script, for example `tools/art/install_sprites.py`. It copies the approved loops into `crates/jg-app/assets/studio/` and writes `manifest.toml` and the loop sidecars.
  - Write: "M1 is done when steps 1 to 7 are done and the owner approves the M1 screens with the final sprites."

**28. The pilot matrix and the "human fix" unit are not defined.**
* **Lines:** 682 to 692, 1491 to 1501 and 1564.
* **Problem:**
  - Line 682 says the pilot is "defined here in full", but it does not say which combinations run. 3 characters × 3 image-to-3D models × 2 riggers × 2 clip sources × 2 agents is far too many.
  - It does not say which character the agent comparison uses, or how the two agents' scripts sit side by side in `tools/art/blender/`.
  - `pilot.py` "runs the pilot", but the agent comparison and the human fixes are manual work.
  - The acceptance rule needs "2 or fewer human fixes" per loop (line 1564), and "human fix" has no definition.
* **Fix:**
  - Give the run list. For example: each character through every mesh model, the best mesh through both riggers, and one clip source for each loop.
  - Name the character for the agent comparison, and put each agent's scripts on its own branch.
  - Say that `pilot.py` only measures and writes the CSV.
  - Define it: "A human fix is one hand edit by the owner or the implementer to a mesh, rig, script or frame before the loop is approved."

**29. The spend caps cannot be enforced as written.**
* **Lines:** 678, 679, 691, 698, 1449 and 1570.
* **Problem:**
  - Step 6b spends money (4 key images and 4 meshes) and has no cap.
  - Line 1449 applies "the cap of the current step", but a script cannot know the current step, and `spend.json` holds one running total.
  - Line 691 stops when the spend "reaches" the cap. Line 1449 refuses a call that "would pass" it. These are two different rules.
  - Line 1570 allows "or the owner approved more", but there is no way to raise a cap.
* **Fix:**
  - Add a required `--step 6b|6c|6d` to every paid script, and keep a total for each step in `spend.json`.
  - Set a cap for 6b, for example $10.
  - Add `price_usd` entries to `models.toml`, so a script knows a call's cost before it makes the call.
  - Add an owner override, for example `--cap <usd>`, recorded in `spend.json`.
  - Use one wording: "refuses a call that would pass the cap".

**30. No tool fetches the base clips.**
* **Lines:** 687, 1461, 1466 and 1477.
* **Problem:** `loops.py` builds the loops "from the base clip", and line 687 names Tripo v1.0 presets and HY-Motion as sources. No script in file 49 gets either.
* **Fix:** add `tools/art/clip.py <rigged model> --source tripo-preset:<name>|hy-motion:"<text>" --out <dir>`. It writes a sidecar like the other scripts. Add it to the "new" list at line 1461.

## Nit

1. **Coverage (lines 801, 1036 and 1549).** One `cargo llvm-cov` call with two `-p` flags gives one combined number. Lines 1036 and 1549 say "each". Run it once per crate.
2. **`expect.toml` (lines 1046 and 1049).** `contains` is defined but never compared. Compare it or drop it. Say that the checks are matched as a set.
3. **Round-trip scope (lines 1022 and 1063).** "Every task in `fixtures/`" includes the files that are broken on purpose. Exclude the files named in each `expect.toml`.
4. **Snapshot order (lines 992 and 1204).** The order of the snapshot lists is not defined, and directory order differs by OS. Sort every list by `RelPath`.
5. **`shots-accept` (line 803).** It needs `-D shots/macos`. It copies `changed.txt` into the baseline, and it never deletes removed screens. `<run-id>` clashes with the domain `RunId`. Rename it `<ci-run-id>`.
6. **Shot paths (lines 855, 1413, 1415 and 1417).** The `<os>` values are not named. The first-run screens have no fixture folder; use `shots/<os>/_first-run/`. The ids `needs-you` and `rights` are not the labels "Needs you" and "Usage rights"; add a label column.
7. **`just dev` (lines 792 and 1134).** It starts the replay service in the foreground, which blocks the recipe. The app may start its own service without replay first. A live service from an earlier run makes the replay service exit. Run the service in the background, and wait for the socket.
8. **Control signal (lines 1182 and 1260).** `ServiceNotice { text: "replay-restart" }` hides a control signal in display text. Add `PushEvent::ReplayRestart`. Line 1260 routes neither `RuntimeStatus` nor `ServiceNotice`; name the model that receives each one.
9. **Reconnect (lines 1253 to 1258).** "The client starts and connects every 1 s" could start a service every second. Write "start once, then retry the connection". The "Reinstall Jam Goblin" screen is the wrong action for a crashed service.
10. **Stale socket (lines 1133 to 1135 and 1162).** Only "refused" is handled. "Not found", Windows pipes and two services starting at the same moment are not covered. Use a bind lock. The broadcast channel capacity is not given.
11. **Status line (lines 1065, 1275 to 1286 and 1294).** The table always prints `<HH:MM UTC>`, but times are UTC only while the clock is pinned. The fixture text leaves out ": plan limit reached". The text does not say when "(or the `reason`)" applies, or whether "+N more" counts finished runs.
12. **"Task" for async work (lines 1152 and 1248).** This is left over from round 1. Write "connection handler" and "a future started with `cx.spawn`".
13. **Format freeze (lines 892 and 1085; spec lines 59 and 88).** Line 892 and spec line 59 say format v1 freezes in M3. Spec line 88 says "the milestone that adds agents", which is M2. Line 1085 ties `PROTOCOL_VERSION` to M2. Use M3 everywhere.
14. **Model re-check (lines 675, 1512 and 1513).** Step 6a checks once, but file 50 says "before a production batch", which also covers 6d. The order of the dated sections is unclear. Write: "Re-check at the start of 6a and of 6d if the newest section is older than 14 days. New sections go at the end."
15. **Ledger (line 1459).** "`ledger.py` (replaced by sidecars here)" contradicts spec lines 225 and 339: the rights records take the ledger's place. Write "replaced by rights records".
16. **Lost evidence (lines 826, 1449, 1505 and 1569).** The verdicts and `spend.json` live in the git-ignored `tools/art/out/`, so the 6d acceptance evidence is never committed. Move them to, for example, `docs/art/verdicts/`.
17. **README (lines 769, 803 and 804).** "For art work only" lists Python and `gh`, but `just fixtures` needs Python and `just shots-accept` needs `gh`.
18. **Performance (lines 1231 and 1557 to 1560).** There is no tool for RSS and CPU, and no hook for "first painted frame". "Each line passes at its number" is unclear. The 5% CPU target is not in Goal 8. Line 1231 measures cold start only, not all of Goal 8.
19. **`set_field` (lines 879 and 1024).** The function takes 3 arguments. The test calls it with 2 and checks "the path".
20. **Terms (lines 622, 627, 628, 630 and 673).** "Review points" clashes with `ReviewPoint`; write "owner approvals" and list them. "In four sub-steps" lists five items, and 6a has no review page. "State" and "loop" also mean run state and "the screenshot loop"; write "character state" and "animation loop".
21. **Wire names (lines 1089 to 1093; spec line 286).** The spec writes `open_project` and the plan writes `OpenProject`. State the serde wire names once.
22. **Board column (line 914; spec line 393).** The spec's board has an "open" column, and the plan's has "Ready". Fix the spec line.
23. **Flag names (lines 1129 and 1227).** The service uses `--socket` and the app uses `--service` for the same name. Use one name.
24. **Snapshot size (line 996).** "Its size grows with the number of items, not with history" is false, because `runs` grows with every run.
25. **Theme tokens (line 1302).** Say whether `theme.rs` reads the table from `docs/art/style.md` at build time, or the implementer copies it by hand.
26. **6b look test (lines 679 and 1481).** The look tests use `shader.py`, which reads "from `style.md`", but `style.md` is written after the pick. Let `shader.py` take its settings as a file or arguments.
27. **Art tool inputs (lines 806, 807, 1475 and 1501 to 1505).** The `review.py <batch>` input is not defined (the template uses `spec.json`). The page has no rating fields, and "people rate" names no one. The Blender script `<args>` and the file names inside `art-src/studio/<character>/` are not given.
28. **6d acceptance (lines 1567 to 1570).** The rule does not cover the room (6d-7).
29. **Pilot characters (lines 683, 695 and 1565).** The plan does not say whether the 3 pilot characters are department characters, who defines the 6 characters, or who chooses between a custom skeleton and 2D cut-out.
30. **Wording (lines 687 and 688).** Rigging runs on fal through `rig.py`, so write "the Blender scripts (`import_clean.py`, `loops.py`)". Rewrite the Hyper3D reason sentence: "Every loop takes its base clip from Tripo v1.0 presets or HY-Motion, retargeted in Blender. The pilot records which one."
31. **Style check (line 693).** It has no question, no output and no one who settles its findings. Copy the hand-off from `template-fresh-read.md` lines 74 to 91.
32. **`claude --version` (lines 624 and 1079).** "Read-only" is UNVERIFIED; `concepts_brief.md` line 56 says the CLIs update themselves, and Q5 is open. The fake output format `2.1.0 (Claude Code)` is also UNVERIFIED.
33. **`directories` in `jg-app` (lines 1102 and 1223).** `paths.rs` is meant to be the single definition of the folders. Drop the direct dependency.
34. **File 28 label (line 1116).** It says "Unit tests" but lives in `tests/`, so it is an integration test.
35. **Fixture table (lines 1059 to 1062).** The paths leave out the `.jamgoblin/` prefix.
36. **Fixture audio (line 1054).** Pillow and the standard library can write only WAV. Say "WAV".
37. **Disabled actions (lines 1341, 1357 and 1358).** "The same tooltip as the other M1 actions" is defined only for chat. "Approve" is disabled, but no view places an Approve button.
38. **First run (lines 1242 and 1355).** Say what shows with no `--open` when recent projects exist, and whether `--open` adds to the recent list.
39. **OS coverage (line 1552 against lines 652 and 861).** "On all 3 OSes" ignores the step-1 fallback that removes an OS.
40. **GPUI Kit reuse (file 6; `research_findings.md` line 123).** GPUI Kit ships a CLAUDE.md and skills. `AGENTS.md` should point to them.
41. **File 49 layout (lines 1446 to 1449).** Dependencies, keys and spend sit under "Type / Scope". Every other file puts such details under "Proposed Changes".
42. **No actor (lines 1383 and 1525 to 1531).** "Set by open question Q14" and "are updated" do not say who acts.

## Claim check summary (egm-codebase-details)

- **VERIFIED against the context files:** the art model picks and alternates (Tripo H3.5, Meshy 7.5, Seed3D 3.0, Hyper3D Rigging, Tripo rig v3.0 and v2.5, Tripo v1.0 presets, HY-Motion, `openai/gpt-image-2.6-sunburst`, MAI-Image-2.7-Flash); Opus 5.5 and GPT-6.3 Astra; Blender 5.3 EEVEE light nodes; Mixamo exclusion; the template tools and "Copy verdicts"; `OPENROUTER_API_KEY`; MIT-0; Git LFS for source models; `gpui_kit::driver`, the virtual list and Markdown; the sprite memory sums.
- **UNVERIFIED (no context file covers them):** every Rust crate name, feature and version; edition 2024; the cargo-deny v2 format; `taiki-e/install-action`; the backends for each OS and WARP; `FAL_KEY`; the GPUI Kit APIs at line 1237 (the spec cites Context7 at line 603, but that source was not supplied); the driver commands; `img()`; Inter being OFL-1.1.
- **CONTRADICTED:** one, internal to the design. Line 1459 says the ledger is "replaced by sidecars", and spec lines 225 and 339 say the rights record takes the ledger shape (Nit 15).

## Result

**Not ready.** 1 Blocker, 30 Majors, 42 Nits. Round 1: 20 of 24 Majors resolved, 4 still present in part.
