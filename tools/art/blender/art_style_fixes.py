"""Applies the three fixes of the first style check to Art (docs/art/style.md, sections "The chosen style" and 4).

1. Blink. Art_Blink is a copy of Art_Idle with one closed frame (BLINK). Art_Idle keeps the eyes open.
2. Working loop. Art holds the palette lower. The brush dips into the cream paint (frames 5 and 6), then
   paints one wide stroke out to Art's right side (frames 8 to 0). The brush passes below the chin, so no prop
   covers the face. The script keys only the upper arm, forearm and hand bones of both sides in Art_Working.
   The grip keys stay, so the brush and the palette stay in the hands.
3. Jam. Every paint on the palette and on the brush is matte. The berry paint of the palette becomes teal.
   The only jam is the drip on the pocket.

Every value is absolute, so a second run gives the same file. Frame 12 gets the pose of frame 0. The file and
its sidecar are saved.

Usage: blender -b --factory-startup art-src/studio/art/art.blend --python-exit-code 1
       -P tools/art/blender/art_style_fixes.py
"""

import json
import sys
from math import atan2, degrees, radians, sqrt
from pathlib import Path

import bpy
from mathutils import Color, Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import ROOT, sidecar

BLINK = {7: 1.0}  # frame: how far the eyes close
PAINTS = {"Vanilla": None, "Peppermint": None, "Orange": None, "Teal": "2bc69e"}  # None keeps the colour
ROUGHNESS, SPECULAR = 0.64, 0.26  # the matte values of style.md section 2

# The palette: the left upper arm and forearm (directions relative to the chest), then the tilt of the board.
PALETTE_ARM, PALETTE_TILT = ((56, -48, -48), (48, -58, -40)), -32
# The stroke: the wrist from the right shoulder (1 is a straight arm), then the direction of the brush, in
# armature space. Art's right is -X, the front is -Y.
STROKE = {
    0: ((-0.76, -0.60, 0.16), (-0.78, -0.08, 0.62)),
    1: ((-0.74, -0.64, 0.10), (-0.70, -0.15, 0.70)),
    2: ((-0.58, -0.72, -0.15), (-0.40, -0.45, 0.80)),
    3: ((-0.12, -0.82, -0.40), (0.15, -0.70, 0.70)),
    4: ((0.22, -0.86, -0.10), (0.85, 0.05, 0.15)),
    7: ((0.28, -0.88, -0.08), (0.80, -0.05, 0.25)),
    8: ((0.00, -0.84, -0.40), (0.25, -0.40, 0.85)),
    9: ((-0.38, -0.74, -0.40), (-0.25, -0.30, 0.92)),
    10: ((-0.60, -0.70, -0.18), (-0.50, -0.20, 0.84)),
    11: ((-0.72, -0.66, 0.04), (-0.70, -0.10, 0.70)),
}
# The dip: where the tip meets the paint (across and along the board, from the middle of the paint, and the gap
# above it), then the direction of the brush.
DIP_PAINT = "Vanilla"
DIP = {
    5: ((-0.010, 0.008, 0.002), (0.78, 0.50, -0.40)),
    6: ((-0.004, 0.002, 0.004), (0.78, 0.50, -0.40)),
}
ELBOW = Vector((-1.0, 0.2, -0.8))  # the elbow points out, back and down
SHARE = (0.2, 0.55)  # the parts of the hand's roll that the upper arm and the forearm take

scene = bpy.context.scene
actions = bpy.data.actions
rig = bpy.data.objects["Art_Rig"]
pose = rig.pose.bones


def use(action):
    rig.animation_data.action = action
    rig.animation_data.action_slot = action.slots[0]


def rot(axis, degrees_):
    return Matrix.Rotation(radians(degrees_), 3, axis)


def turn(name, delta, frame):
    """Keys a rotation given in armature space, relative to the rest pose and to the parent bone."""
    bone = pose[name]
    basis = bone.bone.matrix_local.to_3x3()
    bone.rotation_quaternion = (basis.inverted() @ delta @ basis).to_quaternion()
    bone.keyframe_insert("rotation_quaternion", frame=frame, group=name)


def posed(name):
    """The rotation of a posed bone in armature space, relative to its rest pose."""
    return pose[name].matrix.to_3x3() @ pose[name].bone.matrix_local.to_3x3().inverted()


def along(name):
    bone = pose[name].bone
    return (bone.tail_local - bone.head_local).normalized()


def aim(name, direction):
    return along(name).rotation_difference(Vector(direction)).to_matrix()


def roll(rotation, about):
    """The twist of a rotation about an axis, in degrees from -110 to 250."""
    q = rotation.to_quaternion()
    return (degrees(2 * atan2(Vector(q[1:]).dot(about), q.w)) + 110) % 360 - 110


def carried(prop, point):
    """A rest point of a prop mesh, where its bone holds it now."""
    return pose[prop].matrix @ pose[prop].bone.matrix_local.inverted() @ point


def paint(prop, material):
    """The points of one paint of a prop, at rest."""
    obj = bpy.data.objects["Art_Prop_" + prop]
    slot = [slot.material.name for slot in obj.material_slots].index(material)
    return [obj.data.vertices[i].co for face in obj.data.polygons if face.material_index == slot
            for i in face.vertices]


