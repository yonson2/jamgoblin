# Step 6c pilot: results

* **Date:** 2026-12-18
* **Status:** done. All 3 characters are approved. The pipeline goes ahead to step 6d.

## Pipeline

1. `tools/art/image.py`: one key image per character (2 candidates, the owner picks one), then a turnaround
   sheet from the picked key image. Model: `openai/gpt-image-2.6-sunburst` through OpenRouter.
2. `tools/art/views.py` cuts the sheet into 4 views at one scale. The owner approves the sheet.
3. Codex on GPT-6.3 Astra, high reasoning effort, builds the model, the rig and the 2 loops in Blender from the
   4 views and [codex-brief.md](codex-brief.md), starting from Pec's body and rig. The owner runs Codex.
4. `tools/art/blender/render.py` renders the sprite frames: 384 × 384, 12 frames per loop, the approved
   sprite camera (orthographic, front, 15 degrees above horizontal).
5. `tools/art/pilot.py` measures the result. The owner rates the model and the loops on a review page.

No image-to-3D, rigging or motion-clip service is used.

## Acceptance rule (design, Verification Plan)

The pipeline goes ahead only if at least 2 of the 3 characters each get 2 approved loops, with 2 or fewer
human fixes, at most 2 hours of agent time for each model and rig, at most 1 hour of agent time per loop,
and within the $40 cap. A human fix is one hand edit by the owner or the implementer to a mesh, rig, script or
frame before the loop is approved.

## Result

The pipeline passes the acceptance rule: 3 of 3 characters have 2 approved loops (2 are needed).

| Rule | Art | Audio | Code |
|---|---|---|---|
| 2 approved loops | Yes | Yes | Yes |
| 2 or fewer fixes | 2 agent edits (Fable) | 0 | 0 |
| At most 2 hours of agent time for model and rig | Yes (Codex 28 minutes for all) | Yes | Yes |
| At most 1 hour of agent time per loop | Yes | Yes | Yes |
| Within the $40 cap | $1.83 for all 3 | | |

Cost per approved loop: $1.83 / 6 loops, about $0.31 of API spend, all for images. Codex and Fable ran on
subscriptions. Agent time per approved loop: about 101 minutes / 6, about 17 minutes.

Choices recorded by the owner on 2026-12-18: the pipeline above; one shared sprite scale; the idle without a
blink plus a blink action; a 72 MiB sprite budget; one jam touch per character, props included; working loops
show contact and keep the face clear (style.md section 4). Fable may make small scripted fixes to a Codex
build; Codex still builds the models. Code and Audio keep the A-pose arms in their idle: the owner approved
them as built.

## Metrics

IoU is the overlap of the model's rest pose silhouette with each turnaround view (1.0 is a full match). The
seam is the motion from frame 11 to frame 0 over the mean motion between neighbouring frames: near 1 or below is
a clean loop, much more than 1 is a jump.

| Character | IoU front | IoU left | IoU back | IoU right | Seam idle | Seam working | Render s/frame | Agent minutes (model, rig, loops) | Human fixes |
|---|---|---|---|---|---|---|---|---|---|
| Art | 0.898 | 0.851 | 0.880 | 0.820 | 0.77 | 0.93 | 1.45 | 28 (Codex) + 12 + 34 (Fable: idle arms, style fixes) | 2 agent edits, see Art notes |
| Audio | 0.929 | 0.877 | 0.922 | 0.879 | 0.67 | 0.92 | 1.27 | 11 (Codex, active; 16:48 to 17:14 UTC) | 0 |
| Code | 0.835 | 0.848 | 0.826 | 0.851 | 0.73 | 1.09 | 1.62 | 16 (Codex, active; 12:08 to 16:47 UTC with a pause) | 0 |

Reference: Pec, built in the same way before the pilot, scores 0.927, 0.865, 0.911 and 0.868 with the same tool.

## Cost

Images only. Step 6c spend: $1.83 of the $40 cap, for the key images, the turnarounds and the prop sheets of
all 3 characters (about $0.61 for each character). Codex runs on the owner's subscription, with no API spend.

## Owner ratings

| Character | Model | Idle | Working | Notes |
|---|---|---|---|---|
| Art | Approved | Approved | Approved | Owner, 2026-12-18: idle arms could be more natural; approved after the Fable arm edit. Approved again after the style fixes, with a 1-frame blink. |
| Audio | Approved | Approved | Approved | Owner, 2026-12-18: approved as built. |
| Code | Approved | Approved | Approved | Owner, 2026-12-18: approved as built. |

## Notes by character

### Art

- Codex built the model, the rig and both loops in about 20 minutes, then revised the hands and feet in about
  8 minutes. It ran `render.py` and `pilot.py` itself. Its record is in
  [art-src/studio/art/NOTES.md](../../art-src/studio/art/NOTES.md).
- Differences from the sheet: the skin is more saturated, the ears hang over the face in the side views, and
  the beret sits lower. The rest pose keeps Pec's joint loops, so the fingers are more curled.
- The idle arms stayed in the A-pose. The owner asked for a test: a Fable 5.2 agent (high effort) edited only
  the idle arms, through the script `tools/art/blender/art_idle_arms.py`, in about 12 minutes with 3 trials.
  The elbows now bend, the palms turn in, the hands hang at the wrist, and the arms sway a little with the
  breath. The arms could not move closer to the body without a mesh change: the smock is wider at the hem
  than at the shoulders. `build.py` passes, and the working loop and the rest pose are unchanged. This is the
  first evidence that a Claude model can make a small, checked animation edit. The design still keeps Claude
  models out of 3D builds. Open: whether this edit counts as a human fix, because an agent made it.
- The first style check scored the loops 6/10 and found: a blink every second (the 1 s idle loops), no shared
  scale between characters, a working loop with no contact and the brush over the mouth, and a second jam
  touch on the palette. The owner chose the fixes, now rules in style.md section 4. A second Fable run (34
  minutes, script `tools/art/blender/art_style_fixes.py`) moved the blink to `Art_Blink` (1 closed frame), made
  the brush dip into the palette and stroke out to the side with the face clear, and made the palette paint
  matte. `build.py` passes and has 3 new checks: face clear, brush meets paint, only the pocket jam is glossy.
  The dip is small at 192 points: it reads by colour, not in silhouette, because the arms are short.
- Trial in the app (not committed): Art's loops in the studio screen read clearly on light and dark, at the
  same height as the placeholders, with the feet on the anchor.
