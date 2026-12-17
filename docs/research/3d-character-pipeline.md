# What we learned from modelling Pec

On 17 December 2026 we chose [Round D, sheet 1](../../art-src/brand/pec/round-d/turnaround-noline-1.png) as the 3D reference. Use the [editable Blender model](../../art-src/brand/pec/3d/turnaround/pec.blend) for changes. The [export notes](../../art-src/brand/pec/3d/turnaround/NOTES.md) explain how to reproduce the previews and GLB.

| Scripted v2 | Cleaned scan | Outlined draft | Current model |
| --- | --- | --- | --- |
| ![Scripted Pec with a thin ear and flat crest](pec/bpy-v2.png) | ![Scan with soft hair and a flat hand](pec/scan-clean.png) | ![Outlined Pec with a broad face](pec/pec-toon.png) | ![Pec with soft shading and cupped ears](../../art-src/brand/pec/3d/turnaround/renders/quarter.png) |

These are the original three-quarter renders. The angles and lighting vary. Look at the ear thickness, the hair above the eyebrows, the fingers and the gap between the tools and the pocket.

## What changed our approach

- **Choose the reference first.** We spent a full pass refining the ink outline from the concept art. Round D called for soft shadows and no outline. Now we check [all four renders](../../art-src/brand/pec/3d/turnaround/turnaround.png) against one approved sheet.
- **Check the side early.** The Meshy scan scored 0.938 for overlap with the front silhouette. Its depth was only 14% of its height. A profile render exposed the problem immediately.
- **Keep the parts that work.** The scan captured the overall volume. Its hands and drip still needed work. The current model reuses the earlier rig, eye textures and parts of the mesh. We shaped the face in profile, built cupped ears and gave the hair, fingers and bow their own volume.
- **Check where parts meet.** The wrench looked fine from the front. At an angle the handle barely touched the head. We extended the handle into the head and fitted the hem stitches to the skirt surface.
- **Check the exported file.** Blender can hide differences in subdivision, materials and rig constraints. Render the imported GLB in the same light and pose before delivery.

The current profile still differs from the drawing around the smile and ears. The reference shows more of the tongue from the side. The two profiles also show the hands lower than the front view. We changed the arm pose for those renders. The detailed reviews below cover the earlier builds only.

## A fault the turnaround missed

The wrench passed through the bib when Pec leaned forward. The pocket followed the hips while the bib followed the torso. We moved the pocket bone under the spine. The three tool bones still follow the pocket.

| Before | After |
| --- | --- |
| ![The strap covers the wrench head](pec/pocket-before.png) | ![The wrench stays in front of the bib](pec/pocket-after.png) |

Both images show the imported GLB. To repeat the test from the rest pose, bend the spine 12 degrees forward and turn the chest 10 degrees. Check the wrench head, the pencil and the brush against the bib. Test larger movements separately.

## Which agent built the current model

The owner built the current model in a separate run with **GPT-6.3 Astra at high effort**:
- about 1 hour 44 minutes of work;
- about 806,000 new tokens.

The money cost was not recorded. Astra did not start from zero. It had Round D sheet 1, the earlier rig, the
eye textures and parts of the earlier meshes.

| Route | Agent | Agent time | Result |
| --- | --- | --- | --- |
| Scripted v2, 3 rounds and 2 reviews | Fable 5.2, high effort | about 3.3 h | 4/10 in the independent review |
| Cleaned scan | Fable 5.2, high effort | about 7.5 h | 5/10 in the independent review |
| Current model | GPT-6.3 Astra, high effort | about 1.7 h | Accepted by the owner. Face rig, 52 bones, 8 s idle loop |

- **The owner judged Astra better at 3D modelling.** It produced the accepted model in a quarter of the time
  of the cleaned scan, and it went further: a face rig and an idle loop.
- **This is one data point, not a controlled test.** The runs had different inputs: Astra started from the
  earlier drafts. The result had no independent review on the same checklist.
- **For step 6c:** the design doc plans to compare Claude Code (Opus 5.5) and Codex (GPT-6.3 Astra) on the
  Blender scripts. This run is the first evidence for Astra. The owner decides at step 6c whether to run the
  full comparison or pick Astra directly.
- **For the product's agent roles:** Blender modelling and rigging is a separate role from coding. Pick its
  model by a test on a real character, not by a general coding benchmark.
