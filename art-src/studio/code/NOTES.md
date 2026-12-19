# Code, the studio programmer

Open [code.blend](code.blend) in Blender 5.3.1. Press Space to play. Press F12 to render.
The file contains the painted eyes, the knit texture, four lights and the sprite camera.

## Play and edit

Select `Code_Rig`. In the Dope Sheet, open the Action Editor. Play frames 0 to 11 at 12 fps.
Frame 12 closes each action. Copy changes to frame 0 to frame 12 too.

- [Code_Idle](renders/idle.mp4) has a breath, a small arm sway and delayed motion in the ears and pompom.
- `Code_Blink` copies the idle. Only the two pupil controls change on frame 7.
  The app can use that frame every 3 to 5 seconds. The idle movie shows the base loop.
- [Code_Working](renders/working.mp4) rests the laptop on the left cuff. The right index finger taps
  on frames 0 and 6. The middle finger taps on frames 3 and 9.

Turn on overlays. In Pose Mode, insert keys on the controls you change.

- Move `Gaze` to aim both eyes. Each `pupil` bone has a `Blink` value. Use 0.36 for the sleepy look
  and 1 for closed eyes. Keep the two idle actions identical outside the blink.
- Rotate `ear_1`, `ear_2` and `ear_3` on each side. The `pompom` bone moves the wool above the cap.
- Each thumb, finger and toe has two joints. Use `thumb`, `index`, `middle`, `little`, `toe_big`,
  `toe_middle` and `toe_outer`. Add `_tip` for the end joint. Add `.L` or `.R` last.
  For example, rotate `index_tip.R` about local X with R, X, X.
- The `laptop` bone follows the chest. It moves the entire `Code_Prop_Laptop` mesh.
  The left arm shares that motion. If you move the laptop, adjust both arms and run the checks.
  The idle and blink set the laptop scale to zero. In Rest Position, hide the parked laptop.
- Disable the `Under cardigan` mask on `Code_Body` to edit the torso and arms under the cloth.
  Enable it again before rendering.

## Rebuild and check

Run this from the repository root with Blender and FFmpeg on the path. It reads the saved model
and replaces the four [rest views](renders/front.png), all four movies, their sidecars and the temporary
sprite frames in `tools/art/out/render/code`.

```sh
blender -b --factory-startup --python-exit-code 1 -P art-src/studio/code/build.py
python3 tools/art/pilot.py code
```

To rebuild the model from Pec, run the following command first. It replaces `code.blend` and
its sidecar. Save a copy of any manual edits first.

```sh
blender -b --factory-startup --python-exit-code 1 -P tools/art/make_code.py
```

