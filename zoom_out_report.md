# Stage 5: Initial Zoom Out review

* **Target:** `docs/designs/jam_goblin.md` (lines 1 to 1074; FeatureRange 1 to 555, DetailedRange 556 to 1074)
* **Date:** 2026-12-16
* **Reviewers:** egm-zoom-out (against `zoom-out-standard.md`), egm-inventive-catalyst
* **Reading list:** `concepts_brief.md`, `research_findings.md`, and 4 template files (README, AGENTS, fresh-read, assets)

| Reviewer | Status | Raw findings |
|---|---|---|
| egm-zoom-out | completed | 1 Blocker, 9 Major, 6 Nit |
| egm-inventive-catalyst | completed | 10 Major, 3 Nit (its persona does not issue Blockers) |

After deduplication: **1 Blocker, 13 Major, 6 Nit.**

**Notes from the author's side (not from the reviewers).** These are for context only. They do not resolve any finding.
- **D5 option A** would reverse part of the author's process-model choice (B: app plus a local service). Option B keeps that choice.
- **D19's "missing Q4"** is intentional. Q4 was resolved and removed during drafting, and the other numbers were kept stable.

## Blocker

### D1. The art pipeline is inside Milestone 1 (both reviewers)

**Lines:** 558, 569 to 580, 620, 662, 969 to 979, 1001 to 1042, 1062, 1068 to 1072.

**Problem:** The M1 goals (lines 64 to 87) do not ask for final art. But steps 6 and 7 add:
- style rounds;
- a pilot of 3 models × 2 riggers × 2 agents;
- 288 frames;
- Python and Blender tooling, Git LFS, API keys and paid spend.

M1 cannot close until the owner has approved the art several times. Art research and production sit on the critical path of a milestone whose purpose is the data model and the UI.

**Suggestion:**
- Close M1 with placeholder silhouettes and 2-frame loops. These prove that `character.rs` and `sprites.rs` work.
- Move steps 6a to 6d, `tools/art/` and the art acceptance criteria into their own milestone. The final art then arrives as a data-only change through `manifest.toml`.
- Drop the Claude-against-Codex comparison, or keep it as a note inside that milestone.

## Major

### D2. Screenshots cannot show "a change as a changed image" (both)

**Lines:** 87, 187 to 190, 347, 873 to 880, 940, 993 to 999.

**Problem:** Replay runs on the wall clock, the sprite timer runs on its own clock, and the runner waits a fixed 2 s. Every run gives different images, and no baseline images are kept.

**Suggestion:**
- Drive replay and animation from one clock.
- Add a replay command that seeks to a time and pauses there. Derive the frame index from that clock, and drop the 2 s wait.
- Commit macOS baseline images and list the images that changed. Or state plainly that the owner compares the images by eye.

### D3. Sprite memory breaks Goal 8 (catalyst)

**Lines:** 59, 945, 976, 1065.

**Problem:** 288 decoded frames at 512 × 512 RGBA take about 288 MiB. That is above the 200 MB idle-memory goal before the app does anything else.

**Suggestion:**
- Decode only the current loop of each character, and prefetch the next one.
- Export frames at the displayed size (256) or as sheets.
- Put a memory budget in `manifest.toml` and check it in `just check`.

### D4. Worktrees and `.jamgoblin/` conflict (both)

**Lines:** 17, 55, 256, 287, 321, 435.

**Problem:** Each task runs in its own worktree, and every worktree has a copy of `.jamgoblin/`. Parallel changes to tasks and run logs then conflict when worktrees merge. This is the same merge conflict the design used to reject Alternative M.

**Suggestion:**
- State in the format section that only the service writes `.jamgoblin/`, and only on the main checkout.
- Worktrees either exclude `.jamgoblin/`, or the merge rejects their changes to it.
- Asset sidecars stay with the work product.

### D5. The separate service process in M1 (both)

**Lines:** 124 (Q13), 198, 241 to 256, 412 to 424, 805 to 911.

**Problem:** M1 runs no agents, but it still pays for sockets, named pipes, auto-start and a handshake. A version mismatch also restarts the shared service, which would kill every run in progress once agents exist.