- **Triangle count:** the GLB has 143,936 triangles, about 2.5 times the 60k budget of the earlier builds.
  This is fine for offline sprite renders. A real-time game asset needs a lighter export.

## For the next goblin

1. Start with Pec's body and rig. Set the new character's proportions against one approved sheet. Check front, both sides, back and three-quarter views before adding clothing.
2. Fit each new costume to the body. Test a reach and a bend while checking straps, fingers, pockets and props.
3. Keep the current source, export and reference in Git. For each distinct failed approach, keep one small preview and record what failed, what fixed it and how to check it. Skip near-identical iterations.

The local archive `../jamgoblin-archives/pec-drafts-2026-12-17.zip` sits outside the repository. It contains the older models, original scripts, reviews and handoff. Extract it into an empty folder to inspect the drafts. It includes a SHA-256 manifest. The active model has no dependency on that archive.

## Earlier experiments

The following log records the original tests. The named drafts and review files belong to the archive. The original cost records are in [spend.json](../../art-src/brand/pec/spend.json).

<details>
<summary>Show the original measurements, review scores and modelling notes</summary>

## Why this test

Jam Goblin will make 3D characters for users' games (design doc, step 6c pilot). We used our own mascot as a
real test case. The goal: learn which route gives a character that a professional 3D artist would accept,
at what cost, and how an agent can check the result.

## Summary

- A single front image is not enough. Every route guessed the side and the back, and each guess failed in
  its own way: a flat relief (Meshy), an invented tail (Seed3D), thin card ears (Tripo, Fable).
- Front silhouette IoU is a weak metric. Meshy scored 0.938 while it was almost flat. Checks must cover
  front, side, back and 3/4, and a vision critic must look at the renders.
- Tripo H3.5 was the best image-to-3D service: IoU 0.974, 58k triangles, $0.65, 159 s.
- A Fable 5.2 agent that writes bpy can build a clean toon character for $0 in about 100 min, with real
  cel shading, an ink outline and named parts. Its first build was not rig-ready and looked amateur from
  the side.
- A turnaround sheet ($0.04) plus Tripo multiview ($0.65) fixed the back and the jam side, and raised the
  back IoU from 0.837 to 0.967. Side and back views must come from a reference, not from the model's guess.
- No route gave a pro-quality model. The scans have thin card ears, baked-in outline stripes and triangle-soup
  topology. A studio would use a scan as a sculpt and build clean topology over it (retopology).
- Final result after 3 overnight builds: no build is studio accept. An independent review gave the cleaned-up
  scan 5/10 and the scripted build 4/10. The scan wins on likeness (8 in every view). The scripted build wins
  on topology, hands, props and the toon look. The recommended route is a hybrid: the scan's volumes with the
  scripted cage, rig, hands, props and toon shader.

## Setup

- Input: one front A-pose image made with GPT Image 2.6 from the picked concept (`round-b/pec-apose-front-v2.png`).
- Shared check: each GLB rendered in Blender 5.3.1 with one orthographic camera (front, 3/4, side, back,
  1024 px, transparent).
- IoU: reference mask = pixels more than 40 (RGB sum) from the grey background; render mask = alpha > 20;
  both cropped to the bounding box, scaled to 900 px height, centred.
- Costs: real costs from the OpenRouter response (`usage.cost`) and the fal usage API.

## Results, single front image

| Route | Front IoU | Triangles | Depth / height | Time | Cost | Main fault |
|---|---|---|---|---|---|---|
| Tripo H3.5 (`tripo3d/h3.5/image-to-3d`) | 0.974 | 58k | 0.39 | 159 s | $0.65 | Thin flat ears; painted, not cel, shading |
| Seed3D 3.0 (`bytedance/seed3d/v3`) | 0.945 | 300k | 0.41 | 127 s | $0.46 | Invented tail, blob on apron back, smeared jam |
| Meshy 7.5 (`meshy/v7.5/image-to-3d`) | 0.938 | 978k | 0.14 | 82 s | $1.20 | Almost flat relief |
| Fable 5.2, bpy by hand, 33 rounds | 0.917 (0.967 with outline) | 43k | 0.33 | ~100 min | $0 | Boxy head from the side, card ears, 4 split fingers, no rig or UVs |

