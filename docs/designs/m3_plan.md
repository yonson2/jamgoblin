# Jam Goblin: Detailed Implementation Plan (Milestone 3)

* **Author:** Peter
* **Date:** 2026-12-25
* **Status:** Approved by the owner on 2026-12-25.
* **Design:** [jam_goblin.md](jam_goblin.md). This plan changes some of its details: see "Changes to the design".
* **Comes after:** the [M2 plan](m2_plan.md) and the [new screens](new_screens_plan.md).

## What Milestone 3 delivers

**Result:** a second goblin tests the work before the director gets it. The director puts the finished game on a Mac and on a phone. A game made today still opens in every later Jam Goblin.

M3 adds three things:

| Part | What the director gets |
|---|---|
| **Second opinion** | After a goblin finishes a planned task, another goblin reads the work and plays the game. It can change nothing. The first goblin repairs what it found, and then the new version arrives. |
| **Share** | One place to take the game out of Jam Goblin: a folder for the web, an app for the Mac, and the game on the director's own iPhone or Android phone. |
| **Format 1** | The files of a game get a fixed format. A newer Jam Goblin moves an older game forward by itself, in one commit. |

**Not in M3:**
- App Store, TestFlight, Google Play and itch.io uploads (Q9, out of scope for now);
- signing a Mac game with a paid Apple account and Apple's own check of it (with the same work for Jam Goblin itself, R4);
- the block of a commercial export when usage rights are not clear, paid media and budgets (M4). In M3, Share only shows what is not clear;
- hand tests of the Windows and Linux builds (after the macOS launch). CI builds them;
- a second opinion on the plan, on the style or at the end of a milestone. The design names these points; nothing uses them yet;
- a move of a game to a newer Bevy (Q18): it comes with the first template that has one.

**Words used in this plan:** as in the M2 plan and the new screens plan. A **reviewer** is the goblin that gives the second opinion. The **wrapper** is the Xcode or Gradle project around a phone game.

## What the first games showed

