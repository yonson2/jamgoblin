# Audio, the studio sound designer

Open [audio.blend](audio.blend) in Blender 5.3.1. Press Space to play. Press F12 to render.
The file includes Pec's four lights, the shared sprite camera, both painted eyes and the knit texture.

## Play and edit

Select `Audio_Rig`. Open the Action Editor in the Dope Sheet. Play frames 0 to 11 at 12 fps.
Frame 12 closes each action. If you change frame 0, copy its pose to frame 12.

- [Audio_Idle](renders/idle.mp4) takes one breath. The arms swing slightly.
  The ears and hair follow the head with a short delay.
- `Audio_Blink` adds one closed frame at frame 7. The app can swap it into the idle every 3 to 5 seconds.
  Keep all other frames identical to the idle.
- [Audio_Working](renders/working.mp4) has two beats per second. On frames 0 and 6 the head nods,
  the left toes come down and the right fingers tap the right headphone cup. On frames 3 and 9
  the hand pulls away and the toes rise. The left heel stays down.

Enable overlays to see the bones. In Pose Mode, insert keys on the controls you change.

- Use `Gaze` for both eyes. Set the `Blink` value on each pupil bone to 1 to close the eyes.
- Rotate `crest`, `fringe` and `nape` for the hair. Each ear has three bones from root to tip.
- The headphones are part of the outfit. The `headband` bone follows the chest.
  The `cup.L` and `cup.R` bones each carry a cup and a cushion. Keep them around the neck.
  If you change the right cup, check the hand on both beats.
- Rotate `hand.R` to change the palm angle. The finger names are `thumb`, `index`, `middle` and
  `little`. The toe names are `toe_big`, `toe_middle` and `toe_outer`. Each has a second bone
  with `_tip` before the side suffix. For example, select `index_tip.R` and press R, X, X
  to turn the end joint about local X. The other side uses `.L`.
- The left foot has rotation and position keys. Adjust both to keep the heel on the floor.
- Disable the `Under hoodie` mask on `Audio_Body` to edit the torso under the cloth.
  Enable it again before rendering.

## Rebuild and check

Run these commands from the repository root with Blender and FFmpeg on the path.
The build reads your saved edits. It replaces the four rest views, all four movies, their sidecars
and the temporary frames in `tools/art/out/render/audio`.

```sh
blender -b --factory-startup --python-exit-code 1 -P art-src/studio/audio/build.py
python3 tools/art/pilot.py audio
```

To reconstruct the model and actions from Pec, run the command below first.
It replaces `audio.blend` and its sidecar. Save a copy of manual edits first.

```sh
blender -b --factory-startup --python-exit-code 1 -P tools/art/make_audio.py
```

