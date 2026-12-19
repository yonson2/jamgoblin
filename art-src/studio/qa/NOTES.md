# Second Opinion

Open [qa.blend](qa.blend) in Blender 5.3.1. Press Space to play. Press F12 to render.
Select `Qa_Rig` and open the Action Editor. Use frames 0 to 11 at 12 fps.
Frame 12 copies frame 0. Keep it outside the playback range.

- [Qa_Idle](renders/idle.mp4) takes a breath. The ears and beard follow the head.
- `Qa_Blink` closes the eyes on frame 7. All other frames match the idle.
- [Qa_Working](renders/working.mp4) lifts the glass to the right eye. The head and glass dip together on frame 6.
- [Qa_Waiting](renders/waiting.mp4) shifts weight and waves the left hand at the viewer.
- [Qa_Done](renders/done.mp4) crouches, raises both fists, hops and settles by frame 11.

## Controls

Enable overlays. Enter Pose Mode and key the controls you change. Move `Gaze` to aim both eyes.
Set `Blink` on both pupil bones to 1 to close them. Each ear has three bones.
The white tufts follow the ear tips. Rotate `beard` for the goatee.
The `glass` bone follows `hand.R`. The transparent lens has a slight blue tint and a short highlight.
It leaves the eye at its original size.
The prop scale is zero outside Working. At rest the prop sits beside the body.
Disable the `Under clothes` mask on `Qa_Body` to edit the torso. Restore it before rendering.

Rotate `thumb`, `index`, `middle`, `little`, `toe_big`, `toe_middle` and `toe_outer` on local X.
Each has a second joint. For example, use `index.R` and `index_tip.R` for the right index finger.
Use `.L` for the left side.

## Rebuild and check

Run these commands from the repository root with Blender and FFmpeg on the path.
The build reads your saved edits. It replaces the eight previews, their sidecars and the frames
in `tools/art/out/render/qa`.

```sh
blender -b --factory-startup --python-exit-code 1 -P art-src/studio/qa/build.py
python3 tools/art/pilot.py qa
```

To recreate the model from Pec, run this command before the build. It replaces the Blender file
and its sidecar. Save a copy of manual edits first.

```sh
blender -b --factory-startup --python-exit-code 1 -P tools/art/make_studio.py -- qa
```

The model has 53 meshes, 15,212 quad faces and 68 bones. The head measures 42.39% of floor to bare crown.
[build.py](build.py) checks UVs, normalized weights, the four-weight limit, all 28 separate finger
and toe joints, the five actions, camera bounds, foot height and loop closure. It compares the
idle and blink keys. It tests the posed hands against the body and head, the skin against the
main garment panels, and each prop against those surfaces. It repeats the contact tests with
a 12° forward bend and a 10° chest turn. Camera rays check the eye and mouth centres.
The right hand stays within 2 mm of the handle. The test checks the lens position over the eye
on frames 4 to 8. It also checks the tie knot and the jam drops on the cuff.
These checks use the sampled poses. Repeat them after edits.

## Materials and shape

| Part | Brief | Material |
| --- | --- | --- |
| Skin | #8fb5a5 | #84b29f |
| Hat and bow tie | #392529 | #342024 and #503131 |
| Waistcoat | #4a6274 | #405d75 |
| Shirt | #fef5ed | #ffecd9 |
| Brows, beard and ear tufts | White | #f7efe6 |
| Frame and handle | Prop sheet | #40272a and #86512e |

Compare [front](renders/front.png), [left](renders/left.png), [back](renders/back.png)
and [right](renders/right.png) with [the approved sheet](turnaround.png).
The chin has a flatter underside and the hat has a straighter brim. The nose hooks down a
little more in profile. The ear rims are thinner and the tufts turn outward. The shirt flares
at the hips to clear the legs. Its hem shows below the two points of the vest. The hands
and toes are rounder to keep the separate controls. Only the left cuff has glossy jam.

## Build record

- The first jaw looked too angular. I rounded the jowls. I moved the welts onto the vest surface.
- The first glass covered the nose. I changed the handle length, elbow path and wrist angle.
  The first lens produced noise. I used a transparent shader. I moved the rim past the pupil
  between frames and adjusted the thumb and fingers around the handle.
- The cuffs crossed the forearms. I changed their weights. The shirt clipped the legs during
  the weight shift. I widened the hem and narrowed the upper legs.
- The bow tie had a gap behind it. I extended the knot. A jam drop floated above the cuff.
  A second drop lifted during the wave. I set the drops deeper and added contact checks.
- The raised hand or sleeve touched the head during the wave and hop. I moved the arms forward.
- The first descent repeated three poses from the ascent. I delayed the ear motion and added a check for repeated poses.
- The feet sank during the crouch. I freed their location controls and offset the vertical motion.

## Measurements

| Front IoU | Left IoU | Back IoU | Right IoU | Idle seam | Working seam | Waiting seam | Done seam | Seconds per frame |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0.900 | 0.801 | 0.913 | 0.789 | 0.87 | 0.88 | 1.01 | 0.18 | 1.45 |

Both characters shared a build session. It started on 2026-12-18 at 17:21 UTC.
The first complete renders finished by 17:39 UTC. The clock advanced during the two GPU
checks. Review resumed on 2026-12-19 at 04:37 UTC. No separate token counts were available.
The final six-character pass ran from 04:38 to 04:55 UTC. The two passes shared about 35 minutes of active work.
