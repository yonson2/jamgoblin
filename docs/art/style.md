# Jam Goblin art style

> **Changed (owner, 2026-12-24):** the app now uses flat 2D ink goblins, not the clay models. The official crew is in
> [art-src/brand/crew](../../art-src/brand/crew/NOTES.md). The walls are rose by day and plum by night. The rest of this
> file describes the clay studio, which stays in the app until step 8 of the [new screens plan](../designs/new_screens_plan.md).

* **Date:** 2026-12-17
* **Status:** chosen by the owner through the Pec mascot work. Step 6b did not run its 4-candidate test; this
  file records the choice that replaced it.
* **Reference model:** [pec.blend](../../art-src/brand/pec/3d/turnaround/pec.blend). Its build and export notes
  are in [NOTES.md](../../art-src/brand/pec/3d/turnaround/NOTES.md).
* **Reference sheet:** [Round D, sheet 1](../../art-src/brand/pec/round-d/turnaround-noline-1.png).
* **Findings:** [3d-character-pipeline.md](../research/3d-character-pipeline.md).

## The chosen style

The style is a **soft 3D clay-and-vinyl toy**:
- rounded, chunky volumes;
- soft area light, and no ink outline in 3D;
- flat material colours, with a fine noise bump only on the skin and the canvas;
- large glossy eyes with a painted iris;
- glossy jam.

![Pec, four views](../../art-src/brand/pec/3d/turnaround/turnaround.png)

Rules:
- **No outline in 3D.** Outlines in a reference become stripes and ridges on scans and on models. The 2D brand
  art (logo, icons, flat illustrations) can keep the ink outline. In 2D, ink 950 (`#251015`) is the outline
  colour.
- **One look for the studio.** Every studio character and prop uses the material set and the light rig of
  `pec.blend` (sections 3 and 4). New characters start from Pec's body and rig.
- **Jam is the accent in 3D too.** Glossy magenta appears only on jam: on the ear, in stains, in the jar.
  Each character has at most one jam touch, and props count: the one touch covers the body, the outfit and
  the props together (owner, 2026-12-18). Paint, food and other props use matte colours.

This replaces the earlier review's advice to use toon (cel shading and ink). The owner chose the soft look
after the Astra build (see the findings).

## 1. Key prompt fragments

Use these fragments for reference images that feed a 3D build:
- "rendered as a clean stylised 3D toon render (soft clay-like toon shading, like a modern animated-film
  character model sheet) with ABSOLUTELY NO outlines: no black or dark contour lines, no ink lines, no line
  art anywhere; every edge is defined only by colour and soft shading."
- Turnaround layout: "Four full-body views of the same character side by side in one row, left to right:
  1) front view, 2) side profile view of the character's LEFT side, 3) back view, 4) side profile view of the
  character's RIGHT side. Strict orthographic views with no perspective, all four exactly the same height
  and scale, feet on one shared ground level ... Same symmetric A-pose in every view."
- For each asymmetric detail, say which side it is on, both from the character's view and from the image's
  view. For example: "Only the character's left ear tip is dipped in jam."
- Background: "Plain light grey background, even soft studio lighting, no cast shadows, no ground line, no
  text, no labels."

The full prompt is in the sidecar
[turnaround-noline-1.png.json](../../art-src/brand/pec/round-d/turnaround-noline-1.png.json).

## 2. Palette

- The brand palette and its rules are in [palette.md](../brand/palette.md), with the scales in
  [palette.json](../brand/palette.json).
- In 3D, the material base colours are a little darker and more saturated than the 2D brand colours,
  because the light adds brightness.
- Use the material values below for 3D. Use the palette for 2D and UI.

