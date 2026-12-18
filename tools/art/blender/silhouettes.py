"""Renders the rest pose of a character from the 4 turnaround angles, for pilot.py.

The camera is orthographic and horizontal, as in the turnaround views. "left" is the character's left side; the
character faces negative Y. Objects whose name holds one of the --hide strings are not rendered (the turnaround
views show no props). Output: OUT/front.png, left.png, back.png, right.png, transparent.

Usage: blender -b <character>.blend --python-exit-code 1 -P tools/art/blender/silhouettes.py --
       --out DIR [--size 1024] [--hide _Prop_ ...]
"""

import argparse
import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

VIEWS = {"front": 0, "left": 90, "back": 180, "right": 270}


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--size", type=int, default=1024)
    ap.add_argument("--hide", nargs="*", default=[])
    opts = ap.parse_args(sys.argv[sys.argv.index("--") + 1 :])

    scene = bpy.context.scene
    for obj in scene.objects:
        if obj.type == "ARMATURE":
            obj.data.pose_position = "REST"
        if any(text in obj.name for text in opts.hide):
            obj.hide_render = True
    bpy.context.view_layer.update()

    depsgraph = bpy.context.evaluated_depsgraph_get()
    points = [
        obj.evaluated_get(depsgraph).matrix_world @ Vector(corner)
        for obj in scene.objects
        if obj.type == "MESH" and obj.visible_get() and not obj.hide_render
        for corner in obj.evaluated_get(depsgraph).bound_box
    ]
    low = Vector([min(p[i] for p in points) for i in range(3)])
    high = Vector([max(p[i] for p in points) for i in range(3)])
    centre = (low + high) / 2

    camera = scene.camera
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = max(high - low) * 1.1
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = opts.size
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA"
    for name, yaw in VIEWS.items():
        camera.location = centre + Matrix.Rotation(math.radians(yaw), 3, "Z") @ Vector((0, -10, 0))
        camera.rotation_euler = (math.pi / 2, 0, math.radians(yaw))
        scene.render.filepath = str(opts.out / f"{name}.png")
        bpy.ops.render.render(write_still=True)


main()
