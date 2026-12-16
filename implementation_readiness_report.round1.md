# Stage 9: Implementation Readiness Test (round 1)

* **Target:** `docs/designs/jam_goblin.md`, DetailedRange lines 587 to 1155 (the Milestone 1 plan)
* **Date:** 2026-12-16
* **Reviewers:**
  - egm-implementation-readiness (against `implementation-readiness-standard.md`);
  - egm-codebase-details (against `implementation-readiness-standard.md`);
  - egm-style (no standard).
* **Codebase note:** the repository has no code yet. The codebase reviewer checked the claims about libraries and tools against `research_findings.md`, `concepts_brief.md`, the template files and docs. It marks each claim **VERIFIED**, **UNVERIFIED** or **CONTRADICTED**.
* **Result: not ready.** 0 Blockers, 24 Majors and 11 Nits. These are all new. The known groups are confirmed below.

| Reviewer | Status | Raw findings |
|---|---|---|
| egm-implementation-readiness | completed | 14 Major, 7 Nit |
| egm-codebase-details | completed | 12 Major, 4 Nit |
| egm-style | completed | 17 Major, 10 Nit |

No reviewer needed a retry. The synthesizer checked each Major against the target lines. It also checked the cited contradictions against `research_findings.md`, `concepts_brief.md` and `template-assets.md`.

## Known groups confirmed (from `intermediate_zoom_out_report.md`)

- **A (replay and clock):** confirmed. The frozen clock is still at lines 863, 895 and 1070. Line 988 maps runs to only 4 character states.
- **B (screenshot wiring):**
  - The app connects to the fixed socket path (line 973), but the screenshot runner uses a temporary socket (line 1070).
  - The screen list (line 1073) reaches only sidebar screens.
  - No `just` recipe builds `jamgoblind --features fixtures` or `jamgoblin --features driver`.
- **C (M1 scope):** confirmed at lines 923, 929, 852 and 1020.
- **H (format precision):** confirmed. Lines 632 and 827 use `toml` only.
- **I (editorial):** confirmed. "Secret removal" is still at line 1133.
- **NF8 (real `--version` lookup):** if it is adopted, it also fixes readiness-1-4 and part of readiness-1-10.

## Major

1. **readiness-1-1 (lines 687, 794, 833, 838). The `expect.toml` schema is not defined.**
   - **Problem:**
     - The plan does not say whether `line` and `problem` are compared.
     - `CheckFailure.file: PathBuf` will differ on Windows.
   - **Fix:**
     - Define the schema, for example `[[check]] file = "rel/path"` and `line = 3`.
     - Paths are relative to the project root and use `/` on every OS.

2. **readiness-1-2 (lines 774, 777, 807). Some types are undefined.**
   - **Problem:**
     - The undefined types are the item types in `ProjectSnapshot`, `AssetEntry`, `RelPath` and `Decimal-as-string`.
     - A `Vec<Task>` cannot hold a task whose header is broken.
   - **Fix:**
     - Define `TaskEntry { path, parsed: Result<Task, CheckFailure> }`, and the same for the other items.
     - Define `AssetEntry`.
     - Give the full `badge()` table.

3. **readiness-1-3 (lines 778, 800, 817). "Media file" is undefined.**
   - **Problem:** a file such as `x.json` could be a sidecar or a media file.
   - **Fix:**
     - List the media file extensions.
     - A sidecar is only `<media file>.json`.

4. **readiness-1-4 (lines 896, 943, 1133). `cargo test --workspace` does not turn on the `fixtures` feature, but the service tests need it.**
   - **Fix:**
     - Name the mechanism, for example `required-features` plus a `just test` recipe that passes the feature.
     - `just check` uses that recipe.
   - **Note:** NF8 removes this problem.

5. **codebase-1-6 + readiness-1-5 (lines 630 to 638). The dependency list is incomplete.**
   - **Missing features:** tokio `signal` (needed at line 897), and the tokio feature of `interprocess`.
   - **Missing crates:**
     - base64;
     - an argument parser;
     - a per-user folders crate;
     - a log writer;
     - a notify debouncer;
     - an asset embedder for `with_assets`;
     - `tempfile`;
     - the hash crate for `ProjectId`.
   - **Also missing:**
     - the per-user log folder is not defined;
     - the plan does not say how tokio runs next to GPUI's own executor.
   - **Fix:**
     - Name each crate.
     - Pin the major versions, because rodio, notify and interprocess have changed their APIs.

6. **codebase-1-5 (lines 639, 875, 906). The workspace lints block the plan.**
   - **Problem:**
     - `unsafe_code = "forbid"` blocks the Win32 calls for the user SID and the pipe security descriptor.
     - Each crate needs `[lints] workspace = true`.
     - Pedantic needs `priority = -1`.
     - With `-D warnings`, pedantic lints become errors.
   - **Fix:** name the crate that holds the unsafe code, or name a safe `interprocess` API that does this (UNVERIFIED).

