# Stage 6: Comprehension Test

* **Target:** `docs/designs/jam_goblin.md` (FeatureRange 1 to 586, DetailedRange 587 to 1155)
* **Date:** 2026-12-16
* **Reviewer:** egm-comprehension. It read the document alone, with no other files, in REVIEW mode.
* **Result:** no Blocker, because the reviewer could paraphrase both ranges. 22 Major findings and 19 Nits.

## What this proposes

**FeatureRange (lines 1 to 586).**

Jam Goblin is a free, open-source desktop app, licensed GPL-3.0-or-later and written in Rust with GPUI and GPUI Kit. A person who cannot code acts as the "director" of an AI game studio. Agents run the departments (art, audio, story, code, qa, plus a producer) and build a Godot game. The director only answers questions about taste, scope, money and shipping, through a "needs you" queue.

Agents run through the vendors' own unmodified CLIs (Claude Code, Codex), so the app never handles logins. Media comes from MCP providers. Every asset carries a usage-rights record, which blocks a commercial export when needed.

The architecture is a GPUI app that talks over a local socket to a background service, `jamgoblind`. The protocol is versioned, and the service is the only process that writes files. The game's git repository is the single source of truth:
- Markdown files with TOML headers for tasks, decisions and reviews;
- JSON sidecars for assets;
- JSONL run logs on an orphan branch.

Delivery runs in stages R1 to R4. Milestone 1 (M1) is a slice with no agents and no network:
- the domain format;
- a read-only service with replay;
- every UI screen, running on hand-made fixture repositories;
- a screenshot loop on 3 operating systems.

**DetailedRange (lines 587 to 1155).**

M1 runs as two parallel tracks.

The **code track** builds a Cargo workspace of six crates:
- `jg-domain`: pure types, parsers and rules;
- `jg-store`: loading from the filesystem;
- `jg-protocol`: length-prefixed JSON frames, commands, push events and socket paths;
- `jg-service`: socket, sessions, project lock, file watcher and replay clock;
- `jg-app`: service client, models, studio, views and audio;
- `jg-shots`: a screenshot runner driven through `gpui_kit::driver`.

The code track also adds:
- 8 fixture repositories;
- CI on macOS, Windows and Linux;
- `just` commands;
- a `cargo-deny` licence check;
- a coverage target of at least 85% for the domain and store crates.

The **art track** uses Python and Blender scripts in `tools/art/` to produce 6 animated studio characters:
- the pipeline: a key image, an image-to-3D mesh, a rig, animation loops and a stylised render;
- the steps: a model re-check, a style choice, a pilot and full production, with the owner approving each step.

Placeholder sprites stand in until the final art lands as a data-only change. M1 closes when the owner has approved both tracks.

## How the existing system works, per this document

No Jam Goblin code exists yet.

Today the steering process lives in the owner's Bevy template. It is a repository of text rules for one coding agent: gates, one task per commit, independent second readers, an asset ledger and review pages. It is used from a terminal, which a person who cannot code cannot do.

General agent GUIs (T3 Code, pixel-agents) show what agents are doing, but they know nothing about games.

The current repository holds only planning files (a brief and research findings), which item 46 moves into `docs/`.

## Findings

### Major

1. **Streamed chat cannot be replayed from logs that hold no stream pieces.** Lines 89, 329, 376, 987, 1028.
   - `text_delta` is "never written to a log", and each turn is stored as one `message`.
   - Yet M1 promises "the producer chat (streamed from a recorded event log)", and replay is said to show "streaming chat".
   - Replay reads logs, so it can only send whole `message` lines.
   - **Suggestion:** say whether replay splits each `message` into synthetic `text_delta` events (and at what pace), or whether M1 chat shows whole messages appearing.

2. **`OpenProject` never returns the `ProjectId` that `Subscribe` needs.** Lines 860 to 867, 922.
   - `ReplyBody` is only `Done`, `LogLines` or `BlobChunk`.
   - `ProjectId` is a hash that the service computes.
   - **Suggestion:** add `ReplyBody::Opened { project: ProjectId }`, or define the hash in `jg-protocol` so that both sides can compute it.

3. **How the app opens a fixture, and which service socket it uses, is not described.** Lines 683, 895, 973, 1070 to 1072.
   - `GPUI_KIT_DRIVER=socket:<path>` is the driver's control socket, not the service socket.
   - The app only connects to the default `service_socket(PROTOCOL_VERSION)`.
   - "Open the fixture" has no mechanism. `just dev` has the same gap.
   - **Suggestion:** add an app argument or environment variable for the service socket and for a project path, and name it in items 32, 33 and 42.