## Results, turnaround sheet

Input: a 4-view sheet (front, Pec's left, back, Pec's right) from GPT Image 2.6 with the A-pose as reference
(`round-c/turnaround-1.png`), cut into 4 squared views (`round-c/views/`). IoU below is against the sheet
view at the same angle, for every model, so the columns compare directly.

| Route | Front | Side | Back | Triangles | Cost | Eye check |
|---|---|---|---|---|---|---|
| Tripo H3.5 multiview, outline-free sheet (`round-d/`) | 0.967* | 0.898* | 0.957* | 80k | $0.65 | No stripes or ridges, soft toy-like volumes, thicker hanging ears, correct back and jam side. Still triangle soup, no UVs or rig |
| Tripo H3.5 multiview (`tripo3d/h3.5/multiview-to-3d`) | 0.972 | 0.889 | 0.967 | 77k | $0.65 | Correct back (crossed straps, bow, no tail), jam on the correct ear. Thin card ears; sheet outlines baked in as dark stripes |
| Seed3D 3.0 with left/back/right inputs | 0.919 | 0.914 | 0.937 | 300k | $0.46 | No tail now; dark grey shapes behind the apron and on the ear; yellow tooth |
| Tripo H3.5, 1 image | 0.846 | 0.740 | 0.837 | 58k | $0.65 | Side and back guessed |
| Fable bpy v1 | 0.833 | 0.757 | 0.827 | 43k | $0 | Boxy head from the side |
| Seed3D 3.0, 1 image | 0.844 | 0.571 | 0.827 | 300k | $0.46 | Invented tail |
| Meshy 7.5, 1 image | 0.831 | 0.388 | 0.820 | 978k | $1.20 | Flat relief |

\* Scored against the round D (outline-free) views, not round C.

Tripo's multiview order `[front, left, back, right]` means the character's left side (the camera on the
character's left, the character faces image left). The jam ear came out on the correct side.

## Findings

### Checks and metrics

1. Front IoU alone hides the worst faults. Use per-view checks (front, side, back, 3/4) against reference views.
2. A vision critic that did not build the model finds faults that the builder misses. The builder chases its own metric.
3. Normalise orientation before any check. Tripo with `orientation: align_image` returned the model turned 90 degrees.
4. Toon outlines: image-to-3D services bake the outline into the texture and the mesh. The bpy route uses an
   inverted hull, which the GLB leaves out. Compare both routes with and without the outline.

### Reference images

5. Say which side an asymmetric detail is on, from the character's point of view and from the image. "The same
   ear" gave jam on both ears.
6. A turnaround sheet (front, left, back, right in one image) from GPT Image 2.6 costs about $0.04 and keeps the
   views consistent. The views are drawings, not true orthographic projections: heights match, depth is approximate.
7. Outlines drawn in the reference become dark stripes on the scan, both in the texture and as thin ridges on
   the mesh. Ask for references without outlines when the target is 3D. A prompt for a "stylised 3D toon
   render, soft clay-like shading, no outlines or ink lines" (GPT Image 2.6, with the outlined sheet and the
   A-pose as references, $0.05) gave a clean sheet: thick cupped ears, apron folds, a deep pocket, crossed back
   straps and a bow, with the jam on the correct ear in all 4 views (`round-d/`). Add the outline back as a
   render effect in 3D.
8. Multiview did not fix the ears. Thin, drooping parts come out as cards in every scan. Plan to model them by
   hand or with a dedicated step.

### Video and other routes

9. The Higgsfield "glass head" method is not video-to-3D. It is a 3-view sheet plus a 360-degree orbit video,
   used as references by a Claude agent that writes bpy. The video adds one consistent guess of the back, not
   new information.
10. fal has no Gaussian-splat or video-to-3D endpoint. A splat is not a rig mesh in any case.
11. Video with camera control: `minimax/h3-max/camera-controls` (keyframed azimuth, $0.08/s at 768p). Kling 4.5
   has no camera control. Seedance 2.5 costs about $0.47/s.

### Cost tracking and scripts

12. Write the paid output to disk before you record the spend. A crash between the two lost 6 paid images.
13. fal returns no cost in the job result. Read it from the usage API after the job.

## Implications for Jam Goblin (step 6c pilot)