7. **codebase-1-3 + readiness-1-6 + codebase-1-2 (lines 644, 707 to 715, 834). The CI setup is incomplete.**
   - **Problem:**
     - No CI job runs coverage.
     - `llvm-tools-preview` is not in the toolchain components.
     - Nothing installs `just`, `cargo-deny`, `cargo-llvm-cov`, xvfb or Mesa.
     - Line 713 says WGPU, but line 714 assumes Direct3D 11.
     - No environment variable forces lavapipe or WARP.
   - **Fix:**
     - Add a coverage job: `cargo llvm-cov --fail-under-lines 85 -p jg-domain -p jg-store`.
     - Add explicit install steps.
     - State GPUI's graphics backend on each OS.
   - **Note:** the xvfb, lavapipe and WARP claims are UNVERIFIED.

8. **codebase-1-1 (lines 631, 962 to 965, 1028, 1058). The GPUI and GPUI Kit claims are not verified.**
   - **Contradicted:** the plan says "gpui-kit =1.0.0 pins gpui 0.3.0". `concepts_brief.md` line 65 says GPUI is pinned to a Zed git commit.
   - **Verified:** `research_findings.md` line 123 verifies only the driver, the virtual list and Markdown.
   - **Unverified:**
     - `application().with_assets`, `init` and `open_window`;
     - the debug-only `driver` feature;
     - streaming Markdown;
     - the theme system;
     - headless test windows.
   - **Fix:** copy the exact signatures and feature names from the docs into the plan.

9. **codebase-1-4 (lines 695 and 696). The `deny.toml` licence list is not valid.**
   - **Problem:**
     - "BSD-2/3" and "LGPL" are not SPDX ids.
     - cargo-deny v2 has only an allow list.
     - `notify` is CC0-1.0, which is not on the list, so `just check` may fail.
     - These points are UNVERIFIED.
   - **Fix:**
     - Use exact SPDX ids.
     - Build the list from `cargo deny list` in step 1.

10. **readiness-1-7 + style-1-6 (lines 988, 1010, 1011). The studio rules have gaps.**
    - Group A adds a table from run state to character loop, but two rules stay open:
      - which run a department shows when it has several;
      - whether the producer is one of the 6 spots or a 7th character.
    - **Fix:** state both rules.

11. **readiness-1-8 (lines 842, 1028). The fixture contents are not specified.**
    - **Problem:**
      - `studio-busy` has no event sequence, no run ids and no timing.
      - No fixture has a chat log, so `chat.rs` has nothing to show.
    - **Fix:** give a file list for each fixture, and name a generator for the logs.

12. **readiness-1-9 (lines 1016, 1034). Three behaviours are not defined.**
    - **Missing rules:**
      - where "reduce motion" comes from (the OS or an app setting);
      - when the first-run screen shows;
      - what "Make a new game" does in M1.
    - **Fix:** state each rule.

13. **readiness-1-10 (lines 851, 1033). `RuntimeStatus` behaviour without `fixture.toml` is not defined.**
    - **Problem:**
      - The plan does not say what the service reports when there is no `fixture.toml`, or how it finds "Installed 2.x".
      - A `claude --version` probe conflicts with the "no external effects" rule at line 589.

14. **readiness-1-11 (lines 915, 974 to 977). Error behaviour is not defined.**
    - **Missing cases:**
      - the service dies while the app is open;
      - a broadcast receiver gets `Lagged`.

15. **readiness-1-12 (lines 819 to 821). The store functions cannot report errors.**
    - **Problem:**
      - `read_lines`, `append` and `read_chunk` return no `Result`.
      - `max: u64` here does not match `max: u32` at line 864.
    - **Fix:** add a `StoreError`, and return `Result`.

16. **readiness-1-13 + codebase-1-11 + style-1-11 (lines 595, 1052, 1054, 1095). The placeholders and the provenance are not covered.**
    - **Problem:**
      - No step or tool makes the placeholder silhouettes.
      - Their sidecars are not described.
      - `provenance.toml` is a third provenance format, and it breaks the rule "every media file has `<file>.json`".
    - **Fix:**
      - Add `tools/art/placeholder.py`.
      - Use a `Sidecar` for each GLB or FBX file.

17. **readiness-1-14 (lines 602, 617). Two steps are too large.**
    - **Problem:**
      - Step 4 covers the client, the models and 9 views.
      - Step 6d covers 288 frames.
    - **Fix:**
      - Split step 4 into one sub-step per view, each with its own `ui.rs` case.
      - Split step 6d by character.

