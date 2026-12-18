# Art, the studio painter

Open [art.blend](art.blend) in Blender 5.3.1. Press Space to play. Press F12 to render the current frame. The file
contains the camera, four lights, both painted eyes and the smock texture. Git LFS stores the Blender file.

## Play and edit

Select `Art_Rig`. In the Dope Sheet, switch to the Action Editor. Select [Art_Idle](renders/idle.mp4) or
[Art_Working](renders/working.mp4). Play frames 0 through 11 at 12 fps. Frame 12 closes each action.
If you edit frame 0, copy its pose to frame 12.

Turn on overlays to see the bones. In Pose Mode, select a bone and insert keys after each change.

- Move `Gaze` to aim both eyes. Set `Blink` on both pupil bones to 1 to close the eyes. Idle closes them at frame 7.
- Turn the three ear bones on each side, `hair` and `beret` to change the follow-through.
- Pose the right arm and wrist to change the stroke. The three right fingers curl around the brush.
  The right thumb closes on the other side. The left thumb goes through the palette hole.
- Each finger and toe has two joints. In Pose Mode, select `index.R` for the right index knuckle or
  `index_tip.R` for the end joint. Press R, X, X to rotate about local X. The other finger names are
  `thumb`, `middle` and `little`. Use `toe_big`, `toe_middle` and `toe_outer` for the toes.
  Each name takes the suffix `.L` or `.R`. For example, `toe_big_tip.L` bends the end of the left big toe.
  Insert keys on the joints you change. Check the grip when you change a finger in the working action.
- The `brush` and `palette` bones follow the hands. Each controls one mesh. Idle scales the props to zero.
  In Rest Position the tools sit beside Art. Hide both `Art_Prop_` objects for the empty-hand views.
- Disable the `Under smock` mask on `Art_Body` to edit the full torso and shoulders. Enable it before rendering.
  The mask group does not deform vertices. Only the bone groups count toward the four-weight limit.

## Rebuild and check

Run this command from the repo root with Blender and FFmpeg on the path. It reads your saved edits.
It replaces the previews, their sidecars and the temporary sprite frames. It leaves the model unchanged.

```sh
blender -b --factory-startup --python-exit-code 1 -P art-src/studio/art/build.py
```

[build.py](build.py) checks 66 mesh objects, 19,908 quad faces, UV layers and normalised weights on a
72-bone rig. It rotates all 28 finger and toe joints one at a time and checks that only the correct tip moves.
It compares all bone transforms at frames 0 and 12. It checks the blink and the camera bounds.
It tests the evaluated surfaces at rest, on every rendered frame and in a reach from working frame 5 with a
12° forward bend and a 10° chest turn. It checks the skin against the smock, sleeves, collar, pocket and jam.
It checks the hands against the rest of the body and the head. It checks each tool against the other tool,
clothes, head, ears and body. It allows grip contact and omits the wrist boundary from the hand test.
The checks cover the sampled poses. Repeat them after changes.

Compare the horizontal rest views at 1024 px with [the approved sheet](turnaround.png).
The model faces negative Y. Left and right refer to Art's own sides.

| View | Reference | Render |
| --- | --- | --- |
| Front | [Sheet](turnaround-front.png) | [Front](renders/front.png) |
| Left | [Sheet](turnaround-left.png) | [Left](renders/left.png) |
| Back | [Sheet](turnaround-back.png) | [Back](renders/back.png) |
| Right | [Sheet](turnaround-right.png) | [Right](renders/right.png) |

The shared [sprite renderer](../../../tools/art/blender/render.py) fits both actions in one front view at 15°
above horizontal. Cycles uses 22 samples, Standard colour and transparent film. The 384 px PNG frames are
in `tools/art/out/render/art/`. The MP4 previews use a light grey background.

To recreate the original model from Pec and the approved references, run the command below **only after
you back up any Blender edits**. It overwrites `art.blend` and its sidecar. Run the preview command again.

```sh
blender -b --factory-startup --python-exit-code 1 -P tools/art/make_art.py
```

## Pilot record

### Corrections during the build

- The first temporary preview script lacked its own Blender import. Added it before the first view check.
- The first toes touched and the brim covered a brow. Spread the feet and raised the front of the brim.
  The first ear material left a hard colour step. One skin material now shades the curved inner ear.
- The first collar stood off the chest. Changed the depth of the V and the collar rings. Adjusted the
  knees, back of the smock and crown after the first silhouette comparison.
- A lock came through the crown. Moved its root under the tilt of the beret. Reshaped the short side locks
  and added a swept lock at the back. Tapered the nose and added a lip to the hem after the full-size check.
- The first grip copied the other hand's shape key. Built both grips from the neutral body and aligned the
  thumb rings to the hole. Narrowed the bristles under the orange paint to remove exposed cream spots.
- The cuff hit the pocket on the return stroke. Moved the elbow out and shortened the rolls. The skin
  crossed the cloth under the shoulders and at the back. Masked covered skin and opened the inner cuffs.
- The right wrist pinched at frame 3. The first twist correction used parent coordinates and moved the
  brush through the sleeve. Shared the twist along the upper arm and forearm in armature coordinates.
