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
| `install_sprites.py` | Copies approved loops (or, with `room`, the room) into the app's assets and updates `manifest.toml`. | No |
| `review.py` | Builds one HTML review page with Approve, Re-roll and a note for each item. | No |
| `placeholder.py` | Writes the placeholder studio art. | No |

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

## Studio workstations

Run these commands from the repository root with the [room](../../art-src/studio/room/NOTES.md) and the original character files present. The bake reads the target surfaces from the room and creates editable copies in `tools/art/out/stations/<c>/`. The source actions stay intact.

```sh
blender -b --factory-startup -t 3 --python-exit-code 1 -P tools/art/blender/stations.py -- check art code audio story qa
blender -b --factory-startup -t 3 --python-exit-code 1 -P tools/art/blender/stations.py -- art code audio story qa
for c in art code audio story qa; do python3 tools/art/install_sprites.py "$c" --station; done
python3 tools/art/room_lights.py
```

The check tests arm reach, foot positions and collisions with the station furniture. It allows contact between the tools or fingers and their work surfaces. The bake uses the shared 30° camera. The installer writes one working anchor per loop and keeps the idle anchor for the other states. Pec uses the original working loop on the rug.

After rendering the normal idle and blink frames, add a glance to frames 6 through 8. Use the same command for each character with its own action name, including `Qa_Blink` and `Producer_Blink`.

```sh
blender -b art-src/studio/art/art.blend -t 3 --python-exit-code 1 -P tools/art/blender/render.py -- --loops Art_Blink:idle --glance --out tools/art/out/render/art
python3 tools/art/install_sprites.py art idle
```

### Walks

Build the workstations first. The walk uses their poses and the idle positions in the manifest. The check verifies foot placement and clearance from the furniture at each step. The bake stores the editable action in `out/walk/<c>/`, renders 14 frames at 12 fps and renders each footstool separately. The installer writes one position per frame. The app plays the frames in reverse for the return trip.

```sh
blender -b --factory-startup -t 3 --python-exit-code 1 -P tools/art/blender/walk.py -- check art code audio story qa
blender -b --factory-startup -t 3 --python-exit-code 1 -P tools/art/blender/walk.py -- art code audio story qa
for c in art code audio story qa; do python3 tools/art/install_sprites.py "$c" --walk; done
```

### Visits

The eight routes in `blender/visits.py` use the idle positions in the manifest and the original rigs. The check tests foot placement and furniture clearance. Each trip includes the approach, greeting and return. The bake saves the editable scene and the anchor for each frame in `out/visits/<character>/`.

```sh
blender -b --factory-startup -t 3 --python-exit-code 1 -P tools/art/blender/visits.py -- check producer story code art qa audio
blender -b --factory-startup -t 3 --python-exit-code 1 -P tools/art/blender/visits.py -- producer story code art qa audio
for c in producer story code art qa audio; do python3 tools/art/install_sprites.py "$c" --visits; done
```

The app reads the destination from `visit-<department>` in the manifest. Each trip plays once at 12 fps. The cache keeps only the current frame of a visit. The loop sidecar covers all frames in numeric order.