18. **codebase-1-7 (lines 599, 1042). The no-audio-device test depends on the runner.**
    - **Problem:**
      - Some CI runners may have an audio device.
      - No target file holds the test.
    - **Fix:**
      - Add a test seam, for example `JAMGOBLIN_AUDIO=none`.
      - Name the test file.

19. **codebase-1-8 + style-1-3 (lines 610, 1105, 1121). The pilot citation is wrong.**
    - **Contradicted:** "research_findings.md section 9" has no pilot. The 3 characters come from the edit-model pilot in section 8 (line 208). Its metrics and its $15 cap do not apply here.
    - **Other problems:**
      - The 6c pilot has no budget cap.
      - Line 1128 moves the file, so these citations will break.
    - **Fix:**
      - Define the pilot in this design.
      - Set a budget cap.
      - Cite the new path.

20. **codebase-1-9 (lines 1090, 1096). The base clip may have no source.**
    - **Unverified:** that Hyper3D Rigging returns preset clips. `research_findings.md` line 218 credits presets only to Tripo v1.0 and HY-Motion.
    - **Problem:** if Hyper3D returns no presets, the characters it rigs have no base clip.
    - **Fix:** name the clip source for each rigger.

21. **codebase-1-10 + style-1-5 (lines 1016, 1099, 1109). The loop-closure rule is wrong.**
    - **Problem:**
      - If the last rendered frame equals frame 0, the loop shows that pose twice.
      - The seam metric is then always 0.
      - Line 1016 says "frame 1", but other lines count from 0.
    - **Fix:**
      - Render N distinct frames, so that the frame after the last one (which is not rendered) equals frame 0.
      - Measure the motion from the last frame to frame 0.
      - Write "frame 0 (`00.png`)".

22. **codebase-1-12 (lines 1084, 1094, 1114). The reuse of the template's tools is not specified.**
    - **Problem:**
      - The plan does not say which `tools/` files of the template it copies, drops or adds.
      - **Contradicted:** "`review.py` writes the verdict to a JSON file". The template uses a "Copy verdicts" button (`template-assets.md` line 97).
      - No `tools/art` script has a defined command line.
      - There is no `.env.example`.
      - There is no path to the template.

23. **style-1-1 (line 618). A heading renders inside step 6d.**
    - **Problem:** `**Both tracks**` has no blank line before it, so step 7 renders inside step 6d.
    - **Fix:** add a blank line.

24. **style-1-2/4/7/8/9 (lines 595, 620, 687, 913, 922 to 923, 1051). One name is used for two things, or two names for one thing.**
    - **Cases:**
      - the studio path appears in 3 forms;
      - "loop" and "state" mean the same thing;
      - "task" means both a tokio task and a domain task;
      - `OpenProject` is both a command and a struct;
      - "the domain loader" means `jg_store::load_project`.
    - **Fix:** use one name for each thing. For example, rename the struct to `LoadedProject`.

## Nit

- **Values that need a number or a name (style-1-12/13/14/22, readiness nits):**
  - the pixel tolerance (line 1074);
  - the environment variable for the drain time (line 956);
  - the retry interval (line 974);
  - the path of the verdict JSON (line 1114);
  - "the right entity" (line 977);
  - "the disabled buttons are disabled" (line 1063);
  - pass and fail numbers for performance (lines 1144 to 1148);
  - the format of the theme tokens (line 1122);
  - a done-check for step 6a (line 608).
- **style-1-16 (line 599, and 8 other lines).** Passive voice hides who acts. For line 599, write: "The implementer tells the owner before step 2."
- **style-1-17 + codebase-1-14 (line 705).** The `*` pattern matches every file. Write one line per file type, for example `*.md text eol=lf`.
- **codebase-1-13 + style-1-19 (line 1121).** "The template's 14-day rule" is UNVERIFIED. The template says "M2 starts with a new investigation". Present 14 days as this plan's own rule.
- **readiness nit (line 962).** The `jg-app` dependency list is incomplete. `ui.rs` needs `jg-store` as a dev-dependency, but `AGENTS.md` (line 670) says only `jg-service` depends on it. State this exception.
- **readiness nit (lines 898, 907).** The plan does not say how the service tells a live socket from a stale one.
- **style-1-23 (lines 967, 1144).** Write "Product Goal 8".
- **style-1-24 (line 776).** Write `Badge::Unknown`.
- **style-1-25 (line 1020).** Write "0.5625 MiB per frame".
- **codebase-1-15 (line 677).** Give the exact content of `CLAUDE.md`.
- **codebase-1-16 (line 1122).** Reuse the template's "style" fresh read before step 6d.
