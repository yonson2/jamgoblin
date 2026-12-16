# Stage 7: Critic Review (round 1)

* **Target:** `docs/designs/jam_goblin.md`, FeatureRange lines 1 to 586
* **Date:** 2026-12-16
* **Reviewers:**
  - egm-design, against `feature-spec-standard.md`;
  - egm-structural, against `feature-spec-standard.md`;
  - egm-style, with no standard.
* **Reading list:** `concepts_brief.md`, `research_findings.md`, and the 4 template files.
* **Exclusions:** the reviewers were told the findings already in `zoom_out_report.md` and `comprehension_report.md`, and the owner's decisions. The synthesizer confirmed that no finding repeats one of those items or reopens a decision.

| Reviewer | Status | Raw findings |
|---|---|---|
| egm-design | completed | 1 Blocker, 12 Major, 9 Nit |
| egm-structural | completed | 8 Major, 12 Nit |
| egm-style | completed | 8 Major, 10 Nit |

After deduplication: **1 Blocker, 23 Major, 30 Nit.** Two items (structural-1-6 and style-1-5) were moved down to Nit.

## Blocker

### design-1-1. Worker agents have no permission or sandbox model

**Lines:** 13 to 15, 65, 318, 350 to 351, 481, 548 to 554.

**Problem:**
- Only reviewers (line 351) and Blender (line 554) have stated limits.
- A worktree is not a security boundary. A worker with a shell can write anywhere the user can, including:
  - the main checkout;
  - `~/.ssh`;
  - the CLI's credential store.
- The design does not say how CLI permission prompts are handled.
- The design does not cover prompt injection from MCP results.
- Goals 2 to 5 depend on this model.

**Scope:** this does not block the M1 code track. It blocks approval of the whole-product architecture.

**Suggestion:**
- Add a "Threat model and agent permissions" subsection.
- For each role, state the file scope, network, shell and allowed tools.
- Add `sandbox` to `capabilities()` (line 346).
- Say how a permission request reaches the director, or that it is denied by default.
- State the stance on prompt injection.

## Major

### design-1-2. Any process running as the user can fake a director action

**Lines:** 266, 273, 280, 312, 354.

**Problem:**
- Agents can connect to the socket and send `decide`.
- A hand edit that sets `choice` is accepted as a director decision.
- The session token sits in an environment variable, so it can leak into transcripts.

This is not the known N6 finding, which covers sidecars only.

**Suggestion:**
- Authenticate the app client separately, by peer credentials or a secret made at each launch.
- Treat an outside edit to `choice`, or to `stamped_by = director`, as a check that the director must confirm.
- Expire tokens at the end of the run, and remove them from logs.

### structural-1-1 (also design-1-11). There is no Risks and Mitigations section

**Lines:** 546 to 567.

**Problem:** The standard requires this section. The design has only one "Accepted risk" (line 553). These risks are not covered:
- changes to vendor terms, and drift in the CLI output format;
- the young age of GPUI Kit;
- Godot's community MCP, and screenshots that need a window;
- the untested core bet;
- art defects.

**Suggestion:** Add an H2 table with these columns: risk, impact, mitigation, stage and linked open question.

### design-1-3 (also style-1-4). The concurrency model contradicts itself

**Lines:** 50, 127, 177, 350, 352.

**Problem:**
- R4 says "parallel department agents".
- But CUJ 4 starts with "Two agents are working", and the scheduler has a merge queue.
- Nothing says what happens on a merge conflict.

**Suggestion:** State the concurrency in R1 (for example, 1 worker plus its reviewer), and make CUJ 4 match it. If R1 runs work in parallel, define what happens on a conflict.

### design-1-4. Writes can be lost, and producer sessions can race

**Lines:** 185 to 193, 280, 349, 354.

**Problem:**
- The director, workers and producer can each overwrite a change that another made.
- Two quick chat messages start two producer sessions.
- The chat history has no limit.

**Suggestion:**
- Each write carries the hash it read. The service rejects a stale write.
- Run one producer session per project, and queue the messages.
- Limit the history to the last N turns plus a summary.

### design-1-5 (also style-1-7). Pause and resume have no mechanism

**Lines:** 67, 175 to 183, 329, 335, 352.

**Problem:**
- "State saved" is not defined: a work-in-progress commit, a session id, or a fresh session.
- `until` is optional.
- To detect which subscription a run uses would need login data, which Goal 3 forbids.
- "No work is silently lost" conflicts with live-only `text_delta`, because a crash loses the turn in progress.

**Suggestion:**
- Define the checkpoint, and resume from a fresh session.
- Use backoff when `until` is not known.
- Check for a model switch at each turn.
- State plainly how much a crash can lose.

### design-1-6. Nothing covers a crash of the service itself

**Lines:** 67, 265, 557.