# 1. The blink leaves the idle.
idle = actions["Art_Idle"]
if "Art_Blink" in actions:
    actions.remove(actions["Art_Blink"])
blink = idle.copy()
blink.name = "Art_Blink"
blink.use_fake_user = True
for action, closed in [(blink, BLINK), (idle, {})]:
    use(action)
    for frame in range(13):
        for side in "LR":
            eye = pose["pupil." + side]
            eye["Blink"] = closed.get(frame, 0.0)
            eye.keyframe_insert('["Blink"]', frame=frame, group=eye.name)

# 3. Matte paint, and no berry on the palette.
materials = bpy.data.materials
if "Teal" not in materials:
    materials["Berry"].copy().name = "Teal"
for slot in bpy.data.objects["Art_Prop_Palette"].material_slots:
    if slot.material.name == "Berry":
        slot.material = materials["Teal"]
for name, code in PAINTS.items():
    shader = materials[name].node_tree.nodes["Principled BSDF"]
    if code:
        colour = (*Color(tuple(v / 255 for v in bytes.fromhex(code))).from_srgb_to_scene_linear(), 1)
        materials[name].diffuse_color = shader.inputs["Base Color"].default_value = colour
    shader.inputs["Roughness"].default_value = ROUGHNESS
    shader.inputs["Specular IOR Level"].default_value = SPECULAR

# 2. The working loop: the dip and the stroke.
use(actions["Art_Working"])
scene.frame_set(0)
tip = max(paint("Brush", "Orange"), key=lambda point: point.z)  # the brush stands on its handle at rest
REACH = posed("brush").inverted() @ (carried("brush", tip) - pose["hand.R"].head)  # the wrist to the tip
GRIP = posed("brush").inverted() @ posed("hand.R")
wet = paint("Palette", DIP_PAINT)
middle = sum(wet, Vector()) / len(wet)
middle.y = min(point.y for point in wet)  # the top of the paint: the board faces -Y at rest
upper, lower = pose["upper_arm.R"].bone.length, pose["forearm.R"].bone.length
palm = Vector((54, 0, 36)).normalized(), Vector((36, 0, -54)).normalized(), Vector((0, -1, 0))
hold = rot("X", PALETTE_TILT) @ Matrix(((1, 0, 0), (0, 0, -1), (0, -1, 0))) @ Matrix(palm)  # the left hand

for frame in range(13):
    scene.frame_set(frame)
    arm, forearm = aim("upper_arm.L", PALETTE_ARM[0]), aim("forearm.L", PALETTE_ARM[1])
    turn("upper_arm.L", arm, frame)
    turn("forearm.L", arm.inverted() @ forearm, frame)
    turn("hand.L", forearm.inverted() @ hold, frame)
    bpy.context.view_layer.update()  # the palette is now where the brush must meet it

    shoulder = pose["upper_arm.R"].head
    dip = frame % 12 in DIP
    if dip:
        (across, up, gap), direction = DIP[frame % 12]
        target = carried("palette", middle + Vector((across, -gap, up))) - shoulder
    else:
        wrist, direction = STROKE[frame % 12]
        wrist = Vector(wrist) * (upper + lower)
    direction = Vector(direction).normalized()
    fingers = target if dip else wrist
    for _ in range(8):  # the fingers follow the forearm, so the wrist bends as little as it can
        fingers = (fingers - fingers.dot(direction) * direction).normalized()
        brush = Matrix((direction.cross(fingers), -fingers, direction)).transposed()
        if dip:
            wrist = target - brush @ REACH
        far = min(wrist.length, 0.99 * (upper + lower))
        span = wrist.normalized()
        near = (upper * upper - lower * lower + far * far) / (2 * far)
        out = (ELBOW - ELBOW.dot(span) * span).normalized()
        elbow = span * near + out * sqrt(upper * upper - near * near)
        fingers = span * far - elbow
    arm, forearm, hand = aim("upper_arm.R", elbow), aim("forearm.R", span * far - elbow), brush @ GRIP
    # Share the roll of the hand along the arm, so the wrist does not twist shut.
    twist = roll(forearm.inverted() @ hand, along("forearm.R"))
    arm = arm @ rot(along("upper_arm.R"), SHARE[0] * twist)
    forearm = forearm @ rot(along("forearm.R"), SHARE[1] * twist)
    turn("upper_arm.R", posed("shoulder.R").inverted() @ arm, frame)
    turn("forearm.R", arm.inverted() @ forearm, frame)
    turn("hand.R", forearm.inverted() @ hand, frame)

use(idle)
scene.frame_set(0)
bpy.context.preferences.filepaths.save_version = 0
bpy.context.preferences.filepaths.file_preview_type = "NONE"
blend = Path(bpy.data.filepath)
bpy.ops.wm.save_as_mainfile(filepath=str(blend), compress=True)
meta = json.loads(blend.with_name(blend.name + ".json").read_text())
sources = [ROOT / source for source in meta["sources"] if not source.endswith(Path(__file__).name)]
sidecar(blend, meta["provider"], meta["model"], meta["prompt"], sources=sources + [Path(__file__)])