Then use [step 6d](#step-6d) to add Waiting and Done before rendering.

[build.py](build.py) checks 122 meshes, 25,796 quad faces, UV layers and normalised weights
on a 68-bone rig. Each vertex has at most four bone weights. Each of the 28 digit joints moves
its own tip alone. The head measures 35.36% of the height from the floor to the bare crown.

The checks compare the poses at 0 and 12 and compare the idle and blink curves. They check
the shared camera bounds, the lid clearance at the rims and the single glossy accent. They test
the evaluated surfaces at rest, in each action and in a reach with a 12° forward bend and 10° chest turn.
They check skin against cloth, hands against head and body, sleeves against pockets and head,
and laptop against skin, cloth and head. The hand test skips the wrist boundary. A ray test
checks that the laptop leaves the face clear. The left cuff stays within 1 mm of the case.
The four fingertip gaps measure 0.94, 0.54, 1.01 and 0.54 mm. All are below one sprite pixel.
These checks cover the sampled frames. Repeat them after changes.

## Colour and shape

| Part | Brief | Material |
| --- | --- | --- |
| Skin | `#6cc9c9` | `#51c7c7` |
| Beanie | `#006b53` | `#00645a` |
| Cardigan | `#533a40` | `#513039` |

The cream pompom uses `#f6dabd`. The cheek marks use `#fa7294` and the glasses use `#492e31`.
The chest heart uses Pec's glossy Berry. The laptop has a matte plum case and a matte berry sticker.
The one glossy accent rule takes priority over the shine on the sticker in [props.png](props.png).

Compared with [the sheet](turnaround.png), the crown is taller to fit the bare head under the cap
at the required head ratio. The pompom sits farther forward so it shows from the sprite camera.
It moves in place of hidden hair. The ears show more of the dark inner cup from the front and less
pink in profile. The ear rim has enough depth to hold its shape when it bends. The nose is shorter
in profile to clear the bridge. The cheek and lid shapes follow Pec's facial loops. The overbite
projects a little more to keep both teeth visible. The fingers curl more and the toes fan out less
on the shared cage. The sleeve openings are wider and the pockets sit slightly lower to clear
the working wrists and elbows. The knit is finer because the cloth uses bump maps.

## Build record

- The first mouth fit compressed the cheeks into a ridge and hid the teeth. I reshaped the lip
  loops separately, smoothed the jaw and moved the teeth forward.
- The first cap covered the brows. I raised the front edge, extended the crown and adjusted the
  wool texture and pompom. I narrowed the ear tips in profile.
- The first working pose raised the chin. I reversed the pitch and aimed the eyes down.
  An arm twist used the wrong bone axis. I used the rest joints to calculate the axis.
  I also keyed both wrists in idle to stop them keeping the typing pose after an action change.
- The collar and cuffs crossed the skin. A first mask hid parts of the hands. A later one left
  a gap in the neck. I narrowed the neck, limited the mask to covered rings and opened the cuffs.
  I adjusted the elbow path and lowered the pockets to clear the sleeves.
- The laptop cut through the left sleeve. The right little finger hit the keys first.
  I moved the deck, fitted the support arm, lifted the little finger and measured the four taps.
- The brief changed during the run. I switched to the common camera, separated the blink,
  and kept the glossy jam on the cardigan. The check for Art's jam and a check for fully open
  lids did not apply to Code. I checked the chest heart and Code's relaxed lid value instead.
  The evaluated material lookup failed by object identity. The key test now reads the material name.

## Pilot measurements

The run started on 2026-12-18 at 12:08 UTC. Final checks ended at 16:47 UTC.
Estimated active time was 16 minutes. This excludes the gap between the two work periods
at about 12:16 and 16:39 UTC. No token count was available.

| Front IoU | Left IoU | Back IoU | Right IoU | Idle seam | Working seam | Seconds per frame |
| --- | --- | --- | --- | --- | --- | --- |
| 0.835 | 0.848 | 0.826 | 0.851 | 0.73 | 1.09 | 1.54 |

The four transparent views measure 1024 × 1024 pixels. Both 384 × 384 movies have 12 unique
source frames and run for one second. The renderer kept only `blink-07.png` for the blink.
At 192 pixels the wrist lift and tap are visible. Individual key faces are small at this scale.
The sidecar hashes match the model and all six previews.

## Step 6d

Select `Code_Rig` in the Action Editor. Play frames 0 to 11 at 12 fps.
Frame 12 closes each action.

- [Code_Waiting](renders/waiting.mp4) looks at the viewer, shifts weight and waves the left hand.
- [Code_Done](renders/done.mp4) crouches, hops with both fists up and settles by frame 11.
  Both feet leave the ground on frames 3 to 9.

The saved rig includes both actions. Edit the arm, hand and finger keys in Pose Mode.
When switching actions manually, return to frame 11 of Done first. Blender can retain the
finger angles on channels that have no keys in the earlier actions.

To add these two actions again after rebuilding the original rig,
run the first command below. It replaces only Waiting and Done in the saved file.
To check the saved actions and render all four loops, run the second command.

```sh
blender -b --factory-startup art-src/studio/code/code.blend --python-exit-code 1 -P tools/art/blender/states.py
blender -b --factory-startup --python-exit-code 1 -P art-src/studio/code/build.py
```

The first wave caught the cuff and cardigan. I changed the wrist path and reduced the lean.
The first hop left a small rounding error on unkeyed fingers. I reset the rotations to the
identity quaternion. I compared the saved actions with the approved file. The keys, handles,
interpolation and all bone matrices match for Idle, Blink and Working on frames 0 to 12.
The build checks both new loops for closure, foot height, collisions and camera bounds.
The six-character pass ran on 2026-12-19 from 04:38 to 04:55 UTC. No token count was available.

The seam ratio is 0.94 for Waiting and 0.20 for Done. The hop ends with a short settling motion.
