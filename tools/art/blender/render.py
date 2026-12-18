"""Renders the loops of one studio character to sprite frames (design file 49, docs/art/style.md section 4).

The sprite camera is orthographic, faces the character's front (the character faces negative Y) and looks down
15 degrees. The lights turn with the camera, as in Pec's build.py, so every view has the same light. One framing
covers every frame of every loop given, so the character keeps its size and its feet between states.

Output: OUT/<state>/NN.png (00 to 11), transparent, SIZE x SIZE, and OUT/render.json with the framing and the
render seconds per frame.

Usage: blender -b <character>.blend --python-exit-code 1 -P tools/art/blender/render.py --
       --loops Art_Idle:idle,Art_Working:working --out tools/art/out/render/art
       [--frames 12] [--step 1] [--size 384] [--samples 22]
"""

import argparse
import json
import math
import sys
import time
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

ELEVATION = math.radians(15)
MARGIN = 1.08


def args():
    ap = argparse.ArgumentParser()
    ap.add_argument("--loops", required=True, help="ACTION:state pairs, comma separated")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--frames", type=int, default=12)
    ap.add_argument("--step", type=int, default=1, help="scene frames between two sprite frames")
    ap.add_argument("--size", type=int, default=384)
    ap.add_argument("--samples", type=int, default=22)
    return ap.parse_args(sys.argv[sys.argv.index("--") + 1 :])


def use(rig, action):
    data = rig.animation_data or rig.animation_data_create()
    data.action = action
    if hasattr(data, "action_slot") and getattr(action, "slots", None):
        data.action_slot = action.slots[0]


def frames(action, count, step):
    start = int(action.frame_range[0])
    return [start + i * step for i in range(count)]


def main():
    opts = args()
    scene = bpy.context.scene
    rig = next(obj for obj in scene.objects if obj.type == "ARMATURE")
    meshes = [obj for obj in scene.objects if obj.type == "MESH" and obj.visible_get()]
    loops = [pair.split(":") for pair in opts.loops.split(",")]

    # Turn the camera to the front and the lights with it, around the character's vertical axis.
    camera = scene.camera
    undo_yaw = Matrix.Rotation(-camera.rotation_euler.z, 4, "Z")
    for light in (obj for obj in scene.objects if obj.type == "LIGHT"):
        light.matrix_world = undo_yaw @ light.matrix_world
    camera.data.type = "ORTHO"
    camera.rotation_euler = (math.pi / 2 - ELEVATION, 0, 0)
    right = camera.rotation_euler.to_matrix() @ Vector((1, 0, 0))
    up = camera.rotation_euler.to_matrix() @ Vector((0, 1, 0))
    back = camera.rotation_euler.to_matrix() @ Vector((0, 0, 1))

    # One framing for every frame of every loop: the bounds of the posed meshes on the camera plane.
    xs, ys, points = [], [], []
    for action_name, _ in loops:
        use(rig, bpy.data.actions[action_name])
        for frame in frames(bpy.data.actions[action_name], opts.frames, opts.step):
            scene.frame_set(frame)
            depsgraph = bpy.context.evaluated_depsgraph_get()
            for obj in meshes:
                evaluated = obj.evaluated_get(depsgraph)
                for corner in evaluated.bound_box:
                    point = evaluated.matrix_world @ Vector(corner)
                    xs.append(point.dot(right))
                    ys.append(point.dot(up))
                    points.append(point)
    width, height = max(xs) - min(xs), max(ys) - min(ys)
    centre = right * (max(xs) + min(xs)) / 2 + up * (max(ys) + min(ys)) / 2
    camera.data.ortho_scale = max(width, height) * MARGIN
    camera.location = centre + back * 10

    render = scene.render
    scene.render.engine = "CYCLES"
    scene.cycles.samples = opts.samples
    render.film_transparent = True
    render.resolution_x = render.resolution_y = opts.size
    render.resolution_percentage = 100
    render.image_settings.file_format = "PNG"
    render.image_settings.color_mode = "RGBA"
    render.use_stamp_filename = False
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.look = "None"
    scene.view_settings.exposure = 0

    seconds = []
    for action_name, state in loops:
        action = bpy.data.actions[action_name]
        use(rig, action)
        for index, frame in enumerate(frames(action, opts.frames, opts.step)):
            scene.frame_set(frame)
            render.filepath = str(opts.out / state / f"{index:02}.png")
            started = time.time()
            bpy.ops.render.render(write_still=True)
            seconds.append(time.time() - started)
    report = {
        "loops": dict((state, action) for action, state in loops),
        "frames": opts.frames,
        "step": opts.step,
        "size": opts.size,
        "samples": opts.samples,
        "ortho_scale": round(camera.data.ortho_scale, 4),
        "elevation_deg": 15,
        "render_seconds_per_frame": round(sum(seconds) / len(seconds), 2),
    }
    (opts.out / "render.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report))


main()
