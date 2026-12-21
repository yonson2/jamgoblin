# Studio room

Built on 2026-12-20 in Blender 5.3.1. The owner approved the [key](key.png) and the 30° camera.
The owner approved the room on 2026-12-20, and it is installed in the app.

## Rebuild

Run from the repository root. The renderer uses FFmpeg for the PNG colour measurements and the cast preview.
The preview reads the existing 30° idle frames from `tools/art/out/render/<department>/idle/00.png`.

```sh
blender -b --factory-startup --python-exit-code 1 -P art-src/studio/room/build.py
blender -b art-src/studio/room/room.blend --python-exit-code 1 -P tools/art/blender/room.py -- --out tools/art/out/render/room --cast
blender -b art-src/studio/room/room.blend --python-exit-code 1 -P tools/art/blender/room.py -- --out tools/art/out/render/room --night --cast
python3 tools/art/install_sprites.py room
blender -b art-src/studio/room/room.blend --python-exit-code 1 -P tools/art/blender/jar.py
```

Omit `--cast` if you do not have the idle frames. The installer needs both room renders.
The evening pass adds the moon, stars and local lights in memory. It keeps the same camera and
character positions. Its wall and floor edge colours are `#756F84` and `#78625E`.
The last command renders the sidebar icon from the jam jar on Pec's table.

The build imports Pec's world, four lights and material templates. It removes the 24° turn of the reference
camera from the lights. It scales their distances and diameters by 12 and power by 144. The large light
sources keep the light even across the room. Direct light and the studio world keep the floor from tinting
the props orange. The blend file has no linked libraries.

## Layout and scale

The six groups of props follow the key. I reduced the furniture to fit the characters. I put the lower
sketch on a board on Story's desk and moved the candle and mug clear of the idle sprites. The power lead
ends in a plug inside the right margin.

| Area | Model | Height above floor |
|---|---|---|
| Art | Easel, paint stool and brushes | 1.176 m mast, 0.299 m seat |
| Second Opinion | Arcade cabinet, handheld and cartridges | 1.138 m cabinet, 0.379 m bench |
| Audio | Two monitors, synth, guitar | 0.547 m to the white keys |
| Story | Library, manuscript, candle and quill | 0.452 m desktop |
| Code | CRT with a small platform game, keyboard, mouse and lamp | 0.452 m desktop |
| Producer | Braided wool rug and a jar with a heart label | 0.350 m side table |

The wall meets the floor at row 260. The floor shader makes the board seams and the four patches of
sunlight. The app places each contact shadow at the active loop's feet. The floor and rug no longer
hold fixed shadows at the idle positions. The candle sits farther back to leave room for Story.
The wall and floor fade to the median colours of the key at both side edges.

## Colours

Base colours use sRGB. Only the jam uses Pec's glossy Berry material.

| Surface | Material hex |
|---|---|
| Plaster, maple boards, wool | `#FFEBE2`, `#BF8151`, `#E39B34` |
| Chestnut, honey, toast, cocoa | `#A55530`, `#BC6B39`, `#EAB17A`, `#975339` |
| Canvas, ivory | `#FFDAB7`, `#FFEDD1` |
| Plum, rose, melon, heather | `#652440`, `#9B2B50`, `#E67969`, `#885387` |
| Slate, smoke | `#332E42`, `#625365` |
| Marigold, straw, yellow | `#FFB12D`, `#FFD175`, `#FFB315` |
| Eucalyptus, sky, dusk, meadow | `#397D7C`, `#94C9EF`, `#3866BD`, `#72A866` |
| Berry | `#DF0069` |

For the app, the measured means of the outer 16 columns are **WALL `#FDE8DD`** and **FLOOR `#E8A879`**.
Both sides gave the same means. See `tools/art/out/render/room/render.json`.

## Checks and run record

- The orthographic frame spans 7.466667 m. All six empties project to the manifest anchors minus
  19.2 px in Y, within 0.01 px. The world origin projects to (512, 580.8).
- The renderer checks the eight corners of each evaluated object box. If any corner is nearer than
  the feet, the projected box must clear the 192 × 192 sprite and the 220 × 60 label.
  The low rug counts as floor under the producer. The top 100 rows and outer 16 columns clear all props.
- In separate tests the renderer stopped for a moved spot, an obstruction in the sprite area, an
  obstruction in the label area, a raised window, a cable in the side margin and a moved wall.
- I inspected all six character files and the preview. Only pixels within the six sprite boxes changed
  between the background and preview. Both files are 1024 × 768 opaque RGB. All three sidecar hashes match.
- Cycles used 22 samples, Standard view, no look and zero exposure. The final background took 10.20 s.
  Active work took about 14 minutes. No person had to change the model, scripts or renders.
- No known clearance issues. The preview shows idle frame 00. App installation and review in the live
  UI remain with the owner and Claude after approval.

## 2x render (Claude, 2026-12-20)

The owner approved the room and asked for a sharper one. `room.py` now renders 2 pixels per room pixel
(`PIXELS`), so `background.png` is 2048 × 1536. The checks and the layout still use 1024 × 768 room pixels.
The edge colours did not change. `install_sprites.py room` installed it, and the app's `WALL` and `FLOOR` use
the colours above.