Then use [step 6d](#step-6d) to add Waiting and Done before rendering.


[build.py](build.py) checks 82 meshes with 18,330 quad faces and 73 bones. All meshes have UVs.
The bone weights sum to one with at most four weights per vertex. The script rotates each of the
28 finger and toe joints separately and checks that only its own digit moves. The bare head
measures 40.77% of the height from floor to crown.

The script compares poses at frames 0 and 12 and compares both idle actions outside the blink.
It checks the camera bounds at each frame. It tests the evaluated surfaces at rest, in all three
actions and in a reach from working frame 0 with a 12° forward bend and a 10° chest turn.
It tests the hands against the head and body, skin against the main garment panels and headphones,
sleeves against the pocket and headphones, and head against the hood and headphones.
It skips the wrist boundary in the hand test. A ray test checks that the headphones leave the face clear.

The fingers reach within 0.59 mm of the cup on both beats and move 56.31 mm away between beats.
The test also checks the left toe height on and between beats and both soles against the ground.
These tests cover the sampled poses. Repeat them after changes.

## Colour and shape

| Part | Brief | Material |
| --- | --- | --- |
| Skin | `#1fa98a` | `#09a87e` |
| Hoodie | `#c58137` | `#c3792e` |
| Headphones | `#004f3c` | `#004735` |
| Cushions, cords and embroidery | Cream | `#ffdcad` |

The hair uses `#005c47`, the inner ears use `#118668` and the cheeks use `#ff747c`.
Audio has no glossy jam detail.

Compare [front](renders/front.png), [left](renders/left.png), [back](renders/back.png)
and [right](renders/right.png) with [the approved sheet](turnaround.png).
The lower curls form a more compact mass to clear the band during the nod. The ears have a wider
inner cup and the cheeks have a sharper smile crease on Pec's cage. The fangs follow the front
key image. The side drawing puts a tooth at the upper lip. The cups sit a little lower and farther
forward to clear the jaw. The sleeves are shorter and the cuffs wider to let the wrist turn.
The knit is a bump map, so the ribbing has less relief. The calves taper less and the toes
are more distinct to keep the separate controls on the shared body.

## Build record

- Flipping Pec's tooth left a flat top and the teeth came through the lip. I made two tapered fangs,
  attached them to the jaw and moved their bases behind the lower lip.
- I rounded a ridge in the cheeks and moved a side curl that showed through the ear.
  The hood calculation reused a direction variable and stopped the cord builder. I gave the hood
  dip a separate name.
- The headphone band ended short of the pads. I extended the band and fitted the shoulders under it.
  The first nod brought the jaw into a cushion. I lowered both cups and moved them forward.
- The first wrist target exceeded the arm length. A closer target made the fingers cross the cup
  and the wrist cross the cuff. I adjusted the elbow path and cuff, tested wrist angles, then bent
  the index and middle fingers to meet the cup.
- The connected foot joint ignored the heel offset. I kept its parent, freed its position and
  corrected the rotation about the rounded heel. The toe test then found a 2.54 mm gap on the beat.
  I lowered the toe pads slightly and ran the test again.
- The torso showed through the hood and sleeves. The first mask left a gap under the chin in the
  full-size front view. I tapered the neck and kept its front surface down to the neckline.

## Pilot measurements

The run started on 2026-12-18 at 16:48:39 UTC and finished at 17:14 UTC.
The clock advanced by about 15 minutes during the final GPU approval and pilot check.
The pilot records about 11 minutes of active work. No token count was available.

| Front IoU | Left IoU | Back IoU | Right IoU | Idle seam | Working seam | Seconds per frame |
| --- | --- | --- | --- | --- | --- | --- |
| 0.929 | 0.877 | 0.922 | 0.879 | 0.67 | 0.92 | 1.29 |

All four rest views are transparent 1024 × 1024 PNGs. Both 384 × 384 movies run for one second
at 12 fps. Each has 12 distinct source frames. The renderer kept only `blink-07.png` for the
blink. The nod, hand release and toe lift are visible at 192 pixels. I checked the frame bounds
and the sidecar hashes for the model and all six previews.

## Step 6d

Select `Audio_Rig` in the Action Editor. Play frames 0 to 11 at 12 fps.
Frame 12 closes each action.

- [Audio_Waiting](renders/waiting.mp4) looks at the viewer, shifts weight and waves the left hand.
- [Audio_Done](renders/done.mp4) crouches, hops with both fists up and settles by frame 11.
  Both feet leave the ground on frames 3 to 9.

The saved rig includes both actions. Edit the arm, hand and finger keys in Pose Mode.
When switching actions manually, return to frame 11 of Done first. Blender can retain the
finger angles on channels that have no keys in the earlier actions.

To add these two actions again after rebuilding the original rig,
run the first command below. It replaces only Waiting and Done in the saved file.
To check the saved actions and render all four loops, run the second command.

```sh
blender -b --factory-startup art-src/studio/audio/audio.blend --python-exit-code 1 -P tools/art/blender/states.py
blender -b --factory-startup --python-exit-code 1 -P art-src/studio/audio/build.py
```

The first wave caught the ear and cuff. I lowered the hand and tilted the palm forward.
The raised sleeves touched the headphone band. I bent the elbows more during the hop.
The first hop left a small rounding error on unkeyed fingers. I reset the rotations to the
identity quaternion. I compared the saved actions with the approved file. The keys, handles,
interpolation and all bone matrices match for Idle, Blink and Working on frames 0 to 12.
The build checks both new loops for closure, foot height, collisions and camera bounds.
The six-character pass ran on 2026-12-19 from 04:38 to 04:55 UTC. No token count was available.

The seam ratio is 0.88 for Waiting and 0.24 for Done. The hop ends with a short settling motion.