- Start every 3D character from a turnaround sheet, not one front image. Use multiview-to-3D, not
  single-image-to-3D.
- Treat the scan as a sculpt. A finished, riggable character needs a retopology, UV and rig step after it.
- Run a multi-view check and a separate vision critic agent on every generated model.
- Record cost per call from the provider's usage data.
- Keep the outline as a render effect, not geometry, and check models with and without it.

## Results, Fable bpy v2 (studio brief)

The brief asked for a studio-standard build: a quad cage with subdivision, loops at the face and joints, UVs,
a toon shader with an ink outline, a rig with weights and a pose test, props and the ear jam on their own
bones. References: the outline-free sheet, the prop-free sheet, and the Tripo scans as volume references.

- 14 passes, about 75 min of build time, $0. 49k triangles, 35 bones, UVs on every mesh, 8 painted maps.
- Its own scores: front 0.917 (against the A-pose), side 0.756, back 0.723.
- Self-assessment: "a solid, clean base mesh and blockout rig"; a studio would still redo the hands, hair and cloth.
- Independent art-director review (`art-src/brand/pec/3d/reviews/review_v2.md`): **needs a rebuild of
  parts, 5/10.** Hands 3, topology 3, apron 4, deformation 4. Top faults: the tools stand in front of the
  pocket, the hands read as fists, the tooth is a block outside the mouth, the hair is a flat slab with
  intersection lines, the wireframe shows no face loops (to be confirmed with a cage render). Good: eyes,
  front proportions, feet, palette, apron front, outline weight.

Findings:

14. The builder rated itself 6.5 to 7 in most areas; the critic gave 3 to 6. A separate critic with fresh
    context is necessary. Its targets are measurable (for example "tooth width about 12% of mouth width"),
    so the next pass can be checked.
15. bpy is strong at parametric form and weak at the last 20% done by feel: hands, hair flow and cloth.
    The builder's lessons (in `bpy-v2/NOTES.md`): define surfaces as functions and relax grids on them;
    compensate subdivision shrink by formula; measure with a registered camera; check rigs and UVs with
    metrics, because bone heat, cloth transfer and unwrap fail without errors; check the inverted-hull
    outline in every view, because it fills narrow gaps with ink.

### Fix round 1 and second review

- Fix round 1: 12 passes, about 50 min. The builder reported 9 of 15 items fixed and 6 partly fixed.
- Second independent review (`reviews/review_v3.md`): still **needs a rebuild of parts, 5/10.** Fixed: head
  width, arm taper, continuous straps, front tooth, tools inside the pocket, a hand-built cage with eye loops
  and limb rings, jar (7/10). Not fixed after 2 tries: the hair (3/10) and the hands (3/10).
- The critic found that its own round-1 target for the tools was stricter than the master, so the tools
  became stubs. Critic targets need a check against the reference before they go to the builder.
- The critic's advice: the hair needs a different method (Bezier locks with a round bevel, joined by a voxel
  remesh into one shell, then a clean cage). The hands need a box-modelled mitten cage (palm, one finger
  block, a separate thumb), not separate finger primitives. The other faults are fixable procedurally.

16. Repeating the same method does not fix a part that failed twice. After 2 failed rounds on one part, the
    pipeline must switch technique for that part, not tune parameters.
17. The props-and-idle prototype is gated on the review. The model did not pass, so it is on hold.

### Fix round 2

- 11 passes (27 to 37), about 72 min. Stopped after 2 passes with no visible gain.
- Both new methods worked:
  - Hair: Bezier locks with bevel and taper, joined by a voxel remesh, then a QuadriFlow cage. This gives one
    shell, round locks and a clean hairline. QuadriFlow runs headless. The cost: a dense mesh with no designed
    edge flow.
  - Hands: a box-modelled mitten (palm, one finger block, a thumb 35° off). It reads as a hand at once.
- Status of the 12 review items: 7 done, 5 partial.
- Weak points that stay:
  - hair topology, and the back of the hair reads as 3 lumps;
  - the far eye in 3/4 view has no skin margin;
  - head and neck are separate meshes;
  - bow folds are only paint.
- The builder's own score is 6/10: "usable as a stylised game asset draft".
- Size: 57,822 triangles (budget 60k), 37 bones. Shared-camera IoU front/side/back is .813/.747/.812.
  Round 1 was .817/.797/.817.

