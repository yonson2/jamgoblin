# Jam Goblin: Implementation Plan for the New Screens

* **Author:** Peter
* **Date:** 2026-12-24
* **Status:** Approved by the owner on 2026-12-24. All 8 steps are done, but the stage has no wide games and no keys yet: the template has neither. The owner likes the screens (review point 1). Review point 2 is open: the owner makes a game from one idea.
* **Design:** [jam_goblin.md](jam_goblin.md). This plan replaces its 3D studio and its seven screens.
* **Comes before:** steps 8 (the owner's review) and 10 (acceptance) of the [M2 plan](m2_plan.md). The owner does both on the new screens.
* **Look:** 15 screens, approved by the owner on 2026-12-24. The crew is in [art-src/brand/crew](../../art-src/brand/crew/NOTES.md).

## What this plan delivers

**Result:** the game is the studio. The director plays the game inside the app, stops it, points at a thing and says what to change. A goblin works on that thing. When the new version is ready, the director sees before and now, and keeps it or goes back.

Three places replace seven:

| Place | What it holds | Replaces |
|---|---|---|
| **Play** | The running game, the notes with Pec, the versions as jars | Studio, Chat, Tasks, Needs you, Departments |
| **Parts** | Pictures, sounds and words of the game, with a mark for usage rights | Assets, Usage rights |
| **Settings** | The agent tool, the build tools, light, sound, movement | Settings |

The home screen is a shelf: one jar for each game, and an empty jar for a new one.

**Not in this plan:** reviewers, desktop and phone export (M3), paid media and budgets (M4), more than one worker in one game (R4).

**Words used in this plan:**
- The **stage** is the part of the Play screen that shows the running game.
- A **step** is one update of the game, 1/60 of a second.
- A **run** in this plan is a run of an agent, as in the design. What the director plays is a **take**: a seed, plus every touch with its step number.
- A **version** is one change of the game that is on `main`.
- A **thing** is an entity of the game with a name that the director can read, for example "Knight".

## What the test showed

A test on 2026-12-23 ran the template game with no window and showed it in a GPUI window (Mac M1 Pro, on battery, Low Power Mode, debug build).

| Question | Result |
|---|---|
| Time for one step and its picture, 780 x 1688 | median 5.5 ms, p95 9.3 ms |
| The same, 1920 x 1080 | median 7.6 ms, p95 10.1 ms |
| Time to the first picture | 0.15 to 0.3 s (2 s at the first start) |
| Two takes with the same touches | the same end state |
| Pictures in the GPUI window | 30 each second, none late |
| Touch to picture | 33 ms, also with two games side by side |

**Step 1, 2026-12-24** (template game, 390 x 844, debug build, Low Power Mode, in the sandbox):

| Question | Result |
|---|---|
| The same take, one time with every picture and one time with none | the same state and the same last picture |
| One step with its picture | 2.5 ms |
| 60 seconds of touches again, with no pictures | 2.5 to 3.7 s |
| Size of a kept program | 151 MB |
| Sound in the sandbox | macOS opens the sound device. Linux: not yet, the sandbox hides it. |

**The window, 2026-12-25** (the owner's first game, 780 x 1688, release build, M1 Pro, 120 Hz screen, on the charger, no Low Power Mode, a finger from side to side for two minutes):

| Question | Result |
|---|---|
| Pictures while the window is active | 60.0 each second for 119 s |
| Pictures that missed their place | 5 of 7163 (0.07%), the longest gap 41 ms |
| Pictures one screen frame (8 ms) late | 353 of 7163 (4.9%). The next one makes up for it. |
| Touch to picture, up to the drawing in the app | median 17 ms, the slowest 33 ms |
| The game makes a picture | median 8 ms |
| Processor power | app 0.3 W, game 0.3 W, together about 60% of one core. The graphics card is not in it. |
| Memory after two minutes | app 194 MB, game 186 MB |

GPUI draws an inactive window at 30 frames each second, and also every window in Low Power Mode (`WindowOptions::inactive_frame_interval`, `low_power_frame_interval`). That is the 30 of the first measurement. We keep it: it saves power, and the game keeps its speed.

**Not measured:** Windows, Linux, the power of the graphics card, and the time from the drawing to the light of the screen.

## Decisions taken in this plan

| Topic | Decision |
|---|---|
| Who runs the game | The app, not the service. Pictures are about 5 MB each, too big for the JSON protocol. The service builds and keeps the program, and tells the app where it is. When the app stops, the game stops. |
| Sandbox | The game runs in the run sandbox with no network, no access to the secret paths, and one writable temporary folder. Windows has no sandbox until R3 (design, accepted risk). |
| Downloaded games | Opening a project never starts its program. Only a click on Play does (design rule: a build or a start runs the project's own code). |
| Channel | The game reads commands on stdin and writes pictures on stdout. Its log goes to stderr. The reader looks for the mark `JGF1` before each picture, so a stray `println!` in a game does no harm. This needs no new dependency in the template and works on the three systems. |
| Lockstep | The app asks for each step. When the app does not ask, the game does not move. So pause costs no power, and a take always ends in the same state. |
| Program for the stage | The check of a task already builds `--features dev_tools` for this computer. The service copies that program and its assets to `<data>/plays/<project id>/<game tree>/` after the check. There is no extra build. It keeps the programs of the last 5 versions. An older one is built again on request. |
| Web build | It stays, for "Share" and for "Play in the browser". The stage does not wait for it. |
| Versions | Work lands on `main` after its check, as today, so the next task can start. Each landing that changed the game writes `.jamgoblin/versions/<number>.toml`: name, task, run, game tree, and `new`, `kept` or `left`. |
| Go back | The service puts the files in `game/` back to the chosen version, in a new commit on `main`. No history is lost, and the director can go forward again. While a worker runs, its branch merges the new `main` as today. |
| Notes | A note holds the text, the thing, the point, the step, the version, the picture and the take. The message in the chat log holds the text, the thing, the point, the step and the version. `.jamgoblin/chat/notes/<id>/` holds `picture.png` and `take.json`. Only the log goes to the `jamgoblin/runs` branch: the pictures would make each clone large. Pec and the worker read the picture. |
| Names of things | The template and the process pack ask for a readable `Name` on each thing that the player sees. The check fails when a visible sprite in the `replay` scene has none. |
| Goblin in the game | A task has an optional `thing`. The goblin of its department stands at that thing. While the game plays, or when the thing is not in the picture, the goblin stands at the edge of the phone: in play it would hide the game. |
| One idea, one game | Pec never offers other games (owner, 2026-12-24). It says back the one game that it understood, and the director corrects it in words. Questions about a detail can have choices to try. Pec asks one at a time, and only when the idea does not answer it. |
| Choices to try | One build holds all the choices. The app starts it with `GAME_CHOICE=<name>`. After the answer, a task removes the other choices from the code. |
| Going back in a take | The app keeps a small picture of every sixth step for the bar. "Play on" from there starts a new game process and plays the touches again without pictures. |
| If the stage fails | The Play screen says why in plain words and shows "Play in the browser". The notes still work. |
| Crew | Still ink pictures. GPUI moves them: a hammer beat, a hop, a breath. No clips and no video decoder. With "Less movement" they stand still. |

## Order of work

Each step ends with `just check`, commits on `main` and a green CI. Each step that changes a screen takes `just shots` before and after. The old screens stay until step 8, so the app always works.

1. **The stage without a screen** (files 1 to 5). Live mode in the template, the crate `jg-stage`, the kept programs. Tests run headless and muted on the three systems. Measure: the size of a kept program, the time to play 60 seconds of touches again, sound in the sandbox.
2. **The look** (files 6 to 8). Colours, fonts, buttons, jars, the apron, name tags, notes, and the crew as app pictures.
3. **The Play screen** (files 9 to 11). The game on the stage, play and pause, the jars, the notes with Pec from today's chat. **Review point 1:** the owner plays the template game in the app. One test opens a visible window (60 pictures each second, power use). It needs the owner's OK first.
4. **One idea, one game** (files 12 to 15). The shelf, the idea, "Is this your game?", the first minutes. **Review point 2:** the owner makes a game from one idea.
5. **Stop and point** (files 16 to 19). Things by name, the note on the picture, the goblin at the thing.
6. **Before and now** (files 20 to 22). The two versions with the same touches, "Keep it", "Go back", "While you were away".
7. **The rest of the screens** (files 23 to 25). Choices to try, Parts, Settings, and every state: asks, stuck, asleep at a limit, a game that does not start.
8. **Remove the clay studio** (file 26). Then the owner does the step 8 review and the acceptance of M2.

## Target files

### The stage without a screen (step 1)

1. **`templates/bevy-2d/game/src/live.rs` (create), `lib.rs`, `dev_tools.rs`, `audio.rs`, `save.rs` (modify).** `GAME_LIVE=<w>x<h>` starts the game with no window and with its own loop. Commands, one on each line: `d|m|u <x> <y>` (touch), `s` (one step with a picture), `f <n>` (n steps with no picture), `play` (go to the game itself), `sound on|off`, `pause`, `state`. The answer to `s` holds the step, the size, the things with their boxes, and the pixels. The save file is in the temporary folder. Only in `dev_tools`, never in a release build.
2. **`crates/jg-stage` (create).** A library with no GPUI. It starts a game in the sandbox, sends steps and touches, reads pictures on a thread, records the take and plays a take. A test program in the crate speaks the same protocol with stored pictures. The UI tests and the fixtures use it, so they need no Rust toolchain and no GPU.
3. **`crates/jg-sandbox` (modify).** `SandboxSpec` gets `allow_network`. The probe test gets a network probe.
4. **`crates/jg-service/src/plays.rs` (create), `worker.rs`, `builds.rs` (modify).** Copies the program after the check and removes old ones. Builds the first program of a new game. Protocol: `Play { project }` (step 6 adds the version), and the push `PlayBuild` with `Building`, `Ready { program, denied, run }` or `Failed { reason }`.
5. **`.github/workflows/template.yml` (modify).** Plays the same take two times on macOS, Linux and Windows and compares the state.

### The look (step 2)

6. **`docs/art/style.md`, `docs/brand/palette.md`, `palette.json`, `crates/jg-app/src/theme.rs` (modify).** Rose wall by day, plum wall by night. Jam is the director. Mint is the goblins. Every text pair keeps a contrast of 4.5 or more. Fonts: Bagel Fat One for names and titles, Figtree for all other text, both with their OFL licence files.
7. **`crates/jg-app/src/views/kit/` (create).** `button`, `jar`, `apron`, `tag`, `note`, `shelf`: small elements with no state of the project.
8. **`tools/art/crew.py` (create), `crates/jg-app/assets/crew/` (create).** Cuts the sheets into one picture for each pose, with and without the cream edge, and writes the sidecars.

### The Play screen (step 3)

9. **`crates/jg-app/src/models/stage.rs` (create).** Holds the game process, the take, the pictures for the bar and the current version. It pauses when the window is hidden.
10. **`crates/jg-app/src/views/play.rs` and `views/stage.rs` (create).** Wide games fill the stage. Upright games stand in a phone frame with "From the start", "Show touches" and "Small phone". Keys and mouse go to the game only when the stage has the focus.
11. **`crates/jg-app/src/views/notes.rs` (create from `chat.rs`).** The streamed answer, a line that shows that Pec works, and the open asks. It scrolls to the start of a long answer.

### One idea, one game (step 4)

12. **`crates/jg-domain/src/card.rs` (create).** `.jamgoblin/game-card.toml`: the name, "You are", "You do", "You win", "It feels", "You play it", and up to five colours for the jar.
13. **`crates/jg-service/src/new_game.rs`, `producer.rs`, `tools.rs` (modify).** `StartIdea { idea }` makes a draft in `<data>/drafts/` and starts Pec. The new producer tool `describe_game` writes the card. `ChangeCard` changes one line without an agent. `MakeGame { draft, parent }` makes the game folder from the template, with its name from the card, and moves the talk there. An idea that the director leaves makes no folder.
14. **`templates/process/roles/producer.md`, `starter/`, `rules/director.md` (modify).** One idea gives one game. Remove the second option in "say the game back". The first task is the thing that the player does, in simple shapes. The game plan page is part of that task.
15. **`crates/jg-app/src/views/shelf.rs` and `views/new_game.rs` (create).** The first minutes show the goblins at an empty stage, the list of what comes, and each picture that a check makes.

### Stop and point (step 5)

16. **`crates/jg-protocol/src/lib.rs`, `crates/jg-domain/src/event.rs` (modify).** `SendChat` gets an optional note. The app sends the picture and the take with it.
17. **`crates/jg-service/src/notes.rs` (create), `producer.rs`, `worker.rs` (modify).** Saves the note, gives it to Pec, and gives it to the worker of the task.
18. **`crates/jg-domain/src/task.rs`, `crates/jg-service/src/tools.rs` (modify).** The optional `thing` of a task. A worker can change it with `update_task`.
19. **`crates/jg-app/src/views/point.rs` (create), `templates/process/rules/code.md`, `templates/bevy-2d/game/src/dev_tools.rs` (modify).** The key N stops the game. The nearest thing gets the ring. The check looks for names.

### Before and now (step 6)

20. **`crates/jg-domain/src/version.rs` (create), `crates/jg-service/src/versions.rs` (create), `git.rs` (modify).** The version files, `KeepVersion` and `GoToVersion`.
21. **`crates/jg-app/src/views/compare.rs` (create).** Two game processes get the same touches. The two games play side by side on two phones, one time, and each shows the trail of the thing in the note. The touches come from the note, or from the director's last run. When there are none, the two games play for 5 seconds with nobody.
22. **`crates/jg-app/src/views/away.rs` (create).** It shows when the director comes back and there are new versions. One card for each. "See what changed" plays the take in the real game, so there is no video file.

### The rest of the screens (step 7)

23. **`crates/jg-domain/src/decision.rs`, `crates/jg-app/src/views/question.rs` (modify, create).** An option gets an optional `choice`, the value for `GAME_CHOICE`. A decision gets an optional `after`: the task that puts the ways in the game. "Use this one" stands under the answers, not in the bar under the game. The answers have no small pictures.
24. **`crates/jg-app/src/views/game_parts.rs`, `views/settings.rs`, `views/waits.rs` (create, rewrite, create).** Parts joins assets and rights. Each file is one tile. Settings has the agent tool and its login, the game tools, the light, the sound, the goblins and the movement. The notes say what stands still: stuck work, a limit, a rest, broken files, a missing tool. Not in this step: "Add your own" (the service has no import), a filter for words, and work for each day (M4).
25. **`fixtures/`, `crates/jg-shots`, `crates/jg-app/tests/ui.rs`, `shots-baseline/` (modify).** One new fixture, `ways-to-try`, has a card, versions and a question with ways. `tests/look.rs` draws every other state. The first-run screen is gone: the empty shelf does its job. New baselines only after the owner approves the screens.

### Remove the clay studio (step 8)

26. **Delete:** `crates/jg-app/src/studio/`, `crates/jg-app/assets/studio/` (43 MB), `crates/jg-clip/`, the old views, `art-src/studio/` (53 MB), `tools/art/blender/`, `install_sprites.py`, `room_lights.py`, `pilot.py`, `views.py`, the `make_*.py` scripts, `docs/art/codex-brief.md`, `room-brief.md`, `studio-plan.md`, `pilot.md`, and `nasm` in CI. Pec's 3D model in `art-src/brand/pec` stays, and `blender/digits.py` that builds its hands. Git keeps the rest in its history. The project format keeps `artwork` and the service keeps `SetArtwork`, which only the old studio used: a game that has the field must still open. New in the app: a click on the jar of a goblin at work shows a note with "Stop it".

## Verification plan

| Check | How |
|---|---|
| A take is exact | The same take, two times, ends in the same state on the three systems (CI, `template.yml`). |
| Going back is fast | 60 seconds of touches play again in less than 3 seconds on an M1 Pro. If not, the bar goes back at most 20 seconds. |
| The stage is smooth | 60 pictures each second, at most 1% late, touch to picture 50 ms or less, not in Low Power Mode. With the owner's OK. |
| Pause is free | With the game paused, the game process uses less than 1% CPU. |
| A bad game cannot hurt | Tests with a game that crashes, hangs, prints on stdout, or sends a wrong size: the app says what happened and stays usable. |
| The sandbox holds | The probe test: no network, no secret paths. |
| Go back is safe | A test goes back 2 versions, then forward again, and compares the game tree each time. Changes that the director did not commit stay. |
| One idea, one game | A recorded producer turn gives one card. The producer tools have no way to offer a second game. |
| The words | All words of the new screens are in `words.rs`. Its test already bans "issue", "gate", "ledger" and "commit". Add "merge" and "branch". |
| The look | `just shots` for each state, by day and by night, at 1000 x 640 and 1280 x 800. The owner approves. |

## Risks

- **A task can break old takes.** A new title screen or a new level changes what the same touches do. A take starts at the game itself, not at the title. For the rest, compare shows "Try it" only.
- **Names can be missing or wrong.** The check finds a missing name. The director can always point at a place and use words.
- **Two games use memory at the same time.** Compare and a worker's build can run together on a 16 GB Mac. Step 6 measures it. If it is too much, compare plays one game after the other.
- **The first minutes are empty.** The first build of a game takes minutes. The screen shows honest steps, not a fake progress bar.

## Answered questions (owner, 2026-12-24)

1. "Go back" also drops the versions made after that one: OK.
2. The last 5 playable versions stay on the disk: OK.
3. Drawing on the picture (the pencil) comes later, after pointing works.
4. The clay sources (53 MB) go out of the repo in step 8. They stay in the git history.
