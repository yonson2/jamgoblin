# Brief for Codex: build the studio room in Blender (step 6d-7)

* **Agent:** Codex on GPT-6.3 Astra, high reasoning effort. The owner runs it.
* **Run:** one run.
* **Blender:** 5.3.1, headless: `blender -b --factory-startup --python-exit-code 1 -P <script>`.
* **Status:** ready. The owner approved the room key image and the 30-degree camera on 2026-12-20.

## Goal

Build the studio room as a 3D diorama in Blender. Render it to the app's room art: one opaque background image,
1024 × 768. The six studio characters stand on this floor in the app. They are separate sprites, drawn over the
room.

## Inputs (read all of them first)

| File | What it gives |
|---|---|
| `art-src/studio/room/key.png` | The approved room key image: the layout, the furniture and the colours. It is the truth for the look. It is not the truth for the sizes: it draws the furniture too big (see "Sizes"). |
| `tools/art/out/room/layout-guide-30.png` | The layout guide that made the key image: the six spots at the 30-degree camera. Red ellipse: the floor under a character. Blue box: the space the character takes. |
| `tools/art/out/room/key-30-1-with-cast.png` | The key image with the six character sprites at their app positions. |
| `crates/jg-app/assets/studio/manifest.toml` | The `anchor` of each character, in room pixels. |
| `crates/jg-app/src/studio/mod.rs` | How the app draws the room: the constants `WALL`, `FLOOR`, `HORIZON` and `MAX_CROP`. |
| `tools/art/blender/render.py` | The sprite camera and the light rig of the characters. The room uses the same camera angle and scale. |
| `docs/art/style.md` | Materials (section 2), lights and render settings (section 3), the jam rule. |
| `art-src/brand/pec/3d/turnaround/pec.blend` | The reference materials and lights. |
| `art-src/studio/<c>/<c>.blend` | The six characters, for scale checks. Do not change them. |

## How the app uses the room

- The app draws the room first, then each character on top of it. So nothing in the room can be in front of a
  character. A piece of furniture that is nearer to the camera than a character, and that overlaps it on screen,
  looks wrong: the character is drawn over the furniture.
- Each character's 192 × 192 px box has its bottom-centre at its `anchor`. Its feet are 10% above the box
  bottom, at `anchor - (0, 19.2)`.
- A status label (about 220 × 60 px) sits just under each box.
- When the window is short, the app cuts up to 13% (100 px) off the top of the room.
- When the window is wider than the room, the app fills the space beside it with flat colours: `WALL` above
  `HORIZON` (y = 260 px) and `FLOOR` below it.
- In dark mode, the app dims the room. You need not make a dark version.

## Camera (fixed)

The room uses the characters' camera, so the characters and the room share one floor:
- orthographic, facing the room's back wall (the same direction as the character camera), 30 degrees down
  (owner, 2026-12-20). `tools/art/blender/render.py` has the same angle in `ELEVATION`;
- 1024 × 768 px, `ortho_scale` 7.4667 m. This is 192 px = 1.4 m, the scale of the character sprites;
- the producer's feet, world point (0, 0, 0), project to pixel (512, 580.8).

The feet points then are (world metres; +y is away from the camera):

| Spot | Feet pixel | World x | World y |
|---|---|---|---|
| producer | (512, 580.8) | 0 | 0 |
| qa | (512, 300.8) | 0 | 4.083 |
| art | (190, 375.8) | -2.348 | 2.990 |
| audio | (834, 375.8) | 2.348 | 2.990 |
| story | (190, 652.8) | -2.348 | -1.050 |
| code | (834, 652.8) | 2.348 | -1.050 |

The base of the back wall is at world y = 4.678 (pixel y = 260). The bottom edge of the image is at world
y = -2.730. So the floor is about 7.4 m deep and 7.5 m wide, and the back wall shows about 2.2 m of height.
The key image draws this angle only roughly: where the key and these numbers differ, the numbers win.

Put one empty `Room_Spot_<department>` at each feet point.

## Rules

1. **Look:** the soft clay-and-vinyl toy style of the characters, with no outline. Use the material set and the
   light rig of `pec.blend` and `style.md`. All materials are matte. The only glossy jam in the room is the jam
   in the jar on the producer's table.
2. **Layout:** follow the key image. Each department has its own corner, placed behind or beside its spot. The
   producer's spot is on the round rug.
3. **Keep clear:** for each spot, nothing nearer to the camera than its feet may overlap its 192 × 192 box or
   its label on screen. Objects behind a character may overlap its box.
4. **Sizes:** the characters are about 1.0 to 1.15 m tall (Pec is 1.06 m). Size the furniture for them, not for
   people: a desk top at about 0.45 m, a stool seat at about 0.3 m, an easel and an arcade cabinet up to
   1.2 m. Check each corner with the character beside it.
5. **Walls and edges:** the back wall's base is a straight line at y = 260 px. The top 100 px is plain wall.
   Keep the outer 16 px on the left and the right free of furniture: plain wall above y = 260, plain floor
   below. Use the key's wall and floor colours.
6. **Contact shadows:** the characters are rendered with no shadow. Bake one soft round contact shadow into the
   floor at each feet point, about as wide as the character's feet, so the characters do not float. Keep the
   rest of each spot plain.
7. **Scripts:** every step is in a script. The Blender Lab MCP is only for exploring.

## Scripts and output

- `art-src/studio/room/build.py`: builds `art-src/studio/room/room.blend` (the room, the spots, the camera and
  the lights). Add `room.blend.json` (Sidecar format, as for the characters).
- `tools/art/blender/room.py`: renders the room from `room.blend`:
  `blender -b art-src/studio/room/room.blend --python-exit-code 1 -P tools/art/blender/room.py -- --out tools/art/out/render/room [--cast]`.
  - It writes `background.png`: 2048 × 1536 (2 pixels per room pixel, `PIXELS` in `room.py`; owner, 2026-12-20),
    opaque RGB, Cycles, Standard view, the samples of `render.py`.
  - It stops with an error if a check fails:
    - each `Room_Spot_*` projects within 1 px of its feet pixel;
    - rule 3, checked with the projected bounding boxes of the objects;
    - the top 100 px and the outer 16 px columns hold only wall and floor.
  - It writes `render.json`: the camera, the samples, the seconds of the render, and the mean colours of the wall
    and of the floor in the outer 16 px columns (hex). Claude sets the app's `WALL` and `FLOOR` from these.
  - With `--cast`, it also writes `with-cast.png`: the room with frame `00.png` of each character's idle loop
    from `tools/art/out/render/<c>/idle/` placed at its anchor, as in the app.
- `art-src/studio/room/NOTES.md`: what you built, the colours (material hex), the checks and any open problems.
- Do not write into `crates/jg-app/assets/`. Claude installs the room after the owner approves it.

## Record

In `NOTES.md`: your active minutes, the render time, and each change that a person had to make.
