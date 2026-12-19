# Pec, the studio producer

Open [producer.blend](producer.blend) in Blender 5.3.1. Press Space to play. Press F12 to render.
This is a studio copy of [Pec](../../brand/pec/3d/turnaround/pec.blend).
The brand file keeps its eight-second animation and the original meshes and materials.

## Actions and controls

Select `Producer_Rig` in the Action Editor. Play frames 0 to 11 at 12 fps.
Frame 12 repeats frame 0. Keep it outside the playback range.

- [Producer_Idle](renders/idle.mp4) takes a breath. The ears and jam drop follow the head.
- `Producer_Blink` adds a single blink on frame 7. The other frames match Idle.
- [Producer_Working](renders/working.mp4) cradles the open jar with the left arm.
  The right hand moves the spoon around the jar once. The eyes follow the work.
- [Producer_Waiting](renders/waiting.mp4) shifts weight and waves the left hand.
- [Producer_Done](renders/done.mp4) crouches, hops, raises both fists and lands by frame 11.

Turn on overlays and enter Pose Mode. Move `Gaze` to aim both eyes. Set `Blink` on each pupil
bone to 1 to close the lids. Rotate `ear_1.L`, `ear_2.L` and `ear_3.L` to pose the left ear.
Use `jam_3.L` for the tip of the drop. The `jar` and `spoon` bones follow the chest.
Both props have zero scale outside Working. At rest they sit beside the body.
If you move a prop, key its hand and arm with it. Keep the bowl inside the jam.

Use local X to curl each finger and toe. For example, rotate `index.R` and `index_tip.R` for
the right index finger. Each side has a thumb, index, middle and little finger and three toes.
See [Pec's controls](../../brand/pec/3d/turnaround/NOTES.md) for all names.

## Rebuild

Run this command from the repository root with Blender and FFmpeg on the path.
It checks the saved file and replaces the eight previews, the sidecars and the frames
in `tools/art/out/render/producer`.

```sh
blender -b --factory-startup --python-exit-code 1 -P art-src/studio/producer/build.py
```

To reconstruct the studio file from Pec, run this command before the build.
It overwrites the studio copy. Save any manual edits first.

```sh
blender -b --factory-startup --python-exit-code 1 -P tools/art/make_producer.py
```

## Shape and materials

Compare the [front](renders/front.png), [left](renders/left.png), [back](renders/back.png)
and [right](renders/right.png) views. These views use the same rest pose and hide the jar and spoon.
The original brand sheet lowers the arms in profile. The studio camera uses the common scale
and ground line for all six characters.

| Part | Reference | Material |
| --- | --- | --- |
| Skin | Pec Mint | #3dd4a7 |
| Apron | Pec Canvas | #ffdab7 |
| Ear jam | Pec Berry | #df0069 |
| Pot and filling | Berry jam | #da0064 |
| Rim and tie | Canvas and yellow | #ffdab7 and #ffb315 |
| Pixel heart | Ivory | #ffedd1 |
| Wooden spoon | Cocoa | #975339 |

The jar uses the [jar design](../../brand/pec/round-b/jar-front.png) with the lid off for stirring.
At 192 pixels the single pixel heart identifies the jar. I left out the small star and controller
and kept the pot matte. The ear and pocket tools keep Pec's existing materials.

## Build record

The studio copy has 35 meshes, 20,714 quad faces and 80 bones. The bare head measures 38.66%
of the height to the crown. The checks cover UVs, normalized weights, the four-weight limit,
each of the 28 digit joints, frame bounds, loop closure, the floor, the blink and a reach with
a 12° forward bend and a 10° chest turn. Camera rays check the eye and mouth centres.

The original straps, sash and skirt intersect the torso at their seams. The build checks these
against hands and props. It checks the other main apron panels and pocket tools against the body.
On every working frame each hand comes within 2 mm of its prop. The spoon intersects the filling
and clears the rim and pot. Repeat the checks after edits.

- The first wrist target exceeded the arm length. I moved the shoulders forward and adjusted
  the elbow and wrist paths. The first hand position also crossed the apron buttons.
- The first rim closed the pot. I opened the centre and shortened the handle to clear the smile.
- The jar crossed the pocket. I moved it forward and adjusted the left palm.
  I lowered the pencil in its pocket to clear the right forearm.
- The spoon caught the rim. I changed the circle and the shaft angle.
  The contact test checks the material at each intersection.
- The first build command used the Story and Second Opinion generator. I switched to
  `make_producer.py`.

The six-character pass ran on 2026-12-19 from 04:38 to 04:55 UTC. No token count was available.

The seam ratio is 1.10 for Waiting and 0.24 for Done. The hop ends with a short settling motion.
Idle measured 0.83 and Working measured 1.13. Cycles took 3.17 seconds per frame during the parallel render.
