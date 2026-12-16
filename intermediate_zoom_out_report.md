# Stage 8: Intermediate Zoom Out

* **Target:** `docs/designs/jam_goblin.md` (lines 1 to 1155). The design has not changed since the Stage 5 re-audit, because the owner went on past Stages 6 and 7 without fixes.
* **Date:** 2026-12-16
* **Reviewer:** egm-zoom-out (completed), against `zoom-out-standard.md`.
* **Inputs:**
  - the 3 stage reports: `zoom_out_report.md`, `comprehension_report.md` and `critic_report.md`;
  - the reading list.
* **Purpose of this pass:**
  - Check the altitude across all open findings.
  - Group the findings into root causes.
  - Sort them into "before Stage 9", "before architecture approval" and "defer".
  - Flag the findings that should be contested.
* **Checks made by the synthesizer against the sources:**
  - **Brief:** "parallel departments" is an R1 non-goal (`concepts_brief.md` line 123).
  - **Template ledger:** it ties each shipped file to its row by content, and can list several sources (`template-assets.md` lines 13 to 18 and 46).
  - **Licence check:** `deny.toml` already denies AGPL and unknown licences (design lines 691 to 697).
  - **Benchmark:** the 11-point figure comes from GameDevBench (`research_findings.md` line 43).

## Altitude verdict

The design has enough context, but its detail sits in the wrong places.

- **The FeatureRange is too detailed on plumbing.** Lines 263 to 280 and 377 give code-level detail: socket names, 1 MiB chunks, hash-based self-write detection, the lock and the clock.
- **The product's core has too little detail.** The scheduler, permissions, run lifecycle and rights stamping (lines 342 to 356) carry Goals 2 to 5 and 7. The architecture findings collect there.
- **The DetailedRange is at the right altitude, with two exceptions:**
  - The art track is written at script level (model versions and Blender nodes, lines 1087 to 1104). Step 6a will make that text out of date.
  - One design choice causes most of the M1 findings: the screenshots come from a frozen replay.

## Root-cause groups

### A. Replay, snapshot and clock semantics (M1). Major. Fix before Stage 9.

**Covers:**
- re-audit N1, N2 and N4, the clock parts of N3, and the replay and clock nits;
- comprehension 1, 4, 6, 7, 8 and 32;
- critic style-1-9.

**The one change:**
- **Screenshots:**
  - They come from the end-of-log snapshot of each fixture, with no replay.
  - The app uses a fixed animation-clock time and applies state changes at once.
  - Times are shown in UTC.
- **Replay:**
  - `--replay <speed>` stays as a mode for development and demos only, and the service owns it.
  - Replay splits each `message` into synthetic `text_delta` pieces, so M1 Goal 3 (streamed chat) still holds.
  - The `Replay` protocol command, `--freeze-at` and the "frozen" state of `ReplayClock` are removed.
- **Run state:** one rule decides it: the snapshot's `RunSummary`, plus only the events after its `LogCursor`.
- **Characters:** add a table from event state to character loop and status text.
- **Text:** reword CUJ 6 (line 201).

**Note:** this reverses part of the D2 fix. D2 was a reviewer suggestion, not an owner decision.

### B. Wiring of the screenshot harness (M1). Major. Fix before Stage 9.

**Covers:**
- re-audit N3 (baseline, fonts, runner image) and N7;
- comprehension 3, 5, 20 and 22;
- critic style-1-10.

**The one change:**
- One override, `JAMGOBLIN_RUNTIME_DIR`, for the socket, the lock and the logs. The app, the service and `jg-shots` all use it.
- A new app argument, `--open <path>`.
- A fixed list of screens, with the route to each screen.
- The baseline is compared only in the CI macOS job, which uses a pinned runner image and bundled fonts. `shots-accept` copies the CI artifact.

### C. M1 scope that grew from the Stage 5 fixes. Major in total, each item a Nit. Fix before Stage 9 (deletions and rewording).

**Covers:**
- the "M1 scope added by the fixes" note;
- re-audit N5, the lock part of N7, the M1 wording of N8, and N9;
- the nit that self-write detection is dead code in M1;
- comprehension 9 and 27.