- Blender could not write its optional thumbnail cache in the sandbox. Disabled thumbnail generation.
  The Workbench pilot aborted in the sandbox. Ran the approved pilot with local GPU access.

### Differences from the sheet

- The sheet varies between views. One fixed rest pose keeps the side hands edge-on. The front fingers are
  more curled and the toes are more distinct because Art keeps Pec's joint loops. The knees bend slightly.
- The face has a rounder nose tip, a deeper smile in profile and a fuller chin. These keep Pec's facial
  loops and jaw controls. The eye highlights come from the packed textures and studio lights.
- The right ear has a notch in all views. The sheet shows it most clearly from the front. The cut is
  wider in profile. The ear cups are deeper and darker in the four-light setup.
- One tilted crown hides more of the stem in the left view. The locks are broader and have fewer strands
  so their motion stays visible at sprite size. The back curls and the brow clearance differ from the drawing.
- The rolled cuffs sit a little higher for elbow clearance. The hem has fewer folds. The pocket has a
  rounder bottom and no separate piping. Paint strokes and jam highlights differ because the paint follows
  the cloth UVs and the lights reflect off a solid drip. The only jam on the outfit is on the pocket.
  The separate palette also carries the berry paint shown on [the prop sheet](props.png).

### First build measurements

The run took about 20 minutes on 18 December 2026, from 11:29 to 11:49 UTC. Codex did not report a
token total. The owner can enter the human fix count after review.

The [pilot check](../../../tools/art/pilot.py) measured silhouette overlap of 0.898 front, 0.851 left,
0.880 back and 0.820 right. Motion from frame 11 to frame 0 was 0.62 times the mean step for idle and
0.91 times for working. Idle slows at the bottom of the breath. Rendering averaged 1.80 seconds per sprite.

I checked all 24 frames at 192 px. The blink and brush arc read at that size. The brush crosses the smile
briefly on frame 4. Each clip has 12 distinct transparent source frames with a clear border. FFprobe confirmed
one second per H.264 preview at 384 × 384 and 12 fps. All seven output hashes match their sidecars.

### Hand and foot revision

The first right hand curled away from the body. The new pose turns the fingers inward and puts the thumb
on the other side of the handle. Both hands now use individual bone keys. These replace the old `Grip`
shape keys. [The shared joint script](../../../tools/art/blender/digits.py) fits Pec's finger and toe bones
to Art's proportions. The hands and feet keep the original mesh and UVs.

The first thumb pose crossed the handle. I moved the thumb base and adjusted the bend of the tip.
A wrist angle then pinched two frames and the right cuff touched the arm on frame 5. I corrected the
wrist angle and elbow path. The final poses passed the mesh, joint, collision and loop checks. I also
checked the four right fingertips relative to the handle through the loop. The thumb and fingers stayed
on opposite sides and the grip did not slide.

The revision took about 8 minutes on 18 December 2026, from 11:53 to 12:01 UTC. The first GLB sidecar
check for Pec received a string. Passing a file path fixed it. I tested each joint again on the imported GLB.
The final Art silhouette scores stayed the same. The loop seam ratios are 0.61 idle and 0.94 working.
The final sprite render averaged 1.99 seconds per frame. I checked the new clips at 192 px and verified
the sidecar hashes. The brush still hides the thumb at some angles.

### Idle arms revision

The first idle held the arms in the rest A-pose and moved them 3° with the breath. The new idle relaxes them.
The upper arms go 2° lower. The elbows go 10° back and bend 22° forward on the left and 25° on the right.
The forearms and hands turn the palms 50° towards the body. The hands hang 12° at the wrists. The right
fingers curl 14° and both thumbs close 10°. The arms sway 2° with the breath. The left arm follows the
chest about 1.5 frames late and the right arm about 2.3 frames late. Each hand follows its forearm.

[The idle arm script](../../../tools/art/blender/art_idle_arms.py) writes these keys. It changes 14 rotation
channels of `Art_Idle`: the upper arms, forearms, hands, thumbs and the six right finger joints. It sets
absolute values, so a second run gives the same keys. It does not key the left fingers. `Art_Working` has no
keys for them, and Blender keeps a pose without keys when the action changes. Add the keys to both actions
to curl them.

The smock is wider at the hem than the shoulders. The hands cannot hang inside its outline. The first trial
lowered the arms 9° and the forearms crossed the smock. A 4° trial still crossed it at the elbows. The final pose
keeps the arms beside the smock and gets its ease from the elbows and wrists. A trial with the palms turned
80° passed the checks, but the hands looked like paddles from the front.

`build.py` passed the mesh, joint, loop and collision checks. The working frames and the four rest views
have the same pixels as before. The silhouette scores stayed the same. The idle loop seam ratio went from
0.61 to 0.77. The working ratio stayed 0.94. The sprite render averaged 1.56 seconds per frame. I checked
the 12 idle frames at 192 px and 384 px against the old frames. The revision took about 12 minutes on
18 December 2026, from 13:14 to 13:26 UTC.
