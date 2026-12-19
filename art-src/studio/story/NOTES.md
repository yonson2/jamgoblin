# Story

Open [story.blend](story.blend) in Blender 5.3.1. Press Space to play. Press F12 to render.
Select `Story_Rig` and open the Action Editor. Use frames 0 to 11 at 12 fps.
Frame 12 copies frame 0. Keep it outside the playback range.

- [Story_Idle](renders/idle.mp4) takes a breath. The ears and hair follow the head.
- `Story_Blink` closes the eyes on frame 7. All other frames match the idle.
- [Story_Working](renders/working.mp4) reads with the book in the left hand. The right fingers lift the page on frames 1 to 5.
  The page falls onto the other stack by frame 8. It returns flat to the first stack on frame 11.
- [Story_Waiting](renders/waiting.mp4) shifts weight and waves the left hand at the viewer.
- [Story_Done](renders/done.mp4) crouches, raises both fists, hops and settles by frame 11.

## Controls

Enable overlays. Enter Pose Mode and key the controls you change. Move `Gaze` to aim both eyes.
Set `Blink` on both pupil bones to 1 to close them. Each ear has three bones.
Rotate `bun`, `quill`, `curl.L`, `curl.R` and `scarf` for the secondary motion.
The `book` bone follows the chest. The `page` bone pivots at the spine of the book.
The prop scale is zero outside Working. At rest the prop sits beside the body.
Disable the `Under clothes` mask on `Story_Body` to edit the torso. Restore it before rendering.

Rotate `thumb`, `index`, `middle`, `little`, `toe_big`, `toe_middle` and `toe_outer` on local X.
Each has a second joint. For example, use `index.R` and `index_tip.R` for the right index finger.
Use `.L` for the left side.

## Rebuild and check

Run these commands from the repository root with Blender and FFmpeg on the path.
The build reads your saved edits. It replaces the eight previews, their sidecars and the frames
in `tools/art/out/render/story`.

```sh
blender -b --factory-startup --python-exit-code 1 -P art-src/studio/story/build.py
python3 tools/art/pilot.py story
```

To recreate the model from Pec, run this command before the build. It replaces the Blender file
and its sidecar. Save a copy of manual edits first.

```sh
blender -b --factory-startup --python-exit-code 1 -P tools/art/make_studio.py -- story
```

The model has 80 meshes, 19,395 quad faces and 74 bones. The head measures 35.40% of floor to bare crown.
[build.py](build.py) checks UVs, normalized weights, the four-weight limit, all 28 separate finger
and toe joints, the five actions, camera bounds, foot height and loop closure. It compares the
idle and blink keys. It tests the posed hands against the body and head, the skin against the
main garment panels, and each prop against those surfaces. It repeats the contact tests with
a 12° forward bend and a 10° chest turn. Camera rays check the eye and mouth centres.
The left hand stays within 1 mm of the book. The right hand comes within 1.3 mm of the moving page
on frames 1 to 5.
These checks use the sampled poses. Repeat them after edits.

## Materials and shape

| Part | Brief | Material |
| --- | --- | --- |
| Skin | #4fbfa6 | #39bd9c |
| Cape | #d9a441 | #d99b2a |
| Tunic | #f6ebe0 | #f6e1ca |
| Scarf | #08896b | #007e61 |
| Hair | Dark teal | #004f4b |
| Book, paper and ribbon | Prop sheet | #006753, #ffebc9, #ed6833 |

Compare [front](renders/front.png), [left](renders/left.png), [back](renders/back.png)
and [right](renders/right.png) with [the approved sheet](turnaround.png).
Both ends of the quill show from behind, as requested. The bun is wider and the feather sits
flatter to show the shaft. The side curls are thicker. The eyes and toes are rounder on the
shared cage. The sleeve ends and shoulder cape are shorter to clear the hands. The scarf
hangs farther forward to clear the tunic. Its knit uses a bump map. The glossy fingerprint
on the left cape panel is the only jam detail.

## Build record

- The tongue crossed the lip in profile. I moved it back into the smile.
- The wrists crossed the sleeves and mantle. I shortened the openings and changed the elbow path.
- The cover cut through the left palm. I tilted the hand down and moved the wrist.
  I changed the right finger angles and timing until the page cleared the fingers during release.
- The sleeves caught the ears on the hop. I moved the raised arms forward.
- The first descent repeated three poses from the ascent. I delayed the ear motion and added a check for repeated poses.
- The feet sank during the crouch. I freed their location controls and offset the vertical motion.

## Measurements

| Front IoU | Left IoU | Back IoU | Right IoU | Idle seam | Working seam | Waiting seam | Done seam | Seconds per frame |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0.890 | 0.823 | 0.889 | 0.842 | 0.75 | 1.04 | 1.17 | 0.18 | 1.72 |

Both characters shared a build session. It started on 2026-12-18 at 17:21 UTC.
The first complete renders finished by 17:39 UTC. The clock advanced during the two GPU
checks. Review resumed on 2026-12-19 at 04:37 UTC. No separate token counts were available.
The final six-character pass ran from 04:38 to 04:55 UTC. The two passes shared about 35 minutes of active work.
