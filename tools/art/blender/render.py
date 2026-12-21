"""Renders the loops of one studio character to sprite frames (design file 49, docs/art/style.md section 4).

The sprite camera is orthographic, faces the character's front (the character faces negative Y) and looks down
30 degrees (owner, 2026-12-20; it was 15). The lights turn with the camera, as in Pec's build.py, so every view
has the same light. Every character shares one scale and one ground line (style.md section 4), so relative
heights show in the app. The script stops if a mesh leaves the frame in any frame of any loop.

With --blink, the blink action is rendered too, and only its frames that differ from the state's frames are
kept, as OUT/<state>/blink-NN.png. The app swaps them into that loop now and then.

Output: OUT/<state>/NN.png (00 to 11), transparent, SIZE x SIZE, and OUT/render.json with the settings and the
render seconds per frame.

Usage: blender -b <character>.blend --python-exit-code 1 -P tools/art/blender/render.py --
       --loops Art_Idle:idle,Art_Working:working [--blink Art_Blink:idle] --out tools/art/out/render/art
       [--frames 12] [--step 1] [--size 384] [--samples 22] [--glance]
"""

import argparse
import json
import math
import sys
import time
from pathlib import Path

import bpy
import numpy as np
from mathutils import Matrix, Vector

ELEVATION = math.radians(30)
FPS = 12
# Shared by every character: the frame is SCALE metres wide, and the ground point (0, 0, 0) sits GROUND of the
# frame height above the bottom edge.
SCALE = 1.4
GROUND = 0.1


def args():
    ap = argparse.ArgumentParser()
    ap.add_argument("--loops", required=True, help="ACTION:state pairs, comma separated")
    ap.add_argument("--blink", help="ACTION:state, the blink action and the loop it plays in")
    ap.add_argument("--out", type=Path, required=True)
    ap.add_argument("--frames", type=int, default=12)
    ap.add_argument("--step", type=int, default=1, help="scene frames between two sprite frames")
    ap.add_argument("--size", type=int, default=384)
    ap.add_argument("--samples", type=int, default=22)
    ap.add_argument("--glance", action="store_true", help="Render just the three idle blink poses with a glance")
    return ap.parse_args(sys.argv[sys.argv.index("--") + 1 :])


def use(rig, action):
    data = rig.animation_data or rig.animation_data_create()
    data.action = action
    if hasattr(data, "action_slot") and getattr(action, "slots", None):
        data.action_slot = action.slots[0]


def frames(action, opts):
    if opts.glance:
        return range(6, 9)
    start = int(action.frame_range[0])
    return [start + i * opts.step for i in range(opts.frames)]


def glance(rig, scene):
    """Keep the original blink. The gaze leads the head and the ears follow."""
    from states import move, rot, turn

    pose = rig.pose.bones
    yaw, nod = {"Producer": (10, -3), "Art": (-11, 3), "Code": (8, 6),
                "Story": (12, -2), "Audio": (7, 5), "Qa": (-12, -5)}[rig.name.split("_")[0]]
    for frame, head, eyes, ears in [(6, .35, 1, 0), (7, 1, 1, .45), (8, .6, .35, 1)]:
        scene.frame_set(frame)
        turn(pose, "head", rot("Z", yaw*head) @ rot("X", nod*head), frame)
        move(pose, "Gaze", (yaw*7*eyes, 0, -nod*6*eyes), frame)
        for side in (".L", ".R"):
            turn(pose, "ear_2"+side, rot("X", -7*ears), frame)


def same(a: Path, b: Path) -> bool:
    """True when two renders differ in fewer than 50 pixels by more than 2% in any channel."""
    one, two = bpy.data.images.load(str(a)), bpy.data.images.load(str(b))
    pixels = [np.empty(len(image.pixels), dtype=np.float32) for image in (one, two)]
    for image, values in zip((one, two), pixels):
        image.pixels.foreach_get(values)
        bpy.data.images.remove(image)
    changed = (np.abs(pixels[0] - pixels[1]).reshape(-1, 4).max(axis=1) > 0.02).sum()
    return changed < 50


def main():
    opts = args()
    scene = bpy.context.scene
    rig = next(obj for obj in scene.objects if obj.type == "ARMATURE")
    meshes = [obj for obj in scene.objects if obj.type == "MESH" and obj.visible_get()]
    loops = [pair.split(":") for pair in opts.loops.split(",")]
    if opts.glance:
        sys.path.insert(0, str(Path(__file__).parent))
        use(rig, bpy.data.actions[loops[0][0]])
        glance(rig, scene)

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

    camera.data.ortho_scale = SCALE
    camera.location = up * SCALE * (0.5 - GROUND) + back * 10

    # Every posed vertex must stay inside the shared frame (camera plane, ground point at 0). Bounding boxes
    # are not enough: at 30 degrees a box's front corner drops below the frame while the mesh does not.
    blink = opts.blink.split(":") if opts.blink else None
    for action_name, _ in loops + ([blink] if blink else []):
        use(rig, bpy.data.actions[action_name])
        for frame in frames(bpy.data.actions[action_name], opts):
            scene.frame_set(frame)
            depsgraph = bpy.context.evaluated_depsgraph_get()
            for obj in meshes:
                evaluated = obj.evaluated_get(depsgraph)
                mesh = evaluated.to_mesh()
                local = np.empty(len(mesh.vertices) * 3)
                mesh.vertices.foreach_get("co", local)
                evaluated.to_mesh_clear()
                world = np.c_[local.reshape(-1, 3), np.ones(len(local) // 3)] @ np.array(evaluated.matrix_world).T
                x, y = world[:, :3] @ np.array(right), world[:, :3] @ np.array(up) + SCALE * GROUND
                if len(x) and (np.abs(x).max() > SCALE / 2 or y.min() < 0 or y.max() > SCALE):
                    raise SystemExit(f"{obj.name} leaves the shared frame in {action_name} frame {frame}; "
                                     f"style.md section 4 says what to do")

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
        for index, frame in enumerate(frames(action, opts)):
            scene.frame_set(frame)
            filename = f"blink-{frame:02}.png" if opts.glance else f"{index:02}.png"
            render.filepath = str(opts.out / state / filename)
            started = time.time()
            bpy.ops.render.render(write_still=True)
            seconds.append(time.time() - started)
    if opts.glance:
        return
    if blink:
        action_name, state = blink
        use(rig, bpy.data.actions[action_name])
        for old in (opts.out / state).glob("blink-*.png"):
            old.unlink()
        for index, frame in enumerate(frames(bpy.data.actions[action_name], opts)):
            scene.frame_set(frame)
            file = opts.out / state / f"blink-{index:02}.png"
            render.filepath = str(file)
            bpy.ops.render.render(write_still=True)
            if same(file, opts.out / state / f"{index:02}.png"):
                file.unlink()
    report = {
        "loops": dict((state, action) for action, state in loops),
        "blink": dict([blink[::-1]]) if blink else {},
        "frames": opts.frames,
        "fps": FPS,
        "step": opts.step,
        "size": opts.size,
        "samples": opts.samples,
        "ortho_scale": SCALE,
        "ground": GROUND,
        "elevation_deg": round(math.degrees(ELEVATION)),
        "render_seconds_per_frame": round(sum(seconds) / len(seconds), 2),
    }
    (opts.out / "render.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report))


main()
