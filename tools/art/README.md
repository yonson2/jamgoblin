# Art tools

Python 3.11+ with Pillow; `pilot.py` also needs NumPy. The `blender/` scripts and `pilot.py` need Blender 5.3 on the path. The design is in `docs/designs/jam_goblin.md` (files 44, 48 and 49). The picks and
their dates are in `models.toml` and `docs/research/models.md`.

| Tool | Job | Network |
|---|---|---|
| `image.py` | Key images and turnaround sheets through OpenRouter. Checks and records the step's spend. | Yes, paid |
| `views.py` | Cuts a turnaround sheet into 4 square views at one scale. | No |
| `pilot.py` | Measures one pilot character: silhouette IoU against the 4 views, loop seam, render time, spend. Writes `out/pilot.csv`. | No |
| `blender/render.py` | Renders the loops to 384 × 384 sprite frames with the approved sprite camera. Writes `out/render/<c>/`. | No |
| `blender/silhouettes.py` | Renders the rest pose from the 4 turnaround angles, for `pilot.py`. | No |
| `blender/room.py` | Checks the studio room in `room.blend` (spots, keep-clear, margins) and renders it at 2 pixels per room pixel. Writes `out/render/room/`. | No |
| `blender/room_parts.py` | Clay parts that `art-src/studio/room/build.py` builds the room from. | No |
| `blender/stage.py` | Solves, checks and renders the studio motion. Writes `out/motion/<c>/`. | No |
| `install_sprites.py` | Packs the motion into clips for the app (or, with `room`, copies the room) and updates `manifest.toml`. | No |
| `room_lights.py` | Draws the soft pictures for the candle light, the steam and the dust. | No |
| `crew.py` | Cuts the ink goblins of `art-src/brand/crew/` into pictures for the app: plain, with a cream edge, and turned a little for the beat. | No |
| `review.py` | Builds one HTML review page with Approve, Re-roll and a note for each item. | No |

Key: `OPENROUTER_API_KEY`, from the environment or from `.env`. A tool never prints it.

Spend: every paid call needs `--step 6b|6c|6d`. The caps are $10, $40 and $100. The record is
`out/spend.json`. Pass `--cap <usd>` only after the owner raises a cap.

`out/` is git-ignored. Candidates go to `out/candidates/<character>/`. An approved file moves to
`art-src/studio/<character>/` with its sidecar.

## Step 6c, for each character

1. `image.py @key-prompt.txt --out out/candidates/<c>/key --step 6c --preset key --n 2 --ref art-src/brand/pec/round-d/turnaround-noline-1.png`
2. The owner picks one key image on the review page.
3. `image.py @turnaround-prompt.txt --out out/candidates/<c>/turnaround --step 6c --preset turnaround --ref <picked key> --ref art-src/brand/pec/round-d/turnaround-noline-1.png`
4. `views.py <sheet>`, then the owner approves the sheet and its views.
5. For a character with props: `image.py @props-prompt.txt --out out/candidates/<c>/props --step 6c --preset turnaround --ref <picked key>`, then the owner approves it.
6. Codex on GPT-6.3 Astra builds the model, the rig and the loops in Blender from the 4 views, with `docs/art/codex-brief.md`.
7. `blender -b art-src/studio/<c>/<c>.blend --python-exit-code 1 -P tools/art/blender/render.py -- --loops <C>_Idle:idle,<C>_Working:working --out tools/art/out/render/<c>`
8. `pilot.py <c> --agent-minutes <n> --fixes <n>` (run from `tools/art/`). Props named other than `<C>_Prop_*` need `--hide <text>...`.

## Motion

Scripts animate the studio characters. A solver moves the approved rigs at 60 frames per second, and Cycles renders each frame with the shared camera and light. The `Idle` and `Working` actions of a rig give only the base pose.

| Script in `blender/` | Job |
|---|---|
| `motion.py` | The solver: springs, balance, breathing, gaze, blinks, IK for arms and legs, ears and hair that follow. |
| `acts.py` | What a character does on its idle spot: `idle`, `mood`, `waiting`, `done`. |
| `posts.py` | The work of each character at its workstation: `working`. The hands must touch the keys, the paper or the canvas. |
| `travel.py` | Walks, turns and hops with planted feet. |
| `routes.py` | The way to the workstation and back (`go`, `home`) and the visits (`visit-<department>`). |
| `stage.py` | The command: solve, check, render. |
| `stations.py` | The places of the workstations, the footstools and Story's pen. |

Run these commands from the repository root. They need the [room](../../art-src/studio/room/NOTES.md) and the character files.

```sh
# Look for jumps in every clip and between clips. Seconds.
blender -b --factory-startup --python-exit-code 1 -P tools/art/blender/stage.py -- qa --acts idle,mood,waiting,done,working,go,home,visit-art,visit-audio --check
# A quick look: small frames, one in ten.
blender -b --factory-startup --python-exit-code 1 -P tools/art/blender/stage.py -- qa --acts idle --preview --every 10
# The real frames, 0.8 seconds each with --gpu on an M1 Pro. --resume keeps the frames that exist.
blender -b --factory-startup --python-exit-code 1 -P tools/art/blender/stage.py -- qa --acts idle --gpu --resume
# The footstool of Audio, Story or Second opinion.
blender -b --factory-startup --python-exit-code 1 -P tools/art/blender/stage.py -- qa --acts stool --gpu
# Into the app.
python3 tools/art/install_sprites.py qa
```

The floor and the footstool catch the shadow of the character, so each frame has its own soft shadow. They do not change the light on the character. The footstool is a separate picture, because it stays when the character leaves.

`install_sprites.py` packs a clip as AV1 with the transparency below the colour. It also finds the `exits` of a loop: the frames with the pose of the first frame. The app starts another clip only there. A clip that moves through the room has a `path` with one position per frame.
