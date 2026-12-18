"""Relaxes the arms of Art's idle loop. It keys only the arm, hand, thumb and right finger bones of Art_Idle.

The elbows go back and bend forward, the forearms turn the palms towards the body, the hands hang at the wrist
and the right fingers curl. The arms sway with the breath, a little late, and each side has its own delay.
The smock is wide at the hem, so the hands stay outside it. The left fingers get no keys: Art_Working has
none for them, and a pose without keys stays when Blender changes the action. Every key is an absolute value,
so a second run gives the same loop. Frame 12 gets the pose of frame 0. The file and its sidecar are saved.

Usage: blender -b --factory-startup art-src/studio/art/art.blend --python-exit-code 1
       -P tools/art/blender/art_idle_arms.py
"""

import json
import sys
from math import cos, radians, tau
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import ROOT, sidecar

LOWER, BACK, TWIST, HANG, SWAY, CURL = 2, 10, (28, 22), 12, 2, 14
SIDES = [(1, ".L", 22, 0.8), (-1, ".R", 25, 1.2)]  # sign of X, suffix, elbow bend, delay after the breath

rig = bpy.data.objects["Art_Rig"]
rig.animation_data.action = bpy.data.actions["Art_Idle"]
rig.animation_data.action_slot = rig.animation_data.action.slots[0]
pose = rig.pose.bones


def rot(axis, degrees):
    return Matrix.Rotation(radians(degrees), 3, axis)


def turn(name, delta, frame):
    """Keys a rotation given in armature space, relative to the rest pose and to the parent bone."""
    bone = pose[name]
    basis = bone.bone.matrix_local.to_3x3()
    bone.rotation_quaternion = (basis.inverted() @ delta @ basis).to_quaternion()
    bone.keyframe_insert("rotation_quaternion", frame=frame, group=name)


for frame in range(13):
    for s, side, bend, delay in SIDES:
        t = tau * (frame % 12) / 12 - delay
        breath, late = -cos(t), -cos(t - 0.6)
        along = Vector((s * 36, 0, -54)).normalized()  # the rest arm, shoulder to hand
        across = Vector((s * 54, 0, 36)).normalized()  # the hinge of the elbow and of the fingers
        upper = rot("Y", s * (LOWER - SWAY * breath)) @ rot("X", BACK)
        lower = upper @ rot(across, -s * (bend + SWAY * breath)) @ rot(along, -s * TWIST[0])
        hand = rot("Y", s * (HANG + SWAY * late)) @ lower @ rot(along, -s * TWIST[1])
        turn("upper_arm" + side, upper, frame)
        turn("forearm" + side, upper.inverted() @ lower, frame)
        turn("hand" + side, lower.inverted() @ hand, frame)
        turn("thumb" + side, rot(across, s * 10), frame)
        if s == -1:
            for digit in ("index", "index_tip", "middle", "middle_tip", "little", "little_tip"):
                turn(digit + side, rot(across, -CURL), frame)

bpy.context.scene.frame_set(0)
bpy.context.preferences.filepaths.save_version = 0
bpy.context.preferences.filepaths.file_preview_type = "NONE"
blend = Path(bpy.data.filepath)
bpy.ops.wm.save_as_mainfile(filepath=str(blend), compress=True)
meta = json.loads(blend.with_name(blend.name + ".json").read_text())
sources = [ROOT / source for source in meta["sources"] if not source.endswith(Path(__file__).name)]
sidecar(blend, meta["provider"], meta["model"], meta["prompt"], sources=sources + [Path(__file__)])