18. IoU gave the wrong signal twice in this round. It fell when the hair got better and rose when the ears were
    wrong. Use IoU only as a gross check. Measure each feature on the evaluated mesh against its own target.
19. A coat on a bending part (jam on the ear) must use the same weights as that part. A rigid coat on its own
    bone showed dark stripes when the ear bent.

## Results, scan + cleanup route

- Input: the prop-free Tripo scan. An agent cleaned it up in Blender in about 7.5 hours, $0 extra.
- Method: QuadriFlow quad cage (7,150 quads, closed body), the colour baked from the scan at 4096 px,
  procedural mitten hands and tooth grafted on, a real open pocket, and the v2 props, ear jam and 37-bone rig
  moved onto the new body. Export: 57,212 triangles. Pose tests pass.
- IoU against the prop-free views is .938 / .890 / .939 (front/side/back). Against round C it is
  .870 / .831 / .879; v2 has .813 / .747 / .812 there.
- Faults: QuadriFlow flow (217 poles, no designed joint loops), small hands, a spiky ear jam, and the bow as
  relief that cannot move. In toon the back hair locks vanish, because scan shapes are made for soft light.
- QuadriFlow is not deterministic. A rebuild from the scan gives a new cage each time, sometimes with a fold.
  Keep the accepted cage as a file.

20. Do not repair scan hands, teeth or pockets. Cut them out and graft procedural parts.
21. Bake a world-position map and a hit mask with the colour. Then texture fixes are 3D rules, and misses are
    counted, not found by eye.
22. A scan copies the AI turnaround, not the master art (tooth, ear spread, apron stains). Check every
    scan-based build against the master, not only against the sheet it came from.

## Review of the scripted model and the cleaned scan

| Score (1-10) | Scripted (v2) | Scan + cleanup |
|---|---|---|
| Likeness front / 3/4 / side / back | 7 / 6 / 4 / 4 | 8 / 8 / 8 / 8 |
| Hair | 4 | 8 (toon 3) |
| Hands | 6 | 3 |
| Face | 6 | 7 |
| Ears and jam | 5 | 4 |
| Apron and props | 7 | 6 |
| Topology | 6 | 4 |
| Deformation | 6 | 5 |
| **Studio accept** | **4** | **5** |

- Verdict: the scan is the better base for the shapes. It is about one production round away; the scripted
  build is about two.
- Recommended route: a hybrid. Smooth the scan, then shrinkwrap the scripted cage onto it region by region.
  Model the hair (curve method) and the bow as separate meshes. Use the scripted hands, props, jam coat, UV
  painter, rig and toon shader.
- Recommended look: toon (cel and ink). It matches the lined 2D brand art, and a flat texture does not break
  when the engine light moves. Vinyl bakes light into the colour.
- Main risk: the scan is lumpy, and shrinkwrap fails in hair grooves. Plan a smoothing and sculpt pass first.
- The review's ranked fix list has 10 items, each with a measurable check.

23. The two routes fail in opposite ways. Generation gets the shapes right and the structure wrong. Scripting
    gets the structure right and the shapes wrong. For the product, generate the shapes and script the
    structure, then have an independent critic check both against the master art.

## Props and animation (planned after the rebuild)

- Build props (pocket tools, buttons) and effects (ear jam) as separate meshes, each on its own bone. Then
  they can move, leave the pocket, or export as their own GLB. In a scan they are fused into the body; cutting
  them out needs a prop-free sheet or a segment step.
- Animation has 3 layers of different cost:
  1. Rig and weights: the body bends cleanly. Checked by a pose test.
  2. Secondary motion: spring or jiggle bones on ears, jam, apron and tools. Gives most of the "not rigid"
     feel, automatic once set up.
  3. Main animation (acting): the hard part. Simple loops (idle, bounce) work as code curves. Expressive moves
     need preset libraries or text-to-motion (humanoid skeletons, may need retargeting for Pec's proportions)
     or hand keyframes with an art-director review. No library has typing, painting or the jar jump.
- Jam "fluid": for a game engine or the app, fake it with bone wobble, shape keys and a vertex-displacement
  shader with small drips. A real fluid simulation bakes to a heavy mesh sequence: use it only for
  pre-rendered video, such as the jar-jump intro.

</details>