**Problem:** The CLIs that the service started become orphans. Kill-on-exit (line 557) does not run on a crash.

**Suggestion:**
- Make child processes die with the parent: kill-on-close Job Objects on Windows, or the Unix equivalent.
- On start, find runs that were left behind, mark them failed, and queue their tasks again.

### design-1-7. An in-place update breaks "drain, not kill"

**Lines:** 257, 261, 269 to 270, 562.

**Problem:**
- On Windows, the installer cannot overwrite a running exe.
- Old agents start the new `jamgoblin-mcp`, which looks for a different socket.

This is not the known drain-trigger finding.

**Suggestion:** Install each build in its own folder, named by version. Delete an old folder when nothing runs from it.

### design-1-8. The event log is not a "full transcript"

**Lines:** 212, 331 to 332, 348, 351, 472.

**Problem:**
- `tool_call` and `tool_result` keep only a `summary`.
- Two things need more than a summary:
  - the driver replay tests;
  - the claim "the change the reviewer tried to make is logged".

**Suggestion:** Keep the full tool input and output, with size limits. Or reword lines 212 and 472, and say where the raw vendor output for tests is kept.

### design-1-9. Usage rights cannot represent a file built from several sources

**Line:** 315.

**Problem:** The rule "exactly one sidecar" fails for sprite sheets and texture atlases, or it hides a non-commercial input.

**Suggestion:** Allow more than one source per file. The file gets the worst badge among its sources.

### design-1-10. Plan detection is assumed but not verified

**Lines:** 64, 167 to 173, 356.

**Problem:**
- The research says that plan detection is not verified for ElevenLabs, PixelLab and fal.
- Suno has no API.
- The brief's spike S4 was dropped.

**Suggestion:**
- Make spike S4 a prerequisite of the media milestone.
- When the plan cannot be detected, fall back to a plan the director states, shown as "Plan not verified".

### design-1-12. There is no quota or cost model

**Lines:** 56 to 61, 126 to 127, 349 to 352.

**Problem:** Every task gets a reviewer, and every chat message starts a producer session. Nothing estimates what this costs.

**Suggestion:** Estimate the sessions and the media cost for a jam-sized game against the plan windows. Use the result to set the default for Q2.

### design-1-13. CUJ 1 is tagged R1 but needs the R2 installer

**Lines:** 48, 140, 148.

**Suggestion:** Choose one:
- re-tag CUJ 1 as R2, and add an R1 variant that only detects the tools;
- move the installer into R1.

### structural-1-2. The M1 goals leave out the service and the art track

**Lines:** 7, 75 to 98, 217, 261.

**Suggestion:**
- Add M1 Goal 5 for the service and the protocol.
- Add M1 Goal 6 for the studio art.
- Rewrite line 7 to name both.

### structural-1-3. The diagram contradicts the media routing

**Lines:** 240 to 244, against lines 134 and 356.

**Problem:**
- The remote providers hang off the agents, not off the service.
- The repository box has no edges.
- The MCP shim never reaches the MCP endpoint.

**Suggestion:**
- Route media through the service, labelled "(Q12)".
- Add an edge from the shim to the MCP endpoint.
- Add edges from the service to the repository.

### structural-1-4. Goals 1, 5 and 7 have no CUJ

**Lines:** 56 to 73.

**Problem:** No journey covers sharing or exporting a game, the result of a second opinion, or recovery after a crash.

**Suggestion:** Add these 3 CUJs, or add a line under each goal that names its CUJ.

### structural-1-5. "v1" has three meanings

**Lines:** 109, 355, 428 to 440, against lines 80 and 225.

**Problem:** "v1" names a product release, the format version and the protocol version.

**Suggestion:** Use stage tags for releases. Write "format v1" and "protocol v1" for the other two.

### structural-1-7. The department lists disagree

**Lines:** 13 and 167, against lines 309 and 362.

**Problem:** The Overview names "music", and CUJ 3 has a "music department". The format uses `audio`.

**Suggestion:** List all 6 departments at line 13, and write "audio department" at line 167.

### structural-1-8 (also style-1-12). Some alternatives break the rules for alternatives

**Lines:** 105, 516, 532 to 542.

**Problem:**
- The reason for rejecting Y, "the best models perform best", is a tautology.
- The terms-of-service claims at lines 105 and 534 have no link.
- Alternatives E, O, U, V, W, X and Y have no pros and cons.

**Suggestion:**
- State Y as a trade-off.
- Link the terms of service.
- Give every alternative at least one con.

### style-1-1. The evidence has the wrong source and is overstated

**Lines:** 21 to 24.

**Problem:**
- The 11-point figure comes from GameDevBench, not from GameCraft-Bench.
- "Usually ... cannot be sold" goes beyond the data.

**Suggestion:** Name the source on each bullet. Drop "usually", "cannot be sold" and "only".