4. **The `Replay` command and the `--replay` and `--freeze-at` flags overlap.** Lines 376, 863, 895, 937 to 940, 1070.
   - It is not stated which wins, whether the app ever sends `Replay`, or whether replay applies to every project or only to fixtures.
   - **Suggestion:** name the single owner of the replay clock in M1, and say what the other mechanism is for.

5. **The screenshot runner cannot reach every screen through the sidebar.** Lines 98, 1026, 1034, 1073.
   - The sidebar has no entry for the producer chat, the department views or the first-run screen.
   - **Suggestion:** list the fixed screen list, and say how each screen is reached (sidebar label, studio spot or driver command).

6. **The snapshot and replay can disagree about run state.** Lines 808, 817, 930, 938 to 941, 988.
   - `load_project` summarises the complete logs, but replay streams the same runs as if they were live.
   - **Suggestion:** say which source drives the character and department state during replay, and whether the service hides or truncates the summaries in replay mode.

7. **The replay time base is undefined.** Lines 376 to 377, 938 to 939, 951, 1070.
   - The zero point is not given.
   - The loop behaviour across logs of different lengths is not stated.
   - **Suggestion:** define t = 0 (for example, the earliest `ts` across all logs of the project), and say how looping works.

8. **Event states have no complete mapping to character states.** Lines 334, 362, 988.
   - `paused` and `failed` have no character state, but the `rate-limited` fixture must show "Paused until 14:00".
   - **Suggestion:** add a table from event state to character state and status-line text.

9. **The sprite memory budget conflicts with decoding the next loop early.** Lines 560, 1019 to 1020.
   - The current loops take 41 MiB, but with all 6 next loops decoded the worst case is about 81 MiB, which is above the 64 MiB budget.
   - **Suggestion:** say whether the worst case includes the next loops, and either change the budget or limit how many characters can decode their next loop at once.

10. **Byte-exact round trips need a canonical form or a writer that keeps the format.** Lines 80, 632, 723, 731, 827.
    - The `toml` crate with serde writes the file again from scratch. It does not keep the key order, the spacing or the comments.
    - **Suggestion:** define the canonical layout that fixtures must follow, or name an approach that keeps the format (edit the header in place).

11. **Task and decision ids are ambiguous.** Lines 290 to 294, 309, 746, 796 to 797.
    - `ItemRef` and its text form are not defined.
    - It is not stated whether tasks and decisions share one id sequence.
    - **Suggestion:** define the TOML form of `ItemRef` (for example `"task:0005"`), and say whether the ids are shared.

12. **Task status, "ready" and "blocked" are inconsistent.** Lines 162, 309, 320, 366, 798.
    - "Ready" is not a status.
    - `blocked` is both stored and derived.
    - **Suggestion:** say whether `blocked` is written to the header or derived from the dependencies, and replace "ready" with a defined state.

13. **`parse_line` has a contradictory contract.** Line 786.
    - It cannot fail, yet invalid JSON "becomes a check failure with the line number".
    - Missing required fields are not covered.
    - **Suggestion:** use `parse_line(n, &str) -> Result<EventLine, CheckFailure>`, and say what happens when a required field is missing.

14. **The relation between the chat log and runs is unclear.** Lines 299 to 300, 349, 809.
    - **Suggestion:**
      - Say whether producer sessions also get files in `runs/`.
      - Say whether one chat file mixes many run ids.
      - Say how `LogRef::Chat(Date)` relates to `RunSummary`.

15. **The app's own art has two provenance formats, and neither fits `Sidecar`.** Lines 774, 1052, 1095.
    - `provenance.toml` is not defined.
    - `Sidecar` has one `model` field, but the studio art lists several models.
    - `art-src/studio/` is never listed as a created path.
    - **Suggestion:** define `provenance.toml`, map it into the sidecar, and either extend `Sidecar` or drop the "same format" claim.

16. **"Milestone" means two different things.** Lines 7, 80, 309, 313, 319, 1147.
    - It names Jam Goblin's own development milestones, and also the milestones of the director's game.
    - No list of Jam Goblin milestones exists, so the items deferred to unnamed milestones cannot be placed.
    - **Suggestion:** add an ordered list of the R1 milestones, and use a different word for the milestones of the director's game.

