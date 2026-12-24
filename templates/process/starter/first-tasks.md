# The first tasks

Make these tasks when the director has agreed to the card. Write each one for this game: replace the
general words with what the card says. All are in the milestone "First playable". The title of a task says
what the director will see, in a few words: "The rocket flies", not "Core loop".

## 1. What the player does

- **Department:** code. **Depends on:** nothing.
- **Goal:** the demo in `game/src/demo/` is gone. In its place the player can do the thing on the line "You
  do", with plain shapes in the colours of the card. The game starts, plays and ends. `game/docs/game.md` says
  on one page what the game is: the card, what is in the first version, and what is not. The `replay`
  scene plays the new game, and `game/replay-hashes.txt` holds its hashes.
- **Check:** the check passes, and a screenshot of the `gameplay` scene shows the player doing it.

## 2 and 3. The rest of the first version

- **Department:** code. **Depends on:** the task before it.
- One or two more tasks, each one a thing that the director can see and try: what makes the player win or
  lose, and the place or the thing that the game needs for it. Still plain shapes.
- **Check:** the check passes, and a screenshot of the `gameplay` scene shows it.

## The last one. The look

- **Department:** art. **Depends on:** the task before it.
- **Goal:** the game has the look on the line "It feels": the colours, the main character and the place. The
  title screen shows the name, and Play starts the game.
- **Check:** screenshots of the `title` and `gameplay` scenes at phone size.