**Suggestion:**
- **Option A:** run `jg-service` inside the app process in M1, behind `jg-protocol` over a channel. Add the socket transport when agents arrive.
- **Option B:** keep the separate process, but put the version in the socket name and drain the old service instead of killing it.
- Choose after answering Q13.

### D6. No early proof that rendering works in CI (zoom-out)

**Lines:** 560 to 568, 665 to 673.

**Problem:** The brief's spike S1 (a GPUI shell with screenshots and audio on 3 OSes) was dropped. The screenshot job on Linux and Windows runners is unproven until step 5.

**Suggestion:**
- In step 1, take a hello-window screenshot with `gpui_kit::driver` on all 3 runners.
- Add a rodio check for machines with no audio device.
- If this fails, lower Goal 4 of M1.

### D7. Format v1 is frozen before any real project exists (zoom-out)

**Lines:** 66 to 69, 293 to 311, 532, 680, 698, 743.

**Problem:** The format is declared stable before any agent has written a real project with it.

**Suggestion:**
- Call it v0 (unstable) in M1, and keep the round-trip tests.
- Add the migration rules and the "refuse a newer version" rule when real projects are written.

### D8. Committed run logs (both)

**Lines:** 200, 300, 310, 436 to 442, 523, 529, 751 to 752.

**Problem:** Storing every `text_delta` line duplicates the `message` lines and grows the repository. Full transcripts also publish prompt text.

**Suggestion:**
- Keep `text_delta` in the protocol only. The recorder merges the deltas into one `message` per turn before writing.
- Consider a separate git ref for run logs, so they stay out of pushes of the main branch.

### D9. `ProjectChange` partial reload is premature (zoom-out)

**Lines:** 255 to 256, 822, 860 to 871, 918.

**Problem:** Reloading only the changed files and sending small changes adds code and edge cases with no proven need.

**Suggestion:**
- On any change, run `load_project` again and push a full `Snapshot`.
- Remove `ProjectChange` until profiling shows a need for it.

### D10. Usage-rights enforcement has gaps (both)

**Lines:** 53, 123, 162, 277 to 290, 325 to 327, 732 to 735.

**Problem:** Sidecars cover `art-src/` and `audio-src/`, but the export ships `game/`. The rights values are also self-reported by the agent.

**Suggestion:**
- Every media file in `game/` must link to a sidecar, and the export check walks `game/`.
- Add a `stamped_by` field to `Rights` now.
- Answer Q12 with service-side media tools, so the service and not the agent stamps the rights.

### D11. Stages R0 to R4 are not defined in this document (zoom-out)

**Lines:** 7, 43, 45, 101, 108, 129.

**Problem:** The design refers to R1 to R4, but only the brief defines them.

**Suggestion:** Copy the stage table from `concepts_brief.md` (lines 108 to 114), and tag each later component with its stage.

### D12. No path for large data (catalyst)

**Lines:** 242, 331, 771, 816 to 825, 956, 965.

**Problem:** The chat log sits inside the snapshot and grows with no limit. Image and audio bytes have no stated route from the service to the app. The protocol's 16 MiB frame limit will be hit.

**Suggestion:**
- Limit the snapshot to state and cursors.
- Add a `ReadLog` command and a chunked `ReadBlob` command.

### D13. Reviewer read-only depends on a revert (catalyst; later milestone)

**Lines:** 54, 322, 522.

**Problem:** A reviewer can change files during its session, and the change is only reverted afterwards.

**Suggestion:** Run each reviewer in a disposable worktree at the reviewed commit, so there is nothing to revert.

### D14. Task status is stored twice (catalyst Major, zoom-out Nit)

**Lines:** 266 to 289, 708 to 718, 762, 779.

**Problem:** The status is both a header field and the folder name, so the two can disagree.

**Suggestion:** Keep one source. The reviewers disagree on which:
- the catalyst says the header only, with a stable file path;
- zoom-out says the folder only.

Both agree to derive the decision status from `choice`, and to drop `findings_count`. **The owner decides.**

## Nit