**The one change:**
- Remove the project lock and the self-write hash map from M1 (lines 876, 923, 931 and 953).
- Call the M1 behaviour "idle exit".
- Make the fixture media with no network.
- Write the sprite budget as a formula: current loops + at most one next loop + room layers.
- Name the milestone where the lock and the drain arrive.

### D. Trust boundaries between agents, service and director. Blocker for architecture approval only. Not a blocker for the M1 code track.

**Covers:**
- critic design-1-1, design-1-2 (the client authentication part), design-1-8 (the claim that "the attempted change is logged") and design-1-15;
- the false wording at line 280 (part of N6);
- the nit "who commits `.jamgoblin/`".

**The one change:** add one "Trust model" table.
- **Rows:** director/app, service, worker, reviewer, producer, and outside edit.
- **Columns:**
  - what each one may write;
  - how the service identifies it: a secret made at each app launch, and an MCP token for each run that expires;
  - the vendor CLI permission settings for each role.
- **Policy:**
  - Permission prompts are denied by default.
  - Add one line on prompt injection.
  - Record the remaining risk as accepted.
- **Do not** build a sandbox.

### E. Who sets usage rights, and the shape of a rights record. Major.

**Timing:** settle the shape before architecture approval. Preferably also before Stage 9, so that `asset.rs`, `rules.rs` and the `export-blocked` fixture are not written twice.

**Covers:**
- re-audit N6, the rest of D10, and the nit on the studio sidecars;
- critic design-1-9, design-1-10 and design-1-21;
- comprehension 15, 25 and 35.

**The one change:** reuse the ledger shape from the owner's template.
- The service writes one rights record under `.jamgoblin/` for each file in `game/`, with the file's content hash and a list of its sources.
- The badge is the worst badge among the sources.
- Sidecars hold provenance only.

**Note:** this replaces "no separate ledger file" (line 317). That line was a drafting choice, not an owner decision.

### F. Run lifecycle and versioning. Major.

**Covers:**
- critic design-1-3, -1-4, -1-5, -1-6, -1-7, -1-12, -1-16 and -1-22;
- re-audit N8, N10 and N11;
- comprehension 14 and 41;
- open questions Q2 and Q13.

**The one change:**
1. R1 runs one worker at a time, then its reviewer. This matches the brief (line 123) and the R4 row. Fix CUJ 4 (line 177).
2. Key the install folder, the socket and the MCP shim path by **build** version, not by protocol version. The protocol version stays as a guard in the handshake.
3. Add a short lifecycle paragraph:
   - a checkpoint commit;
   - resume in a fresh session;
   - backoff when the reset time is not known;
   - orphaned runs are marked failed;
   - child processes die with the service;
   - one producer session per project.

**Timing:**
- **Before architecture approval:** items 1 and 2, and an answer to Q13.
- **Defer to the milestones that add agents and the recorder:** the details of item 3, and N10, N11 and design-1-12.

### G. Milestone map and document structure. Major.

**Covers:**
- the rest of D11, and the stage-tag nits;
- critic design-1-13, structural-1-1, structural-1-2, structural-1-4 and structural-1-5;
- comprehension 16.

**The one change:**
- An ordered list of the R1 milestones. For example:
  - M2: driver, recorder and format v1;
  - M3: Godot export;
  - M4: media and usage rights.
- A Risks table that holds the deferred items from groups D, E and F.

**Timing:**
- **Before Stage 9:** the milestone list, because every "defer with a one-line note" needs a named milestone.
- **Before architecture approval:** the Risks table.

### H. Precision of format v0 and the protocol (M1)

**Before Stage 9:** comprehension 2, 10, 11, 12 and 13 (Major). The fixes:
- `ReplyBody::Opened { project }`;
- `toml_edit`, or a canonical header layout;
- the id form;
- the status stored as open, active or done, with "blocked" and "ready" derived;
- `parse_line` returns a `Result`.

**At implementation time:** the rest, which are Nits:
- comprehension 26, 29, 31, 33 and 35;
- critic style-1-17 and structural-1-19.

### I. Editorial. Nit, with exceptions.

- **Before Stage 9:** three one-line fixes:
  - style-1-1 (the wrong benchmark source);
  - design-1-13 (CUJ 1 tag);
  - the "secret removal" text at line 1133.
- **Before architecture approval:** structural-1-3 (the diagram contradicts the media route).
- **At finalisation:** all other text fixes.

## Contested findings

