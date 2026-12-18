# Pec in 3D

Edit [pec.blend](pec.blend) in Blender 5.3.1. Git LFS stores this file and [pec.glb](pec.glb). The Blender file contains the rig, lights, camera and both eye textures. Press F12 to render. Turn on viewport overlays to see `Pec_Rig`.

Compare [the four views](turnaround.png) with [Round D, sheet 1](../../round-d/turnaround-noline-1.png). The front and back use the rest pose. The two profiles lower the arms and turn the wrists. All views use the same mesh. Pec faces along negative Y. The jam is on Pec's left ear.

## Play and edit the idle

[Watch the preview](pec-idle.mp4) or play `Pec_Idle` in Blender or a GLB viewer. The loop lasts eight seconds. Blender plays frames 1 to 192 at 24 fps. Frame 193 repeats frame 1 for export.

Select `Pec_Rig` in Pose Mode. Pause playback before you edit. Insert keyframes to keep your changes.

- Each finger and toe has two joints. Rotate the first bone to bend the root. Rotate the tip bone to
  bend the end. For example, use `index.R` and `index_tip.R` on the right hand. Use `toe_big.L` and
  `toe_big_tip.L` on the left foot. The other names are `thumb`, `middle`, `little`, `toe_middle` and
  `toe_outer`. Rotate on local X to curl. Each digit can also spread sideways.
- Move `Gaze` across or up to point both eyes. Rotate `pupil.L` or `pupil.R` to adjust one eye.
- Set the pupil bone's `Blink` property from 0 (open) to 1 (closed). Move `brow.L` and `brow.R` to adjust the expression.
- Rotate `jaw` around its local X axis to open or narrow the grin. Move `smile.L` and `smile.R` to lift each corner. The tooth stays on the upper jaw.
- The `tongue` bone follows the jaw. Pull it back as the jaw rises to keep the tip behind the lower lip. Compare the wide grin at frame 37 with the smaller smile at frame 123.
- The jam trails the ear, stretches and settles. The loop stores this motion as keyframes on `jam_ref` and `jam_3.L`. If you change the ear motion, adjust these keys too. The GLB has no live fluid simulation.

## Export and check

Save your edits in Blender. Run this command from the repo root. It regenerates the PNGs and the GLB and leaves the Blender file unchanged.

```sh
blender -b --factory-startup --python-exit-code 1 -P art-src/brand/pec/3d/turnaround/build.py
```

The script checks the quad faces, UV maps and bone weights. It moves each finger and toe joint alone and checks the other tips stay still. It imports the GLB and checks the joint hierarchy, skin weights, blink, jaw, tongue and both smile corners. It then renders the rest pose. Compare the [GLB preview](renders/glb.png) with the [Blender preview](renders/quarter.png) under the same lights. The export uses less subdivision. The studio lights, fine surface texture and rig controls stay in Blender. The GLB stores the resulting motion.

The current GLB has 33 meshes, 78 bones and 143,936 triangles. The exporter keeps the four strongest bone weights per vertex and normalises them. Each tool has a separate bone. The hands and feet carry their 28 finger and toe bones.

The pocket follows the spine. We tested the rest pose, the two profiles and a forward bend. Check the apron, straps and tools during larger movements.

See [what we learned from the earlier versions](../../../../../docs/research/3d-character-pipeline.md).
