# Three lives

## Goal

Each run starts with 3 lives. An enemy that touches the player takes one life, and the run goes on. The run ends when no life is left. The lives are at the top of the screen.

## Check

The check passes, and a screenshot of the `gameplay` scene shows the lives.

## Work log

After a hit, nothing can hit the player for 1.5 seconds: without that, one touch takes all the lives. Added the lives to the run, the top bar and the state hash. The hashes of the replay are new, because the rules changed. Not checked on a phone.