1. **The D2 freeze fix and the per-fixture `freeze_at_ms` from N1.** These add features where removing a feature is the better fix (see group A).
2. **N10 (portability of the orphan branch): downgrade to Nit, and defer.**
   - Run logs have unique file names (line 298).
   - Only the per-day chat file (line 300) can conflict. Name chat files per session instead.
3. **N11 (snapshot growth): downgrade to Nit, and defer.**
   - Line 274 already ties partial changes to profiling.
   - The one cheap part to keep: leave `runs/` and `chat/` out of the reload trigger (line 927).
4. **N5 and comprehension 9 (sprite budget): downgrade to Nit.** The arithmetic is right (81 MiB > 64 MiB), but the fix is one line.
5. **design-1-2, the part where the director confirms an outside edit to `choice`.** This conflicts with Goal 6, under which hand edits and `git pull` are valid inputs (line 280). Keep only the client-authentication part.
6. **design-1-1 stays a Blocker, but its fix should stay small.** State the CLI permission settings for each role and the accepted risks. Do not build a sandbox.
7. **design-1-12 (cost model): defer.** It is a planning estimate. It belongs in the Risks table and in Q2.
8. **style-1-8 is mostly fixed already.** `deny.toml` (lines 691 to 697) does the check. Only the wording in the NFR section (line 567) is behind.
9. **structural-1-4 is partly wrong.** CUJ 4 covers the rate-limit half of Goal 7. Only crash recovery, the result of a second opinion, and sharing or export have no CUJ.

## New findings

- **NF1. Major.** Lines 263 to 280 and 377, against lines 342 to 356.
  - **Problem:** the FeatureRange gives plumbing in detail but only sketches the core.
  - **Suggestion:**
    - Move the transport and clock detail to items 24 to 30.
    - Put the trust model and the lifecycle paragraph in their place.
- **NF2. Major.** Lines 7, 80, 257, 319, 342, 654 and 1147.
  - **Problem:** "later milestone" points to milestones that are never listed.
  - **Suggestion:** add the milestone list (group G).
- **NF3. Major.** Lines 314 to 317 and 774 to 778.
  - **Problem:** the design drops the owner's template ledger, which is content-hashed and multi-source. Dropping it causes N6 and design-1-9.
  - **Suggestion:** see group E.
- **NF4. Major.** Lines 136, 183 and 265.
  - **Problem:** Q13 controls three things:
    - the drain trigger;
    - recovery of orphaned runs;
    - "resumes when the limit resets" in CUJ 4.
  - **Suggestion:** answer Q13 before architecture approval.
- **NF5. Major.** Lines 269, 272, 562, 858 and 898.
  - **Problem:** the socket is keyed by protocol version, but the app and the service always ship together. This causes N8 and half of design-1-7.
  - **Suggestion:**
    - Key by build version.
    - Protocol v1 is frozen in M1 while format v0 is unstable, so call the protocol v0 until agents exist. This also answers comprehension 41.
- **NF6. Major.** Lines 177 and 350, against line 50 and brief line 123.
  - **Problem:** concurrency in R1 contradicts the brief.
  - **Suggestion:** state "one worker at a time" for R1, and limit the merge queue to R4.
- **NF7. Nit.** Lines 609 to 616 and 1087 to 1104.
  - **Problem:** the art track is written at script level.
  - **Suggestion:** move the model picks and the Blender internals to `tools/art/models.toml` and `docs/art/`. This does not reopen the decision to keep art in M1.
- **NF8. Nit.** Lines 851 and 896.
  - **Problem:** the `fixtures` cargo feature exists for one fixture (`cli-missing`).
  - **Suggestion:** use a real `--version` lookup, tested with a fake executable on PATH. This removes the feature and closes comprehension 22.

## Summary

- **Totals (groups and new findings):** 1 Blocker (group D, for architecture approval only), about 13 Major and about 4 Nit.
- **Before Stage 9:**
  - groups A, B and C;
  - the milestone list;
  - the Majors of group H;
  - three one-line fixes.
- **Before architecture approval:**
  - groups D and E;
  - group F (items 1 and 2, and Q13);
  - the Risks table;
  - structural-1-3.
- **Everything else:** defer to a named milestone, or fix at finalisation.

The M1 code track can start after the "before Stage 9" items. It does not have to wait for the architecture items.
