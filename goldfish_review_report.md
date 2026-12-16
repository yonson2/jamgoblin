# Goldfish Annotated Review Report (Stage 9, round 2)

**Status: resolved (2026-12-16).**

**Target:** `docs/designs/jam_goblin.md`, DetailedRange (now lines 614 to 1689), plus 4 one-line fixes in the feature spec.

**Source:** `implementation_readiness_report.md` (round 2, the one allowed re-audit). The round 1 record is in `goldfish_review_report.round1.md`.

**Owner's choice:** resolve the Blocker and the 30 Majors, and log the Nits as accepted. This is the last pass: the re-audit cap is reached, so no further audit runs.

**Backup of the design before this pass:** `/private/tmp/claude-502/s/630296297425/scratchpad/jam_goblin.before-stage9r2.md`

## Classification

All 31 items are PROPOSE FIX. None is CONTESTED, ESCALATED or DECLINED. The Blocker came from the round 1 batch (my own edit to the run-model rule).

## What was applied

| Item | Fix in the design |
|---|---|
| B1 Replay shows nothing | New `replay_start` snapshot (no runs, chat cursors at 0), sent on `Subscribe` and after `ReplayRestart`. `RunEvent` carries `log` and `index`, and `text_delta` has no index. A `RunModel` is created on its first event. Department state comes from the `RunModel`s. Spec line about replay updated. Tests added (files 24, 35, 45). |
| 1 Undefined types | `RunId`, `DecisionId`, `ContentHash`, `Date`, `DateTime`, `ProjectData`, `SocketName`, the `RunSummary` fields, the `Event` field types, and the parser and writer forms (files 15, 20, 22, 27). |
| 2 Round trip | One canonical layout, with rules and examples (file 25). Read with `toml` (serde), and edit with `toml_edit` `set_field` (files 1, 13). Python tools write the same layout. |
| 3 Run summaries | `summarize_run(log, lines, &ProjectData)`. Department from the task, `Producer` for producer runs. `decision` added to the `state` event (spec table too). `run_ended` overrides the last state. `cancelled` row. `ChatModel` and `ToolsModel`. |
| 4 Cursor and file names | Log file names fixed. Dedupe by `(log, index)`. |
| 5 Replay timing | Start at the first `Subscribe`. All waits divided by `speed`. Merge order and "a line waits for the line before it" (file 33). |
| 6 Fixture tools | `script.toml` schema with media flags. Content hashes are SHA-256 (Python `hashlib`), not blake3. |
| 7 Step 1 order | Checks join `just check` when their input exists. Step 1 tests only disabled audio. `placeholder.py` moved to step 4b. |
| 8 Check programs | `fixtures-check` is `cargo test -p jg-store --test fixtures`. Budget check is `tests/sprite_budget.rs`. |
| 9 Files per step | New table from each step to its file numbers. |
| 10 Crate dependencies | Table of `[dependencies]` and `[dev-dependencies]` for each crate. `windows-sys` added for Windows. `directories` removed from `jg-app`. |
| 11 Test reach | `jg-app/src/lib.rs`, `models/mod.rs`, `views/mod.rs`, `views/root.rs` added. |
| 12 `set_var` in edition 2024 | Only `main` reads the environment. Pure seams: `Folders::new(home)`, `AnimationClock::pinned`, `AudioMode::Disabled`. |
| 13 `ui.rs` mechanism | `ProjectModel::from_snapshot`, `BlobSource` trait with a fixture version, element ids, driver fallback. |
| 14 Driver and image APIs | Added to the step 1 check list with fallbacks. `ids.rs` with stable element ids. |
| 15 First-run `RuntimeStatus` | Sent on every connection right after `Welcome`. Test added. |
| 16 Windows pipe name | Name uses a hash of the per-user data folder, so it needs no SID and no unsafe code. |
| 17 Fake `claude` | Full program path, absolute from `CARGO_MANIFEST_DIR`, `claude.cmd` on Windows, mode 100755, search folders for each OS. |
| 18 Linux CI | Build packages recorded in step 1, lavapipe ICD path, `check` and `shots` under `xvfb-run -a`. |
| 19 `paths.rs` | Folder layout under a home, Linux fallback, long-socket-path fallback. |
| 20 Build version | `version` in `[workspace.package]`, and `jg_protocol::BUILD` used by both sides. |
| 21 Comparison never runs | `just shots-compare`, used by the CI macOS job. `jg-shots` command line defined. |
| 22 AGPL in the tree | Step 1 stops and asks the owner (Q10). Exceptions only with approval. |
| 23 Not a project, newer schema | `load_project` returns `Result`, with `NotAProject` and `NewerSchema`. Error-to-reply mapping. Error screen in `root.rs`. |
| 24 Badge lookup and reasons | Lookup by `path`, sources one level deep, `BlockerReason` with texts in `words.rs`. |
| 25 Manifest schema | TOML schema in file 44, and the budget formula uses its fields. |
| 26 Sidecar shapes | One `Sidecar` schema with optional `seed`, `url`, `content_hash`. `image.py` changed to write it. The loop sidecar is a named exception. |
| 27 Step 7 | `render.py` writes to `tools/art/out/render/`. `install_sprites.py` installs the loops. New M1 done rule (spec row too). |
| 28 Pilot matrix | Run list, painter for the agent comparison on 2 branches, "human fix" defined, `pilot.py` only measures. |
| 29 Spend caps | Required `--step`, a total for each step, `price_usd` in `models.toml`, one "would pass" rule, `--cap` override. **New: $10 cap for step 6b.** |
| 30 Base clips | `clip.py` added. |

## Nits

The 42 Nits are accepted as they are. These 8 were fixed because the Major fixes touched the same lines: 3 (round-trip scope), 8 (`ReplayRestart` push), 12 ("task" for async work), 15 (ledger contradiction), 19 (`set_field` call), 23 (one `--socket` flag), 24 (snapshot size sentence), 36 (WAV audio). The other 34 stay open for the implementer.

## Changes the owner should know

- **$10 cap for step 6b** (4 key images and 4 meshes). This is a new money number. Change it if you want a different cap.
- **SHA-256 instead of blake3** for `ProjectId` and content hashes, so the Python fixture tools need no extra package.
- **The Windows pipe name** no longer holds the user SID. A hash of the per-user data folder makes it unique for each user. The security descriptor still limits access.

## Counts

1 Blocker and 30 Majors fixed. 0 contested, 0 escalated, 0 declined. 42 Nits: 8 fixed with the Majors, 34 accepted.

## Still open (architecture, outside Stage 9)

Group D trust model (critic design-1-1 Blocker: worker permission and sandbox model), group F lifecycle details and Q13, the Risks table, the diagram fix (structural-1-3), and the other Stage 7 critic findings.
