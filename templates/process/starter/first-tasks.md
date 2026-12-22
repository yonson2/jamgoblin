# The first tasks

Make these tasks after the director has agreed on the game. Write each one for this game: replace the
general words with what the director said. All four are in the milestone "First playable".

## 1. The game plan

- **Department:** story. **Depends on:** the decision "The game".
- **Goal:** `game/docs/game.md` says what the game is, on one page: the pitch, the player, the core loop,
  what is in the first version, and what is not.
- **Check:** the director can read it in two minutes and says it is their game.

## 2. The core loop

- **Department:** code. **Depends on:** 1.
- **Goal:** the demo in `game/src/demo/` is gone. In its place the player can do the one thing the game is
  about, from start to end, with plain shapes. The `replay` scene plays the new game, and
  `game/replay-hashes.txt` holds its hashes.
- **Check:** the check passes, and a screenshot of the `gameplay` scene shows the loop.

## 3. The title screen

- **Department:** art. **Depends on:** 2.
- **Goal:** the title screen shows the game's name and its look: the colours, the font and one picture. Play
  starts the game. Settings works.
- **Check:** a screenshot of the `title` scene at phone size and at 1080 x 1920.

## 4. The first web build

- **Department:** qa. **Depends on:** 3.
- **Goal:** the game plays in a browser from the title to the end and back. Each problem you find is a new
  task.
- **Check:** the web build runs, and the task lists what you tried.