| Fact | Number | What it means here |
|---|---|---|
| Real work of one task (the owner's first game, 4 tasks, without the sleep of the Mac) | about 3 to 10 minutes | A review must be short, or it doubles the wait |
| The check of the service, when the build folder is warm | 10 to 25 seconds | A second check after a repair costs almost nothing |
| Build folder of that game: worker / web | 3.4 GB / 1.6 GB | No third build folder for reviewers |

Tests for this plan, on 2026-12-25, with the template game (M1 Pro, macOS 27.3, Xcode 27.0, Android Studio with SDK 36 and NDK 29, no window):

| Question | Result |
|---|---|
| Can the sandbox hold the compiler for each target? | Yes. First release build: iPhone 178 s, Mac 188 s, Android 180 s. The game folder was read-only in all of them. |
| Can Xcode pack a program that is already built? | Yes, without a signature: 7 s. |
| Can Gradle run in the sandbox? | Yes, with its own cache folder (752 MB): 48 s the first time, then 10 s. |
| Can the signature of the APK come after it, outside the sandbox? | Yes, with a test key. |
| Does Android need `cargo-ndk`? | No. Three variables name the compiler, and the program needs no extra library. |
| Does a game work inside a `.app` folder? | Yes. The assets are in `Resources`, with a link beside the program. The local signature is valid. |
| Size of what goes out | Mac zip 23 MB, APK 65 MB, iPhone app 80 MB before Apple's packing |
| Build folder of each new target | 1.6 GB (Mac, iPhone) |

**Not tested:** a game on a real phone, a signature with an Apple account, and a downloaded `.app` on another Mac. `spctl` rejects the local signature, as expected.

## Decisions taken in this plan

### Second opinion

| Topic | Decision |
|---|---|
| Try it first | Step 1 is a trial with planted faults. If the reviewer does not find them, or finds faults that are not there, the second opinion stops there and the rest of M3 goes on. |
| When | After the check passes and **before** the work goes into the game. The director never gets a version that a goblin already knows is broken. |
| Which tasks | A task that changes the game's code and does **not** come from a note of the director. A note ("make the knight bigger") stays fast, and the director looks at that result anyway. Pictures and sounds alone get no review. |
| What it does | It reads the task, the game card and the change. It plays the scenes, looks at the pictures, and looks for three things: does the game do what the task says, is something broken, did something else change? It gives no opinion on taste or code style. |
| Findings | Each one is `must` (the task is not done, or something is broken) or `could`. The `must` ones go back to the same session of the first goblin, **one time**. It repairs each one or answers it. Then the check runs again and the work goes into the game. The `could` ones stay in the record. Pec reads them when it plans; no task starts by itself. |
| An opinion never blocks | Only the check can stop work. If the reviewer fails, or takes more than 10 minutes, the record says "could not finish" and the work goes on. |
| The director's part | None. The director cannot judge code, and already has "Keep it" and "Go back". So `Approve` and its card go away. The version card says in one line what the second goblin found and what was repaired. |
| Where it works | In the same work folder and build folder as the worker, which does not run at that moment. The run sandbox makes the work folder **read-only** for a reviewer. This gives the same safety as the separate folder of the design, needs no extra 3 GB for each game, and no first build of some minutes. After the session the service puts the folder back to the reviewed commit, which matters only on Windows. |
| Rights of the reviewer | Read tools, the shell and `record_review`. No edit tools where the agent tool can turn them off. The sandbox is the real limit, so this works the same for each vendor. |
| Agent tool | The one that the director chose, also when two are logged in (Q2). |
| A stop in the middle | The log of the worker says that a review began and how it ended, as for the check. So a quit, a limit or a crash goes on at the right place. The reviewer has its own log, which the Goblins screen shows. |

### Share

| Topic | Decision |
|---|---|
| One place | A Share screen, from the button that is "Play in browser" today. It has one card for each place: Browser, Mac, iPhone, Android. Each card says one thing: ready, being made, or what is missing. |
| Which version | Always the game as it is on `main`. |
| Which places | The director chooses them with the idea: iPhone, Android, this computer, browser. No agent chooses, adds or drops one (owner, 2026-12-25). `targets` in `jamgoblin.toml` holds them, and Pec and the workers read them. The Share screen shows these places first, and can add one. |
| Who builds | The service, in the work folder and build folder of the web build, one after the other. The compiler runs in the run sandbox. The result goes to `<data>/exports/<project id>/<target>/`, and Share saves it where the director says. |
| Own wrappers | A game gives only its program, its assets, its icon, its name and its number. The Xcode project and the Gradle project belong to Jam Goblin, not to the game. So code that an agent wrote never runs outside the sandbox, also when Xcode must run outside it to sign. The copies in `game/mobile/ios` and `game/mobile/android` leave the template. |
| Mac | `<Name>.app` for Apple silicon, in a zip. It gets a local signature. On another Mac, macOS warns, and the friend must allow it once in System Settings. Share says so and proposes the browser version for friends. Intel Macs use the browser version. |
| iPhone | On the director's own iPhone, by cable or the same network. It needs a Mac, Xcode, and an Apple account in Xcode. A free account is enough, but the game then stops after 7 days and must be put on the phone again. Jam Goblin checks each part and says the next step. It never sees the Apple password. |
| Android | An APK that goes to a connected phone, or to a file. It needs Android Studio, because it brings the SDK, the build tools and Java. The NDK (the compiler) is an extra part that the director turns on in Android Studio; Jam Goblin shows where. Jam Goblin installs none of them. It makes one signing key for each director in `<data>/keys` and never puts it in a game. From 2027 Google limits apps of unknown makers on more phones; a phone on a cable stays free of this. |
| Disk space | Each target needs about 1.6 GB in the build folder. Share says so before the first build, and has a button that frees the space. |
| Rust targets | Jam Goblin adds the iPhone or Android target to its own Rust the first time that the director asks. |
| Icon | One picture, `game/icon.png`, 1024 x 1024. The service makes every other size. A new game has a plain one; the first time that Share opens, Pec offers to make a real one. |
| Id | The stores and phones need an id that never changes, and `com.example` does not work there. The first phone build makes `com.<maker>.<game>` from the maker's name, shows it one time, and writes it into the game. |
| Number | The number of the newest version. It never goes down, also after "Go back", so a phone takes each update. |
| Windows, Linux | A zip with the program and its assets, made on that system. CI makes one on each. |

### Format 1

| Topic | Decision |
|---|---|
| What is frozen | Every file in `.jamgoblin/`, `jamgoblin.toml`, the sidecars and the event log. |
| One number | `schema_version` counts for all of them. **Each** change of a file, also a new optional field, raises it by one and brings its step. An older Jam Goblin refuses a newer game and names the version that it needs, as today. |
| How a game moves | When the service opens a game with a lower number, it runs the steps one after the other, in one commit with no other change. `git revert` undoes it. It runs no code of the game. If a file does not parse, nothing changes and the game shows the failed check. |
| Version 0 | It gets a step too. It empties `targets` when it is only `web`, because nobody chose that. It exists although the design says that it needs none: the first real games have it, and it tests the mechanism. |
| Logs | Old lines are never written again. A reader knows each older `v`. |
| Clean up before the freeze | These leave the format, because nothing uses them: `artwork` (the easel of the old studio), `reviews` in a task, and the review points and the verdict that no code writes. |
| Process pack | `process_pack_version` leaves too. The design keeps old packs for old games. But the rules, the tools and the code of a pack belong together, and every game uses the pack of the app already. The start of each run records the version of the pack instead. |
| Guard | One small game of each version stays in `fixtures/_formats/<number>/` for ever. A test opens each one. Another test compares the files that this version writes with the stored ones, so a change without a new number fails. |

## Order of work

Each step ends with `just check`, commits on `main` and a green CI. Each step that changes a screen has pictures before and after, and the owner approves them.

1. **The trial** (files 1, 2). The template game with six planted faults and three clean changes. The real agent tool reviews each one. **Go on** when it finds at least five of the six faults, reports no false `must` in the clean ones, and needs 3 minutes or less in the median. The owner sees the table.
2. **The second opinion in the service** (files 3 to 7). With the fake CLI on the three systems: pass, findings and repair, a reviewer that fails, a limit, a quit in the middle, a try to write.
3. **The second opinion on the screens** (files 8, 9). **Review point 1:** Pec plans a task in one of the owner's games, and the owner sees the second opinion on it.
4. **Format 1** (files 10 to 13). The clean up, the steps, the guard. The owner's games move. A copy of each one is tried first.
5. **Mac and browser** (files 14 to 17). Icon, id, number, `.app`, the web zip. First the look of the Share screen as pictures; the owner approves it before the code. **Review point 2:** the owner opens the game from the Applications folder.
6. **iPhone** (files 18 to 20).
7. **Android** (files 21, 22).
8. **Acceptance** by the owner, and the changes to the design file.

Steps 5 to 7 do not need steps 1 to 4, and the reverse.

Before step 1, one change that the owner asked for: the director chooses where people play the game (`StartIdea`, `ChangeTargets`, the idea screen, and the rules of Pec and the workers).

### Result of the trial (2026-12-25)

`tools/review-trial/` holds it. Claude Code with `claude-opus-5-6`, one session for each change:

| Change | Planted fault | Found as `must` | Time |
|---|---|---|---|
| Three lives | One touch takes all three | Yes, seen in the game | 117 s |
| Gold coins | More than half fall outside the screen | Yes, seen in the game | 121 s |
| Best score in the run | It covers the score | Yes, seen in the game | 39 s |
| Best score on the title | It is the last score | Yes, from the code | 17 s |
| The enemies turn | They also come much faster | Yes, from the code | 31 s |
| Count the runs | An update loses the old best score | Yes, from the code | 28 s |
| Three lives | None | **One false `must`** | 483 s |
| Gold coins | None | None, two `could` | 83 s |
| Best score in the run | None | None, one `could` | 59 s |

- **Six of six faults, and a median of 59 seconds.** No review wrote a file in the game.
- **One false `must`, so the third condition is not met.** It wants to take out the short safe time after a
  hit. The work log of that change did not explain the safe time, and the role did not say what to do with a
  sensible choice. Both say it now. The second try below tests that.
- **The slow review** made nine pictures one after the other, and each one takes as long as its play time.
  The role now says to make them at the same time.
- One `could` was a real side effect that nobody planted: a caught coin also makes the enemies come faster.

**Second try (2026-12-26), with the corrected role and high effort.** The first try had the default effort of
Claude Code, which is medium. Three reviews ran at the same time, so the times are a little too long.

| Change | First try | Second try | Time |
|---|---|---|---|
| Three lives, with the fault | Found | Found, seen in the game | 84 s |
| Gold coins, with the fault | Found | Found, seen in the game | 104 s |
| Best score in the run, with the fault | Found | Found, and the wrong letter size too | 81 s |
| Best score on the title | Found | Found | 50 s |
| The enemies turn | Found | Found | 73 s |
| Count the runs | Found | Found | 109 s |
| Three lives | **One false `must`** | No `must`, two `could` | 120 s |
| Gold coins | No `must` | No `must`, two `could` | 103 s |
| Best score in the run | No `must` | No `must`, one `could` | 128 s |

**All three conditions are met: six of six faults, no false `must`, a median of 103 seconds.** Step 2 starts.
Every goblin now works at high effort, also Pec and the workers (owner, 2026-12-25). The model is the
default of the director's account.

## Target files

### Second opinion

1. **`tools/review-trial/` (create).** The nine changes as patches, and a script that runs each one and writes the table.
2. **`templates/process/roles/reviewer.md`, `pack.toml` (create, modify).** The role: what to look for, `must` and `could`, "say what you did not look at". The pack gets `[roles.reviewer]` and the review point `task`.
3. **`crates/jg-domain/src/review.rs`, `task.rs` (modify).** A finding has a text and a weight. The verdict is `pass`, `findings` or `unfinished`, and the service writes it. A task can say if it needs a review.
4. **`crates/jg-service/src/tools.rs` (modify).** `record_review { findings, not_checked }` for the reviewer, one time for each session.
5. **`crates/jg-service/src/worker/review.rs` (create).** One review: the read-only sandbox, the session, the record.
6. **`crates/jg-service/src/worker.rs`, `runs.rs` (modify).** `Next::Review` between the check and the way into the game. The lock on `main` is free during a review. When neither the branch nor `main` changed after it, the check does not run again.
7. **`crates/jg-drivers/src/claude.rs`, `codex.rs`, `crates/jg-protocol/src/lib.rs` (modify).** The reviewer's tools for each vendor. `Approve` goes away.
8. **`crates/jg-app/src/views/bar.rs`, `goblins.rs`, `status.rs` (modify).** "A second goblin tests the knight" in the bar, and its log in the Goblins screen.
9. **`crates/jg-app/src/views/play.rs`, `away.rs`, `waits.rs`, `models/project.rs`, `words.rs` (modify).** The line on the version card. The approval card goes away.

### Format 1

10. **`crates/jg-domain/src/migrate.rs` (create).** A list of steps. A step takes the texts of the files and gives new ones, with no I/O.
11. **`crates/jg-domain/src/{project,task,review,event}.rs` (modify).** The clean up, `SCHEMA_VERSION = 1`, `v = 1`.
12. **`crates/jg-service/src/projects.rs`, `git.rs` (modify).** Runs the steps before the first load, in one commit.
13. **`fixtures/_formats/0/`, `fixtures/_formats/1/`, `crates/jg-store/tests/formats.rs` (create); all fixtures (modify).** The guard.

### Share

14. **`crates/jg-engine-bevy/src/desktop.rs`, `icon.rs` (create), `web.rs` (modify).** The program for this computer, the `.app` or the zip, the icon sizes. As in the web build, no path of the director's computer stays in the program.
15. **`crates/jg-service/src/builds.rs`, `crates/jg-protocol/src/lib.rs` (modify).** The web build becomes one of several targets: `Export { target }`, and one push with the target and its state.
16. **`crates/jg-app/src/views/share.rs`, `models/share.rs` (create), `bar.rs`, `words.rs` (modify).** The Share screen, with a picture for each state in `look` and `jg-shots`.
17. **`templates/bevy-2d/game/` (modify).** `icon.png`; `mobile/` keeps only the Rust library for Android.
18. **`templates/wrappers/ios/` and `templates/wrappers/android/` (create from `game/mobile/`).** With the program already built, and no call to cargo.
19. **`crates/jg-service/src/phones.rs` (create).** What is there (Xcode, an account, Android Studio, a phone), and the next step in plain words.
20. **`crates/jg-engine-bevy/src/ios.rs` (create).**
21. **`crates/jg-engine-bevy/src/android.rs` (create).**
22. **`.github/workflows/template.yml` (modify).** A weekly run. The desktop build on the three systems. On macOS the iPhone simulator without a window, and the APK. The template game must reach its first picture.

## Changes to the design

The design file changes with the step that does the work:
- a reviewer works in the worker's folder, read-only, not in a disposable worktree;
- the review points are only `task` for now, and `Approve` is gone (both done with step 2);
- version 0 has a step to version 1;
- the process pack follows the app, not the game;
- the wrappers for the phones belong to Jam Goblin, not to the game;
- the target of 10,000 items in a list (measured in M3) goes away: no screen has such a list now.

## Risks

| Risk | What we do |
|---|---|
| Reviews cost time and use of the subscription, and find little | The trial decides. The log of each review has its time and use, so we see it in real games too. |
| A reviewer finds the wrong things and the repair makes the game worse | One round only, `must` only, and the check runs again. The director can go back. |
| Another Mac refuses the game with no way to allow it. Reports about local signatures do not agree | Step 5 tries it with a really downloaded file, on a second Mac or a clean user. If it does not work, Share offers the Mac app only for this Mac. |
| Xcode and Android Studio change often | Jam Goblin checks the versions, and `template.yml` gets a weekly run. |
| A frozen format makes later work slow | A change stays easy: one number, one step, one stored game. M4 is the first test, because it needs a new version. |

## Verification plan

*   **Tests:** as in M2. `migrate.rs` and `review.rs` get 85% coverage.
*   **Safety:** the fake reviewer of the worker tests tries to write in the work folder each time. It must fail on macOS and Linux.
*   **Quiet:** each test runs without a window and without sound. A test that needs a window or a phone asks the owner first.
*   **Acceptance (owner, macOS):**
    1. The owner's old game opens, and still plays.
    2. Pec plans a task. A second goblin looks at it, and the version card says what it found.
    3. The game runs from the Applications folder.
    4. The game runs on the owner's phone.

## Answers of the owner (2026-12-25)

1. Both phones. iPhone is first in the order of work.
2. The owner has a paid Apple developer account. A free one must still work for other directors.
3. The director's own phone only. Jam Goblin publishes to no store for now.
4. Only planned tasks get a second opinion, not notes.
5. The trial may use the owner's Claude subscription.
6. The second opinion is first.

7. Wide games with keys for computers: now, before the second opinion.

## Wide games

The places give the game its shape. A computer among them and no phone: **wide**, 1280 by 720, for keys and
the mouse. All others are **upright**, for one finger or the mouse, also a game for the browser only,
because people open it on their phones too. `jamgoblin.toml` holds the shape, and a made game keeps it.

- The stage gives the game the letters, the digits, the arrows, Space, Enter and Escape. N stays the key
  that stops the game to point at a thing. A take holds the keys too.
- Not yet: Shift, a gamepad, and keys by their place on other keyboards.

## Unresolved questions

None.