### style-1-2. Two thesis lines conflict

**Lines:** 26 and 39.

**Problem:**
- One line says that the model is not the gap.
- The other says that better models give better games, which nothing in the design can test.

**Suggestion:** Recast line 39 as "the process does not depend on one model".

### style-1-3 (also design-1-14). "The app" means both the GUI and the product

**Lines:** 15 and 17, against lines 210 and 256.

**Suggestion:**
- Use "Jam Goblin" for the product.
- Rewrite line 17 as "The service reads it ... the app shows it."

### style-1-6. The GPUI Kit claims in Alternative C go beyond the evidence

**Lines:** 399 to 400.

**Problem:**
- GPUI Kit 1.0 shipped 2 days before this design.
- It has no audio or video player.
- "2 months old" will go out of date.

**Suggestion:** Give release dates, and name the widgets that are missing.

### style-1-8. The licence rule as written cannot be checked by CI

**Lines:** 567 and 132.

**Problem:** GPL crates are acceptable in a GPL-3.0 app, so a rule that only "allows redistribution" is not a check that CI can run.

**Suggestion:**
- Require crates that are compatible with GPL-3.0-or-later.
- Deny AGPL and unknown licences in `cargo-deny`.
- Narrow Q10 to the AGPL question.

## Nit

- **structural-1-6:** promote Additional Resources and Future Improvements to `##` (lines 571 and 579). They sit under Non-Functional Requirements now.
- **structural-1-15 (also style-1-5):** line 309 mixes prose into the list of header fields. Put one field per line.
- **structural-1-9:** lines 72 and 80 merge into the bullet above them when rendered. Add a blank line before each.
- **structural-1-10:** the alternative letters are out of order (V, Z, AA, W). Move Z and AA into a "Studio art" group.
- **structural-1-11:** turn the bold pseudo-headings at lines 43, 54, 75, 102 and 114 into `###` headings.
- **structural-1-12:** both goal lists have a "Goal 4". Use G1 to G9, and M1-G1 to M1-G4.
- **structural-1-13:** make the cross-references at lines 210 and 350 into anchor links.
- **structural-1-14:** use one bullet marker and one CUJ layout everywhere.
- **structural-1-16:** give line 279 a bold lead-in. Move lines 347 and 348 out of the list of operations.
- **structural-1-17:** the diagram border at line 225 is one column off.
- **structural-1-18:** Q7 still lists audio as open, but line 367 settles it. Narrow Q7 to video.
- **structural-1-19:** add `kind` to the common fields (line 324). `role` has two meanings: rename one.
- **structural-1-20:** split `art-src/  audio-src/` into two lines of the tree (line 302).
- **design-1-15:**
  - Say which binary owns the keychain.
  - Say what happens on Linux with no Secret Service.
- **design-1-16:**
  - Say where the worktrees live.
  - They must be outside the watched root and outside `game/`.
- **design-1-17:** `ReadBlob` sends base64 inside JSON. Consider thumbnails or binary frames (line 278).
- **design-1-18:** give Goal 1 a pass threshold for each stage.
- **design-1-19:** give the reasons for the Licence and Visual direction rows (lines 213 to 215).
- **design-1-20:** say whether the 200 MB target covers the app alone, or the app plus the service (line 70).
- **design-1-21:** define sidecars for hand-made assets and fonts (line 314).
- **design-1-22:** state that the service detaches from the app's process group (line 265).
- **style-1-9:** "same code path" (line 376) is true only from the protocol onward.
- **style-1-10:** software rendering (line 378) is not the reason the images are not compared. State the real reason.
- **style-1-11:**
  - Give a memory figure for Electron (line 387).
  - Name what Iced and Dioxus Blitz lack (line 414).
- **style-1-13:** the "quality metric" point appears 3 times (lines 111, 542 and 583). Keep it once.
- **style-1-14:** drop "smooth" and "native-feeling" from Goal 8 (lines 68 and 72).
- **style-1-15:** drop "JSON costs a little speed" (line 267).
- **style-1-16:** give the basis for "under 1 MB per task" (line 559), or mark it as not measured yet.
- **style-1-17:** "blocked" has 3 meanings (lines 309, 313 and 365). Rename the review verdict.
- **style-1-18:** small wording fixes:
  - line 111: drop "Bevy-specific";
  - line 426: name UnityBench;
  - line 438: replace "vibe-coded";
  - lines 216 and 522: "removes redraw drift".

## Notes from the synthesizer

- **Whole-product architecture:** most of the new Major findings are here, in security, concurrency, recovery and updates.
- **M1-relevant:** these items are mostly structural:
  - structural-1-2;
  - structural-1-3;
  - style-1-3;
  - design-1-13.
- **If a Risks section is added** (structural-1-1), it can hold design-1-1, design-1-6 and design-1-7 as rows.