- **D15.** Move `scrub.rs` to the milestone that adds the run recorder, inside `jg-service` (lines 596, 744 to 752).
- **D16.** Put `--fixture-mode` behind a build feature, or inject the runtime status in tests (lines 790, 802, 840, 995).
- **D17.** The watcher should recognise its own writes by matching the hash of the last written content, not by a timing window (lines 256, 871).
- **D18.**
  - Split `jg-domain` into a crate with no I/O and a filesystem crate. This makes "the app never reads files" a compile-time rule, not a convention.
  - Define `paths` once instead of copying it (lines 629, 844 to 850, 908).
- **D19.**
  - Defer the GPL check on `templates/` until templates exist (lines 610 to 613, 1057).
  - Defer the 10,000-item measurement (lines 60, 1066).
  - The reviewers also report "Q4 missing" (lines 116 to 117). See the author's note at the top.
- **D20.** Each producer message starts a session from cold. Keep a prepared producer brief on disk, so each start is cheaper (lines 179 to 181, 320, 465). This is for a later milestone.

## Decisions the owner must make

1. **D1:** move the art pipeline out of M1, or keep it in.
2. **D5:** option A (the service inside the app process in M1) or option B (keep the separate process, versioned socket, drain instead of kill).
3. **D14:** status in the header only, or in the folder only.

## Resolution (2026-12-16)

The owner decided these points, and the fixes were applied to `docs/designs/jam_goblin.md`:

| Finding | Resolution |
|---|---|
| D1 | The art stays in M1 as a parallel track. The code never waits for it. M1 closes when both tracks are done. The Claude Code against Codex comparison stays in the pilot. |
| D5 | Option B. The socket name carries the protocol version. An old service is drained, never killed. A per-user project lock stops two services from opening the same game. |
| D14 | The status is in the header only, and the path is stable. The decision status is derived from `choice`. `findings_count` is dropped. (The owner asked the agent to pick; the agent recommended this option and the owner did not object.) |
| D2 | One clock. Replay can freeze at a time, and the app's animation clock follows it. The 2 s wait is gone. The CI macOS job compares against a committed baseline and lists changed screens. |
| D3 | Frames are 384 × 384, shown at 192 × 192 points. Only the current loop is decoded. A budget of 64 MiB is checked by `just check`. |
| D4 | Only the service writes `.jamgoblin/`, in the main checkout. A worktree merge that touches it is rejected. |
| D6 | Step 1 proves window screenshots on 3 CI runners, and the no-audio-device path. |
| D7 | The format is v0 (unstable) in M1. It is frozen as v1 when agents write real projects. |
| D8 | `text_delta` is live only. Run and chat logs are committed to the orphan branch `jamgoblin/runs`. |
| D9 | `ProjectChange` is removed. Every change pushes a full snapshot. |
| D10 | Sidecars list their `exports` in `game/`, and the export check walks `game/`. `stamped_by` was added. Q12 is narrowed: all paid media calls go through the service. |
| D11 | The stage table (R1 to R4) was added to Goals. |
| D12 | The snapshot holds state and log cursors only. `ReadLog` and chunked `ReadBlob` were added. |
| D13 | Reviewers run in a disposable worktree at the reviewed commit. |
| D15 | `scrub.rs` was removed from M1. It moves to the recorder milestone. |
| D16 | `--fixture-mode` is behind the cargo feature `fixtures`. |
| D17 | The watcher recognises the service's own writes by content hash. |
| D18 | The new crate `jg-store` holds all file I/O. `jg-domain` has no I/O. Socket paths are defined once, in `jg_protocol::paths`. |
| D19 | The `templates/` GPL check and the 10,000-item measurement are deferred. The missing Q4 is intentional. |
| D20 | A prepared producer brief (a cache outside git) was added to the producer design. |

---

# Stage 5 re-audit (after the fixes)

* **Target:** `docs/designs/jam_goblin.md` (lines 1 to 1155; FeatureRange 1 to 586, DetailedRange 587 to 1155)
* **Reviewers:** egm-zoom-out, egm-inventive-catalyst (both completed). The synthesizer checked the key line claims against the text.
* **Result:** no Blocker; 11 Major findings (N1 to N11); 11 Nits. N1 to N3 and N7, together, stop the M1 screenshot loop (M1 Goal 4) from working as written.

