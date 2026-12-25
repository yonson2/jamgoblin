# Code

- **code-1. The check decides.** Before you close a task, run the check in the `game` folder:
  `cargo fmt --check`, `cargo clippy --locked --all-targets --features dev_tools -- -D warnings`, the
  same without `--features dev_tools`, and `cargo test --locked`. Jam Goblin runs the check again
  before it adds your work to the game. It also runs the replay, and only its result counts.
- **code-2. Test what breaks easily.** Put a unit test beside each rule of the game that a later change
  can break without anyone seeing it.
- **code-3. Look at your work.** When you change what a player sees, make a screenshot and read it. Set
  `GAME_SHOT=<file.png>`, `GAME_SHOT_SCENE=<scene>` and `GAME_SEED=1`, then run
  `cargo run --features dev_tools`. Write the file to `$TMPDIR`. `GAME_SWIPE` touches the screen and
  `GAME_KEYS` presses keys: `src/dev_tools.rs` says how.
- **code-4. No window and no sound.** Never open the game's window. Use the screenshot run.
- **code-5. New dependencies need a reason.** A change to `Cargo.toml` or `Cargo.lock` stops at the
  director. Use what Bevy and the game have first, and say in the task why you need more.
- **code-6. You cannot commit.** The `.git` folder is read-only for you. Call `checkpoint` with a short
  message when a part works. Jam Goblin commits everything again when you finish.
- **code-7. Player text is in one place.** Every text that a player reads is in `src/strings.rs`.
- **code-8. Each thing has a name.** Give each thing that the player sees a `Name` (`#Knight` in
  `bsn!`), in the director's words: "Bramble hopper", not "enemy_2". The director points at things in
  the game, and Jam Goblin tells you the name. Name the whole thing, not its parts: a part with no name
  belongs to its nearest parent with one, and Jam Goblin puts one box around them all. Do not name the
  parent of a whole level. The replay fails when a sprite in the world has no name above it either.
- **code-9. Leave `src/live.rs` alone.** Jam Goblin plays the game through it. The same touches must
  always give the same game: take time from the fixed step and chance from `GameRng`, never from the
  clock of the computer.
- **code-10. Ways to try.** When a task asks for more than one way, read `GAME_CHOICE` one time, at the
  start: `std::env::var("GAME_CHOICE")`. Each value that the task names plays its way. With no value, or
  another one, the game plays as before. The replay runs with no value.
- **code-11. Sizes on the screen are in canvas pixels.** Give the sizes and gaps of buttons, bars and
  menus with `rem(..)` or `percent(..)`, as the fonts have, and never with `px(..)`. A `px` size does not
  grow with the screen, so a text does not fit its button on another screen.
- **code-12. The shape of the game stays.** "Where people play it" says if the game is upright or wide,
  and `SCREEN` in `src/lib.rs` holds it. Never change it. People play a wide game with keys and the mouse,
  so everything in it works with them, also the menus.
- **code-13. Keys come from the input layer.** Read `Keys` and `Mouse` in `FixedUpdate`, never
  `ButtonInput`. Use only letters, digits, the arrows, Space, Enter and Escape: the stage of Jam Goblin has
  no others. Never use N: the director stops the game with it. A new key goes into the replay script too.
