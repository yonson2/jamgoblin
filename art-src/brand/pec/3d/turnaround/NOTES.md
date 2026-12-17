# Pec in 3D

Edit [pec.blend](pec.blend) in Blender 5.3.1. Git LFS stores this file and [pec.glb](pec.glb). The Blender file contains the rig, lights, camera and both eye textures. Press F12 to render. Turn on viewport overlays to see `Pec_Rig`.

Compare [the four views](turnaround.png) with [Round D, sheet 1](../../round-d/turnaround-noline-1.png). The front and back use the rest pose. The two profiles lower the arms and turn the wrists. All views use the same mesh. Pec faces along negative Y. The jam is on Pec's left ear.

## Export and check

Save your edits in Blender. Run this command from the repo root. It regenerates the PNGs and the GLB and leaves the Blender file unchanged.

```sh
blender -b --factory-startup --python-exit-code 1 -P art-src/brand/pec/3d/turnaround/build.py
```

The script checks the quad faces, UV maps and bone weights. It imports the GLB and renders it from the same angle as the [Blender preview](renders/quarter.png). Compare the [GLB preview](renders/glb.png) under the same lights. The export uses less subdivision. The studio lights, fine surface texture and constraint that keeps the drip upright stay in Blender.

The current GLB has 31 meshes, 40 bones and 127,520 triangles. The exporter keeps the four strongest bone weights per vertex and normalises them. Each tool and thumb has a separate bone. The other fingers move with the hand.

The pocket follows the spine. We tested the rest pose, the two profiles and a forward bend. Check the apron, straps and tools during larger movements. The model has no animation clips.

See [what we learned from the earlier versions](../../../../../docs/research/3d-character-pipeline.md).