| Material | Base colour (sRGB) | Roughness | Specular | Use |
|---|---|---|---|---|
| Mint | `#3dd4a7` | 0.65 | 0.18 | skin, head, ears, hair locks, eyelids (noise bump) |
| Cavity | `#219776` | 0.64 | 0.26 | inner ears |
| Nostril | `#137e65` | 0.64 | 0.26 | face dimples |
| Canvas | `#ffdab7` | 0.84 | 0.17 | apron, skirt, pocket, straps, bow, ties (noise bump) |
| Thread | `#e6b98c` | 0.86 | 0.26 | hem and pocket stitches (noise bump) |
| Berry | `#df0069` | 0.16 | 0.65 | glossy jam on the ear, brush tip |
| Fruit | `#da0064` | 0.36 | 0.24 | jam spills on the apron |
| Candy | `#ff5eab` | 0.22 | 0.25 | jam glaze |
| Shine | `#ffb8e3` | 0.15 | 0.18 | jam glaze and drop highlights |
| Cocoa | `#975339` | 0.46 | 0.26 | buttons |
| Brow | `#19372c` | 0.68 | 0.26 | eyebrows |
| Freckle | `#ff7c84` | 0.64 | 0.26 | blush |
| Lip / Smile | `#561428` | 0.76 | 0.04 | mouth (head mesh) |
| Tongue | `#ff627c` | 0.49 | 0.26 | tongue |
| Ivory | `#ffedd1` | 0.64 | 0.26 | tooth |
| Velvet | `#201b18` | 0.76 | 0.08 | eyes and eyelids, dark parts |
| IrisEye_L / _R | image textures `Eye_L`, `Eye_R` | 0.40 | 0.065 | eyes |
| Wood, Hair, Yellow, Rubber, Steel | `#9e4735`, `#914826`, `#ffb315`, `#ff7995`, `#c8c0b9` | 0.46 to 0.64 | 0.26 to 0.38 | pencil, brush, wrench |

All materials are Principled BSDF with metallic 0, coat 0, sheen 0 and subsurface 0. The values come from
`pec.blend` on 2026-12-17. If you change the file, update this table.

## 3. Shader and render settings

| Setting | Value |
|---|---|
| Engine | Cycles, 22 samples |
| Colour management | View transform Standard, look None, exposure 0 |
| Film | Transparent |
| Camera | Orthographic. The lights turn with the camera, so every view has the same light. |
| World | Colour `(0.19, 0.195, 0.21)`, strength 1 |
| Key light "Silk" | Area, 135 W, size 1.75, high front-left |
| Fill light "Bounce" | Area, 62 W, size 3.0, low right |
| Rim light "Edge" | Area, 85 W, size 2.5, high back |
| Catchlight "Spark" | Area, 17 W, size 0.38, right (eye highlights) |
| Subdivision | Levels 2 to 3 for render, as set on each part |
| Cloth | Apron, skirt and pocket use Solidify for thickness |

For export, the GLB uses lower subdivision. The studio lights, the fine surface texture and the rig
controls stay in Blender. NOTES.md has the export command and checks.

## 4. Sprites for the app (steps 6c and 6d)

- Render sprites from the rigged model in Blender with the settings in section 3. Do not use the GLB for
  sprites.
- The design doc's `render.py` settings still apply:
  - a fixed orthographic sprite camera, facing the character's front, 30 degrees above horizontal, the same
    camera as the room (owner, 2026-12-20; it was 15 degrees);
  - transparent film;
  - 384 pixels for the 1.4 m of a sprite square;
  - 60 frames per second (owner, 2026-12-22; it was 12 frames per loop at 12 fps).