## Prior findings

| ID | Status | Why |
|---|---|---|
| D1 | Resolved | Two tracks (lines 217, 595, 1143). See N9. |
| D2 | Partly | One clock and a frozen replay exist. The images are still not stable (N1 to N3). |
| D3 | Partly | The 64 MiB budget counts only the current loops. The prefetch breaks it (N5). |
| D4 | Partly | The single-writer rule exists. Agents can still write sidecars (N6). Nobody is named to commit `.jamgoblin/`. |
| D5 | Resolved (option B) | The drain and the lock have gaps (N7, N8). |
| D6 | Resolved | Step 1. |
| D7 | Resolved | v0 throughout. |
| D8 | Partly | `text_delta` is live only. This removes the streamed chat from M1 (N4). |
| D9 | Resolved | Full snapshot only. |
| D10 | Partly | `stamped_by` was added, but an agent can forge it (N6). |
| D11 | Partly | The table exists. The promised stage tags are not used later. |
| D12 | Partly | `ReadLog` and `ReadBlob` exist. The snapshot still grows with history (N11). |
| D13 | Resolved | |
| D14 | Resolved | |
| D15 | Partly | Line 1133 still lists "secret removal" tests. |
| D16 | Resolved | |
| D17 | Resolved | It is dead code in M1 (see Nits). |
| D18 | Resolved | The "compile-time rule" wording claims too much (see Nits). |
| D19 | Resolved | |
| D20 | Resolved | |

## New findings

### N1. Major: replay contradicts the snapshot (both)
**Lines:** 807 to 810, 817 to 819, 938 to 941, 987, 1070, 850.
**Problem:**
- Run summaries and cursors come from the complete fixture logs, but replay is frozen at 30 s. The status line and the character disagree in the same screenshot.
- `ReadLog` and then `RunEvent` deliver the same lines twice, and a replay loop adds duplicates.
- One global freeze at 30 000 ms misses the states at the end of the logs (for example `rate-limited`).

**Suggestion:**
- In replay, build summaries, cursors and `ReadLog` only from the lines released so far.
- Remove duplicates by `(run, seq)`, and reset on a loop.
- Set `freeze_at_ms` per fixture in `fixture.toml`, with "end of logs" as the default.

### N2. Major: a frozen clock never lets a character change state (both)
**Lines:** 1015, 939, 994.
**Problem:** "Finish the current loop, then switch" never fires while the clock is frozen.
**Suggestion:** Switch at once when the clock is frozen or reduce motion is on.

### N3. Major: screenshots are stable on one machine only (both)
**Lines:** 378, 685 to 686, 711, 1011, 1074, 1080.
**Problem:**
- CI makes the baseline, but the local `just shots` compares against it.
- Text such as "Paused until 14:00" depends on the wall clock and the time zone.
- GPUI Kit widgets (spinners, fades) run on their own timers.
- Fonts are not bundled, and `macos-latest` changes without notice.

**Suggestion:**
- Compare against the baseline in one place only.
- Freeze an absolute "now", with TZ=UTC.
- Bundle the fonts, and pin the runner image.
- Force reduce motion, and move the pointer off the window before each capture.

### N4. Major: M1 cannot show streamed chat (both)
**Lines:** 92, 376, 329, 938, 1028.
**Problem:** Goal 3 promises a streamed chat, but the logs never hold `text_delta`.
**Suggestion:** `replay.rs` splits each `message` into deltas of a fixed size. Or reword Goal 3.

### N5. Major: the sprite budget fails its own worst case (both)
**Lines:** 560, 1019 to 1020, 1050.
**Problem:** With 6 prefetches at once, the decoded frames take 81 MiB, which is above 64 MiB. The room layers are not counted.
**Suggestion:**
- State the formula: current loops + prefetch slots + room layers.
- Limit the number of prefetch slots.
- Rely on the RSS measurement as the final check.