17. **"The template" refers to more than one thing.** Lines 32, 124, 151, 312, 520, 654, 1084, 1121.
    - It means both the owner's Bevy template and the Jam Goblin Godot template.
    - The "seeded replay check" is not described.
    - **Suggestion:** always qualify which template, and add one sentence on what the check does.

18. **Some steps depend on content that is only in external files.** Lines 6, 43, 371, 573 to 575, 610, 1105.
    - "Follow `research_findings.md` section 9", and "words from the brief".
    - The template and the GPUI Kit docs are not linked.
    - **Suggestion:** state that the inline lists are complete, or copy in the missing pilot steps. Add the URLs.

19. **Undefined items in an open question.** Line 132.
    - The `saas-animation` skill and `godot-mcp` appear only in Q10.
    - **Suggestion:** add one line each on what it is and where it is used.

20. **The baseline update procedure cannot be followed.** Lines 686, 1080, 1142, 1144.
    - `shots-accept` copies local images, but the baseline is said to be made by CI.
    - **Suggestion:** give the exact steps, and name the reference machine.

21. **The verification plan lists a test that M1 does not build.**
    - Line 1133 lists "secret removal", which is deferred to a later milestone (lines 637 and 339).
    - **Suggestion:** remove it from the M1 verification.

22. **`RuntimeStatus` outside fixture mode is not specified.** Lines 851, 871, 896, 1033.
    - **Suggestion:**
      - Say whether the normal M1 service detects Claude Code.
      - Say when the push is sent.
      - Say where "Installed 2.x" comes from.

### Nit

23. **Process words are not defined.** Lines 217, 472, 496, 573, 1128.
    - "Stage 5 review", "D1", "Goldfish review" and "finalization step" are never explained.
24. **Missing Q4.** Lines 126 to 127.
    - Say that Q4 was resolved, and how.
25. **Badge mapping.** Lines 64, 170 to 171, 776.
    - Give the full mapping from `commercial` and `stamped_by` to the badge.
    - Give the UI text for Unknown.
26. **Reviews and tasks.** Lines 313, 767 to 768.
    - Say under which task a pitch, milestone or style review is filed.
27. **"Drain" has two meanings.** Lines 270 and 899.
    - Use a separate word for each meaning.
28. **Step 6b depends on a choice made in step 6c.** Lines 609 and 612.
    - Name the image-to-3D model that step 6b uses.
29. **The `new-project` fixture.** Line 840.
    - It is described as "`jamgoblin.toml` only", but it also holds a decision. Reword it.
30. **Short asset paths.** Lines 595, 620 and 684.
    - Use the full path, `crates/jg-app/assets/studio/`.
31. **Frame numbering.** Line 1016.
    - The text says "frame 1", but frames are numbered from 0.
32. **One name for two types.** Lines 863 and 870.
    - `ReplayClock` is both a command field type and a push event. Rename one.
33. **Fixtures and git.** Lines 319, 836 to 838.
    - Say whether the fixtures are plain folders or nested git repositories.
    - Say that they must not ignore `.jamgoblin/runs/`.
34. **The `jg-store` dependency rule.** Lines 253, 816, 1060.
    - Allow tests to depend on it.
    - Soften the "compile-time rule" claim, or add a lint.
35. **Undefined small types.** Lines 774, 777, 778, 800.
    - `Decimal-as-string`, `AssetEntry` and `RelPath` are not defined.
    - The file extensions that count as media are not listed.
36. **`.gitattributes` wording.** Line 705.
    - Give the literal lines.
37. **Terms that are not explained:**
    - "restore point" (line 554);
    - "per-user log folder" (line 897);
    - the source of "reduce motion" (line 1016);
    - "Blender Lab MCP" against "Blender MCP" (lines 1104, 15 and 554);
    - how a static HTML page writes a JSON verdict (line 1114).
38. **References with no link:**
    - GameCraft-Bench (lines 22 to 24);
    - ACP (lines 237 and 347);
    - T3 Code and pixel-agents (line 32).
39. **The crate table.** Lines 248 to 261.
    - `jg-shots` is missing from it.
40. **"Owner" and "author".** Lines 32 and 43.
    - Say whether they are the same person.
41. **Version numbering.** Line 856.
    - The protocol starts at v1, but the format starts at v0. Explain why.