- **Light:** use the 4-light rig, not "one shared key light".
- **Motion:** `blender/stage.py` makes every studio clip ([how to run it](../../tools/art/README.md#motion)).
  - A movement has weight: the hips go over the foot that carries, a crouch comes before a jump, and the knees take
    the landing.
  - Parts follow: the head leads a turn, and ears, hair, straps and the jam drop come later.
  - Feet do not slide. Hands touch what they work on.
  - No two characters share a gesture in `idle` and `mood`.
  - No jump: `stage.py --check` must pass for every clip and every cut.
- **Shadow:** each frame has its own soft shadow on the floor.
- The brand model keeps `Pec_Idle` at 24 fps for 8 seconds. The [studio copy](../../art-src/studio/producer/NOTES.md)
  has a separate 12-frame idle. Check the blink and the jam motion at 384 px.
- All [six studio rigs](../../art-src/studio/) have Idle, Working, Waiting, Done and a separate Blink action.
  Run each character's `build.py` to check the rig and render the four loops and the blink frame.

Rules from the first style check (owner, 2026-12-18):

- **One scale for all characters.** `render.py` uses one fixed orthographic scale and one ground line for
  every character, so a short character looks short and a tall one looks tall. A character must fit that
  frame in every frame of every loop; `render.py` stops if it does not. A change of the shared scale is a
  re-render of every character.
- **Blink.** Blinks are part of each clip, at uneven times, 2 to 6 seconds apart.
- **Working loops show contact.** A working loop shows one clear action in which the tool meets the prop or
  a surface (the brush dips into the palette, the fingers touch the keys). It reads in silhouette at
  192 points. No prop covers the face in any frame.
- **Head size.** The head, from the crown to the chin and without a hat, is 35 to 45% of the height, as in
  characters.md. Check it on the front rest view.
- **Per-character colours.** Each character keeps the shader values of section 2 and records its own base
  colours (brief hex, then material hex) in its `NOTES.md`, with the section 2 rule: a little darker and more
  saturated than the 2D colours.

## 5. Theme tokens

`theme.rs` reads these tables and `views/kit/` draws with them (owner, 2026-12-24). A test checks that each text has a
contrast of 4.5 or more on each ground.

- **Jam is the director:** the main button, their notes, their point in the game. One jam button on a screen.
- **Mint is the goblins** and what they do.
- **Ink is every edge:** 2.5 to 3 px, with a hard shadow of 4 to 6 px straight down. No blur, no gradient.
- **Wall, panel, cloth, wood:** the wall is rose by day and plum by night. Panels are paper, the notes are Pec's
  canvas apron, versions and games are jars on a wooden shelf.
- **Fonts:** Bagel Fat One for names and titles. Figtree for all other text, medium weight. Both are OFL 1.1.
- **Corners:** 15 px on a button, 24 px on a card.

`jam-text` is jam that can be read as small text. Jam itself is for areas, with white text on it.

```toml
[look.day]
wall = "#ffc4cd"
wall-2 = "#ffb3bf"
wall-3 = "#ffced5"
panel = "#fff6ec"
cloth = "#fde3c8"
stitch = "#c99263"
field = "#fffaf4"
line = "#251015"
shade = "#251015"
text = "#251015"
soft = "#6d4a50"
jam = "#d21560"
jam-text = "#a8014a"
mint = "#55e4ba"
twine = "#fbb36b"
wood = "#f0a45c"
wood-2 = "#c9783a"
dash = "#251015"
glass = "#ffffff66"

[look.night]
wall = "#32161e"
wall-2 = "#3d1c26"
wall-3 = "#38191f"
panel = "#43232c"
cloth = "#4d2a33"
stitch = "#96626a"
field = "#2b1219"
line = "#14060a"
shade = "#14060a"
text = "#fff1e2"
soft = "#dcb9b2"
jam = "#d21560"
jam-text = "#ff799a"
mint = "#55e4ba"
twine = "#fbb36b"
wood = "#8f5230"
wood-2 = "#63351d"
dash = "#b98a86"
glass = "#ffdcdc17"
```

GPUI Kit's own elements (text fields, switches, scroll bars) and the old screens use these:

```toml
[theme.light]
bg = "#ffc4cd"
surface = "#fff6ec"
surface-2 = "#ffb3bf"
border = "#c99263"
control-edge = "#251015"
text = "#251015"
text-muted = "#6d4a50"
control-off = "#a58b80"
control-knob = "#ffffff"
primary = "#005f4a"
on-primary = "#ffffff"
primary-soft = "#cef8e8"
accent = "#a8014a"
on-accent = "#ffffff"
highlight = "#d07a1e"
focus = "#d21560"

[theme.dark]
bg = "#32161e"
surface = "#43232c"
surface-2 = "#4d2a33"
border = "#96626a"
control-edge = "#b98a86"
text = "#fff1e2"
text-muted = "#dcb9b2"
control-off = "#7d565c"
control-knob = "#fff1e2"
primary = "#55e4ba"
on-primary = "#251015"
primary-soft = "#5a3540"
accent = "#ff799a"
on-accent = "#251015"
highlight = "#fbb36b"
focus = "#ff799a"
```

## Open

- Status colours (success, warning, error). See palette.md.
- A frame-time test of Cycles at 384 px, to set the sample count for sprite batches.
