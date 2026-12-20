# Brief for Codex: build one studio character in Blender (steps 6c and 6d)

* **Agent:** Codex on GPT-6.3 Astra, high reasoning effort. The owner runs it.
* **Run:** one character per run. Replace `<c>` below. Step 6c: `art`, `audio`, `code` (done). Step 6d: see the
  section "Step 6d" at the end.
* **Blender:** 5.3.1, headless: `blender -b --factory-startup --python-exit-code 1 -P <script>`.

## Goal

Build `<c>` as a rigged Blender character with 2 loops, idle and working, ready for sprite renders.

## Inputs (read all of them first)

| File | What it gives |
|---|---|
| `art-src/studio/<c>/turnaround.png` | The approved sheet: front, left, back, right. This is the truth for the shape. |
| `art-src/studio/<c>/turnaround-front.png`, `-left.png`, `-back.png`, `-right.png` | The 4 views at one scale and one ground line. Compare your renders with these. "left" is the character's left side. |
| `art-src/studio/<c>/key.png` | The approved front key image: face and colours at a larger size. |
| `art-src/studio/<c>/props.png` | Characters with props: the props. |
| `docs/art/characters.md` | The brief: species traits, individual traits, outfit, colours, props. |
| `docs/art/style.md` | Materials (section 2), lights and render settings (section 3), sprite rules (section 4). |
| `art-src/brand/pec/3d/turnaround/pec.blend`, `build.py`, `NOTES.md` | Pec, the producer: the reference build, rig and idle loop. |
| `docs/research/3d-character-pipeline.md` | What went wrong in the Pec builds, and how it was checked. |

## Rules

1. **Start from Pec.** Reuse Pec's body topology, rig, eye textures, materials and lights. Then reshape the body to
   this individual: its height, build, face, ears, nose, teeth and hair are different (characters.md). It must not
   look like Pec in a new outfit.
2. **Shape:** match the 4 views. Check the side and the back views early, not only the front.
3. **Look:** soft clay-and-vinyl toy, no outline (style.md). Use the skin and outfit colours of characters.md, with
   the style.md rule that 3D base colours are a little darker and more saturated than the 2D colours. At most
   one glossy jam touch per character, props included; paint and other props are matte. Keep the head 35 to
   45% of the height (crown to chin, no hat). Record the base colours (brief hex, material hex) in NOTES.md.
4. **Cloth:** cloth has thickness (Solidify). Knit cloth gets a fine knit bump only, not modelled stitches.
5. **Props:** separate objects, each with its own bone. Nothing is in the hands in the rest pose. Name each prop
   object `<C>_Prop_<name>`, for example `Art_Prop_Palette`: the pilot check hides these names, because the
   turnaround views show no props.
6. **Topology:** quads, UV maps on every mesh, clean bone weights. Up to 4 bone weights per vertex.
   Keep the two joints on each finger, thumb and toe. Fit them to the new proportions. Move each joint
   alone and check that the other digits stay still. See `tools/art/blender/digits.py`.
7. **Facing:** the character faces negative Y, as Pec does.
8. **Collisions:** test a reach and a forward bend. Check that the cloth, the props and the hands do not pass
   through the body.

## Loops

- 12 frames at 12 fps, frames 0 to 11. The pose after frame 11 equals frame 0, and it is not rendered, so the
  loop closes with no repeated pose.
- Motion must read at 192 points on screen: large, clear poses, not small twitches.
- **Idle (all):** breathing and a small ear and hair follow-through. No blink in the idle.
- **Blink (all):** a copy of the idle with one blink added and nothing else changed. The app swaps its blink
  frames into the idle every 3 to 5 seconds, so every frame without the blink must match the idle exactly.
- **Working:**
  - Art: holds the palette in the left hand, dips the brush into the palette, then paints one wide stroke
    away from the face with the right hand.
  - Audio: nods to the beat, taps one foot, taps one headphone cup with one hand. The headphones stay around
    the neck.
  - Code: holds the open laptop on the left forearm, types with the right hand, looks at the screen.
- **Every working loop shows contact:** the tool meets the prop or a surface, the action reads in silhouette
  at 192 points, and no prop covers the face in any frame.
- Name the actions `<C>_Idle`, `<C>_Blink` and `<C>_Working`, for example `Art_Idle`.

## Sprite camera (approved by the owner, 2026-12-18)

Orthographic, facing the character's front, 30 degrees above horizontal (owner, 2026-12-20; it was 15). All
characters share one fixed scale and one ground line (style.md section 4), so `tools/art/blender/render.py` sets the camera; do not fit it to
the character. The whole body and props must stay inside that frame in every frame of every loop: `render.py`
stops with an error if they do not. Render with
`blender -b <c>.blend --python-exit-code 1 -P tools/art/blender/render.py -- --loops <C>_Idle:idle,<C>_Working:working --blink <C>_Blink:idle --out tools/art/out/render/<c>`. Render with the 4-light rig and the settings of style.md section 3.

## Output

In `art-src/studio/<c>/`:
- `<c>.blend`: the model, the rig, the 2 actions, the camera and the lights.
- `build.py`: the script that rebuilds the previews and runs the checks, as Pec's `build.py` does.
- `NOTES.md`: how to open, play and change the character, and what was checked.
- `renders/front.png`, `left.png`, `back.png`, `right.png`: the rest pose at the camera of the turnaround views,
  1024 × 1024, so they can be compared view by view.
- `renders/idle.mp4` and `renders/working.mp4`: previews from the sprite camera.

## Record (for docs/art/pilot.md)

At the end, write in `NOTES.md`:
- the agent time, from start to end;
- the tokens, if Codex reports them;
- every step that failed and how it was fixed;
- every place where the model differs from the turnaround, and why.

## Step 6d (draft, for the owner to approve)

Every character gets 4 loops: idle, working, waiting and done, plus the blink action. Same rules as above.
Name the new actions `<C>_Waiting` and `<C>_Done`, and render with
`--loops <C>_Idle:idle,<C>_Working:working,<C>_Waiting:waiting,<C>_Done:done --blink <C>_Blink:idle`.

- **Waiting (all):** the character waits for the director's decision. It looks out at the viewer, raises one
  hand in a small wave or a "psst", and shifts its weight from foot to foot. Patient, not anxious.
- **Done (all):** its task is finished. A small happy hop with both fists up, then it lands back in the rest
  pose by frame 11.

Runs, one character each:

| Run | Character (`<c>`) | Work |
|---|---|---|
| 6d-1 | `art` | Add waiting and done to the approved build. Do not change idle, blink or working. |
| 6d-2 | `audio` | The same. |
| 6d-3 | `code` | The same. |
| 6d-4 | `story` | A full build. Working: holds the open book in the left hand and turns one page with the right, reading. |
| 6d-5 | `qa` | A full build. Working: lifts the magnifying glass to one eye, looks closely, and nods once. |
| 6d-6 | `producer` (Pec) | Bring Pec to these rules in a copy under `art-src/studio/producer/`: a 12-frame idle without a blink, a blink action, and the 3 other loops. Working: holds the jam jar in one arm and stirs it with the wooden spoon. Pec's model stays as approved. |