### N6. Major: agents can forge `stamped_by` (catalyst; confirmed)
**Lines:** 280, 314 to 318, 356, 776.
**Problem:** Agents can still write sidecars in worktrees, and the stamp is not tied to the file content. Line 280, "Only the service writes project files", is false: agents write `game/` and sidecars.
**Suggestion:**
- The service keeps its stamps in `.jamgoblin/rights/`, keyed by each file's content hash.
- Reword line 280 to "project state (`.jamgoblin/`)".

### N7. Major: tests and `jg-shots` cannot isolate their service (both)
**Lines:** 271, 876, 899, 923, 953, 973, 1070.
**Problem:**
- `jg-shots` starts the service on a temporary socket, but the app always connects to the fixed path.
- The project lock is in the real per-user folder, so parallel runs collide.
- The lock type is not stated, so a crash can leave a lock in place for good.
- M1 cannot reach the case that the lock guards.

**Suggestion:**
- Add one override for the socket and the runtime folder, used by both the app and the lock.
- Use an OS advisory lock, or defer the lock to the milestone that adds runs.

### N8. Major: nothing triggers the drain, and builds with the same protocol share one service (catalyst; zoom-out Nit)
**Lines:** 260, 269 to 272, 562, 899.
**Problem:**
- A patch update that keeps protocol v1 connects to the old binary. This contradicts "same version".
- No message tells the old service to drain.

**Suggestion:** This stays inside option B; only the text needs fixing:
- Put the build version in the socket name, or define a `Drain` message.
- In M1, call it an "idle exit".

### N9. Major: the fixtures need the art track (zoom-out)
**Lines:** 852, 600, 605, 1084.
**Problem:** Fixture media come from `tools/art/`, which belongs to the art track. This contradicts "the code never waits".
**Suggestion:** Make the fixture media with no network, from placeholders or a test helper.

### N10. Major: the orphan branch works against portability (catalyst; later milestone)
**Lines:** 66, 319, 472, 476, 553.
**Problem:** A normal clone has no `jamgoblin/runs` branch unless that branch was pushed, and there is no merge rule between machines.
**Suggestion:** State the real guarantee (folder copy, bundle or branch push). Define a union merge.

### N11. Major: the snapshot still grows (catalyst; later milestone)
**Lines:** 274, 807 to 809, 819, 879, 927.
**Problem:** The snapshot holds item bodies and every run summary. A full reload reads every log again, and `ReadLog` has no byte limit.
**Suggestion:**
- Send headers only in the snapshot, and cache the summaries.
- Leave the log folders out of the reload trigger.
- Add `max_bytes` to `ReadLog`.

## Nits

- Line 1133: delete "secret removal".
- **Stage tags:** they are not used after line 52. CUJ 3 uses Suno (R3) with no tag. The R1 row drops PixelLab and ElevenLabs.
- **`jg-store`:**
  - "Only `jg-service`" (line 253) conflicts with "and tests" (816) and with line 1060.
  - A clippy `disallowed-methods` rule would make the rule real. Or fold the crate into `jg-service`.
- **Self-write detection:**
  - The content-hash check is dead code in M1 (line 931).
  - Compare against the content that the snapshot reflects, not against the last write.
- The studio art sidecars (line 1052) do not match `Sidecar` (one per state folder, plus `provenance.toml` at line 1095).
- Nobody is named to commit `.jamgoblin/`. Define "touches" as a diff from the merge base.
- The `toml` crate rewrites hand-edited headers, against the byte-for-byte claim (lines 311 and 827). Use `toml_edit`.
- **Replay and clock:**
  - The `Replay` command duplicates the CLI flags.
  - The app clock ignores `speed`.
  - There is one global `AnimationClock` but one `ReplayClock` per project.
- `ReadBlob` can return a torn file. Add a content hash.
- Missing crates: base64, a hash crate and a file lock.
- **Small text fixes:**
  - Add a blank line before line 618.
  - The 12 fps at line 1014 conflicts with the fps in the manifest.
  - `jg-shots` is missing from the crate table.
  - `RuntimeStatus` is not defined outside fixture mode.

**M1 scope added by the fixes:**
- **Real work in M1:** the project lock and the "finishing work" screen, and the content-hash map. The separate `jg-store` crate may also count.
- **No cost in M1:** the orphan branch, the reviewer worktrees and the producer brief.
