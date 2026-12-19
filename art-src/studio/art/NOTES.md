# Art, the studio painter

Open [art.blend](art.blend) in Blender 5.3.1. Press Space to play. Press F12 to render the current frame. The file
contains the camera, four lights, both painted eyes and the smock texture. Git LFS stores the Blender file.

## Play and edit

Select `Art_Rig`. In the Dope Sheet, switch to the Action Editor. Select [Art_Idle](renders/idle.mp4),
`Art_Blink` or [Art_Working](renders/working.mp4). Play frames 0 through 11 at 12 fps. Frame 12 closes each
action. If you edit frame 0, copy its pose to frame 12. `Art_Blink` is a copy of `Art_Idle` with the blink.
If you edit the idle, run [the style fix script](../../../tools/art/blender/art_style_fixes.py) again. It
copies the idle to the blink.

Turn on overlays to see the bones. In Pose Mode, select a bone and insert keys after each change.

- Move `Gaze` to aim both eyes. Set `Blink` on both pupil bones to 1 to close the eyes. `Art_Blink` closes them
  at frame 7. `Art_Idle` and `Art_Working` keep them open.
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
[Style fixes](#style-fixes) lists the checks for the blink, the face, the dip and the jam.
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

The shared [sprite renderer](../../../tools/art/blender/render.py) uses one scale and one ground line for all
characters, in a front view at 15° above horizontal. It sets its own camera. The camera in `art.blend` is the
older fitted view. Cycles uses 22 samples, Standard colour and transparent film. The 384 px PNG frames are
in `tools/art/out/render/art/`. `idle/blink-07.png` is the blink frame that the app swaps into the idle.
The MP4 previews use a light grey background.

To recreate the original model from Pec and the approved references, run the command below **only after
you back up any Blender edits**. It overwrites `art.blend` and its sidecar. Apply the arm and style fixes below.
Then run the [step 6d commands](#step-6d) to add Waiting and Done before rendering.

```sh
blender -b --factory-startup --python-exit-code 1 -P tools/art/make_art.py
blender -b --factory-startup art-src/studio/art/art.blend --python-exit-code 1 -P tools/art/blender/art_idle_arms.py
blender -b --factory-startup art-src/studio/art/art.blend --python-exit-code 1 -P tools/art/blender/art_style_fixes.py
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
  [The prop sheet](props.png) shows glossy paint and a berry paint on the palette. The model has matte paint
  and a teal paint there. See [Style fixes](#style-fixes).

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


### Style fixes

The owner approved three rules on 18 December 2026 after the first style check. They are in
[style.md](../../../docs/art/style.md). [The style fix script](../../../tools/art/blender/art_style_fixes.py)
applies them to `art.blend`. It sets absolute values, so a second run gives the same file.

**Blink.** `Art_Blink` is a new action. It is a copy of `Art_Idle` with the eyes closed on frame 7 only.
`Art_Idle` now keeps `Blink` at 0 on every frame. The two actions differ only in the two `Blink` channels.
The renderer keeps one blink file, `idle/blink-07.png`. It differs from `idle/07.png` in 1,201 pixels, all
around the eyes. The closed eyes read at 192 px on the light and the dark background. The old blink used
three frames (0.23, 1.0, 0.34). To get a softer blink, add a half-closed frame to `BLINK` in the script,
for example `{7: 1.0, 8: 0.5}`. Each added frame is one more sprite file.

**Working loop.** The old brush did not touch the palette, and it covered the mouth on frames 3 and 4.
The new loop keeps the body, head and ear keys. It changes the upper arm, forearm and hand keys of both arms.

- The left arm holds the palette 4.5 cm lower. The grip of the left hand is the same.
- Frame 4: the brush is above the palette. Frames 5 and 6: the tip is on the cream paint, 1.9 mm and 1.4 mm
  from its surface. The meshes do not cross. Frame 7: the brush lifts.
- Frames 8 to 0: one stroke from the chest out to Art's right side. The tip moves 0.40 m to the side and
  rises 0.13 m. Frames 1 to 3: the brush comes back below the chin.
- The script gives the wrist position and the brush direction for each frame. It puts the elbow out and down.
  It turns the hand so that the fingers follow the forearm. It shares the roll of the hand along the arm, as
  the first build did. The brush and finger keys stay, so the grip is the same: fingers and thumb on opposite
  sides of the handle.
- The elbow bends 55° at most and the wrist 49° at most. The first build had 62° and 46°.

**One jam touch.** The four paints on the palette and the paint on the brush were glossy (roughness 0.16,
specular 0.65). They now have roughness 0.64 and specular 0.26. The berry paint and its droplet on the
palette now use the new matte material `Teal`. `Berry` stays on `Art_Jam` and `Art_Spill`, the drip on
the pocket.

Base colours. The material colours are a little darker and more saturated than the brief colours, as
style.md section 2 asks.

| Part | Brief ([characters.md](../../../docs/art/characters.md)) | Material | Material colour |
| --- | --- | --- | --- |
| Skin | Pale seafoam `#a8eed4` | `Mint` | `#91e8c7` |
| Beret | Twine `#fbb36b` | `Twine` | `#f28b40` |
| Smock, collar, sleeves, pocket | Cream `#f6ebe0` | `Canvas`, `Painted canvas` | `#f7dfc7` |
| Beret band | No colour in the brief | `Band` | `#d97434` |
| Hair locks | No colour in the brief | `Locks` | `#c1e6b9` |
| Brows | No colour in the brief | `Brow` | `#237860` |
| Freckles and specks | No colour in the brief | `Freckle`, `Speck` | `#ff9c7d`, `#41ac85` |
| Jam on the pocket | Berry-magenta jam | `Berry` | `#df0069` (glossy, roughness 0.16) |
| Paint on the palette and the brush | No colour in the brief | `Vanilla`, `Peppermint`, `Orange`, `Teal` | `#ffe1ae`, `#6adfa7`, `#ff790c`, `#2bc69e` |
| Palette, brush handle | Wood | `Pear`, `Walnut` | `#e9a160`, `#c57840` |

`Nostril`, `Lip`, `Smile`, `Tongue`, `Ivory`, `Velvet` and the eye textures keep Pec's values.

New checks in `build.py`:

- `Art_Idle` and `Art_Working` keep all lid shapes at 0 on every frame. `Art_Blink` closes the eyes on one
  frame. Every channel of `Art_Blink` other than `Blink` has the same keys as `Art_Idle`.
- `Art_Blink` gets the loop, camera and collision checks of the idle.
- In every working frame, no prop is between the sprite camera and the eyes, lids, brows, freckles, nostrils,
  teeth, tongue or lips.
- In at least one working frame, the paint on the brush is less than 3 mm from the paint on the palette.
  The collision check still stops a brush that passes through the palette.
- The only materials with roughness below 0.3 are on `Art_Jam` and `Art_Spill`.
- It passes `--blink Art_Blink:idle` to the sprite renderer.

Results. `build.py` passed all checks. The four rest views have the same pixels as before. The idle folder
has frames 00 to 11 and 1 blink frame. The pilot check gave the same silhouette scores: 0.898 front,
0.851 left, 0.880 back and 0.820 right. The working seam ratio went from 0.94 to 0.93. The idle seam ratio
for frames 00 to 11 stayed 0.77. `pilot.py` prints 3.38 for the idle, because it reads `blink-07.png` as a
13th frame. Its seam check must read only the numbered frames. The sprite render averaged 1.45 seconds per
frame. I checked both loops at 192 px on a light and a dark background, and each working frame at 384 px.

Corrections during the work:

- The first script read the brush tip from the palette mesh, because both props have an `Orange` material.
  The arm went to wrong places. Fixed the lookup.
- The first stroke pointed the brush along the arm. The wrist bent up to 140° and the hand crossed the
  forearm. The fingers now follow the forearm.
- A path with the brush pointed at the camera turned the hand a full turn more than the arm could follow.
  The twist jumped between frames 3 and 4. The brush now passes upright below the chin, as a hand does.
- A dip into the old berry paint laid the brush across the whole palette. The dip now goes to the cream paint
  at the near edge, and the other three paints stay visible.
- A flat dip bent the elbow 83° and the arm crossed the sleeve. A dip direction further from the body
  gave 55°.
- A wider last stroke frame passed the limit of the roll range and the twist jumped at frame 0. Moved the
  limit of the range to -110°.

Limits:

- The stroke reads in silhouette: the brush is outside the body outline on frames 10, 11, 0 and 1. The dip
  does not read in silhouette alone. The arms are short, so the brush is in front of the body there. It
  reads by colour: the orange tip on the cream paint.
- The brush has orange paint and dips into the cream paint. A dip into the orange paint has no contrast.
- I did not see the blink in motion in the app. One closed frame lasts 83 ms at 12 fps.

The work took about 34 minutes on 18 December 2026, from 14:22 to 14:56 UTC.

## Step 6d

Select `Art_Rig` in the Action Editor. Play frames 0 to 11 at 12 fps.
Frame 12 closes each action.

- [Art_Waiting](renders/waiting.mp4) looks at the viewer, shifts weight and waves the left hand.
- [Art_Done](renders/done.mp4) crouches, hops with both fists up and settles by frame 11.
  Both feet leave the ground on frames 3 to 9.

The saved rig includes both actions. Edit the arm, hand and finger keys in Pose Mode.
When switching actions manually, return to frame 11 of Done first. Blender can retain the
finger angles on channels that have no keys in the earlier actions.

To add these two actions again after rebuilding the original rig and applying the style fixes,
run the first command below. It replaces only Waiting and Done in the saved file.
To check the saved actions and render all four loops, run the second command.

```sh
blender -b --factory-startup art-src/studio/art/art.blend --python-exit-code 1 -P tools/art/blender/states.py
blender -b --factory-startup --python-exit-code 1 -P art-src/studio/art/build.py
```

The first wave crossed the smock and sleeve. I moved the elbow out and reduced the lean.
The beret left the shared frame on the high hop. I reduced the lift to 57.8 mm.
The first hop left a small rounding error on unkeyed fingers. I reset the rotations to the
identity quaternion. I compared the saved actions with the approved file. The keys, handles,
interpolation and all bone matrices match for Idle, Blink and Working on frames 0 to 12.
The build checks both new loops for closure, foot height, collisions and camera bounds.
The six-character pass ran on 2026-12-19 from 04:38 to 04:55 UTC. No token count was available.

The seam ratio is 0.90 for Waiting and 0.23 for Done. The hop ends with a short settling motion.
