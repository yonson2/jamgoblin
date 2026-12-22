"""Bakes the studio motion into editable actions and renders the sprite frames (tools/art/README.md, "Motion").

blender -b --factory-startup -t 5 --python-exit-code 1 -P tools/art/blender/stage.py --
        CHARACTER... --acts ACT,... [--gpu] [--resume] [--check] [--preview [--big]] [--every N | --only N,...]

It writes OUT/motion/<character>/<act>/NNN.png, <act>.json (path, rate) and <character>-<act>.blend.
Acts: idle, mood, waiting, done, working, go, home, visit-<host>, and stool (the footstool of the station, alone).
--check only solves, and looks for jumps in and between the clips. --resume keeps the frames that exist.
--preview renders small frames with few samples, --big gives them the full size. --every renders one frame in N.
"""

import argparse
import json
import math
import sys
import time
import tomllib
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from blender import acts, posts, routes, stations
from blender.motion import FPS, Actor, quiet, write
from common import OUT, ROOT, rel, sidecar

MANIFEST = tomllib.loads((ROOT / "crates/jg-app/assets/studio/manifest.toml").read_text())
SCALE, GROUND, ELEVATION = 1.4, 0.1, math.radians(30)  # as render.py: one scale for every character
BELOW = 1 / 6  # of the width: room under the sprite square for the shadow, which falls to the front


def camera(scene):
    cam = scene.camera
    undo = Matrix.Rotation(-cam.rotation_euler.z, 4, "Z")
    for light in (o for o in scene.objects if o.type == "LIGHT"):
        light.matrix_world = undo @ light.matrix_world
    cam.data.type = "ORTHO"
    cam.rotation_euler = (math.pi / 2 - ELEVATION, 0, 0)
    turn = cam.rotation_euler.to_matrix()
    cam.data.sensor_fit = "HORIZONTAL"
    cam.data.ortho_scale = SCALE
    cam.location = turn @ Vector((0, SCALE * (0.5 - GROUND - BELOW / 2), 10))


def settings(scene, opts):
    r = scene.render
    r.engine = "CYCLES"
    scene.cycles.samples = 8 if opts.preview else 16
    scene.cycles.use_denoising = True
    if opts.gpu:
        prefs = bpy.context.preferences.addons["cycles"].preferences
        prefs.compute_device_type = "METAL"
        prefs.get_devices()
        for device in prefs.devices:
            device.use = device.type == "METAL"
        scene.cycles.device = "GPU"
        scene.cycles.denoising_use_gpu = True
    r.use_simplify = True
    r.simplify_subdivision_render = 2
    r.use_persistent_data = True
    r.film_transparent = True
    r.resolution_x = 192 if opts.preview and not opts.big else 384
    r.resolution_y = round(r.resolution_x * (1 + BELOW))
    r.resolution_percentage = 100
    r.image_settings.file_format = "PNG"
    r.image_settings.color_mode = "RGBA"
    r.use_stamp_filename = False
    r.fps = FPS
    scene.view_settings.view_transform = "Standard"
    scene.view_settings.look = "None"
    scene.view_settings.exposure = 0


def render(scene, folder, count, opts):
    folder.mkdir(parents=True, exist_ok=True)
    started = time.time()
    done = 0
    for frame in opts.only or range(0, count, opts.every):
        file = folder / f"{frame:03}.png"
        if file.exists() and opts.resume:
            continue
        scene.frame_set(frame)
        scene.render.filepath = str(file)
        bpy.ops.render.render(write_still=True)
        done += 1
    print(f"rendered {folder} {done} frames, {(time.time() - started) / max(1, done):.2f} s each", flush=True)


def carry(scene):
    """An object that moves the character through the room."""
    mover = bpy.data.objects.new("Mover", None)
    scene.collection.objects.link(mover)
    for obj in list(scene.objects):
        if not obj.parent and obj.type in ("MESH", "ARMATURE"):
            obj.parent = mover
    return mover


def furnish(name, scene, path=None, catch=True):
    """The floor and the footstool catch the shadow of the character. They are not in the picture themselves.

    Returns the pen of Story. path: where the character goes in the room, for a stool that stays behind.
    catch: False shows the stool itself, for its own picture.
    """
    tool = stations.props(name) if name in stations.STATIONS else None
    bpy.ops.mesh.primitive_plane_add(size=1.3)
    floor = bpy.context.object
    floor.name = "Floor"
    stool = scene.objects.get("Footstool")
    for obj in [floor, *(stool.children if stool and catch else ())]:
        obj.is_shadow_catcher = True
        obj.visible_diffuse = obj.visible_glossy = False  # the light on the character stays the same
    if stool:
        x, y, _, _ = stations.STATIONS[name]
        for frame, (px, py, _, _) in enumerate(path or []):
            sx, sy = routes.floor((x, y))
            stool.location = ((sx - px) / 1000, (sy - py) / 1000, 0)
            stool.keyframe_insert("location", frame=frame)
    return tool


def travel(actor, name, act, scene, objects):
    """A trip moves the character through the room, so the rig also gets a heading and a height."""
    spec = next(c for c in MANIFEST["character"] if c["id"] == name)
    scales = ()
    if act in ("go", "home"):
        post = posts.Post(actor, name, objects)
        frames = acts.perform(actor, post.track, hook=post.hook)
        station = stations.STATIONS.get(name, spec["anchor"])[:2]
        _, tip, angle = post.nib[-len(frames)] if post.tool else (0, None, None)
        frames, path, scales = routes.commute(actor, post, frames, spec["anchor"], station, act == "home")
    else:
        frames, path = routes.visit(actor, name, act.removeprefix("visit-"), spec["anchor"])
    mover = carry(scene)
    tool = furnish(name, scene, path) if act in ("go", "home") else furnish("", scene)
    if tool:
        tool.parent = mover
    if tool:
        # The pen keeps its place in the hand.
        poses = [actor.place("hand.R", R, M) for R, M, _ in frames]
        turn, at = poses[0 if act == "home" else -1]
        grip, offset = turn.inverted() @ angle, turn.inverted() @ (tip - at)
        size = tool.scale.copy()
        for frame, (turn, at) in enumerate(poses):
            tool.location, tool.rotation_euler = (at + turn @ offset) / 1000, (turn @ grip).to_euler()
            tool.scale = size * scales[frame]
            for key in ("location", "rotation_euler", "scale"):
                tool.keyframe_insert(key, frame=frame)
    for frame, (_, _, height, yaw) in enumerate(path):
        mover.rotation_euler.z, mover.location.z = yaw, height / 1000
        mover.keyframe_insert("rotation_euler", frame=frame)
        mover.keyframe_insert("location", frame=frame)
    return frames, [routes.pixels(x, y) for x, y, _, _ in path], scales, path


def room():
    """Where the work surfaces of the stations are."""
    bpy.ops.wm.open_mainfile(filepath=str(stations.ROOM))
    return {name: bpy.context.scene.objects[name].matrix_world.copy() for name in posts.TARGETS}


def work(actor, name, scene, objects):
    post = posts.Post(actor, name, objects)
    frames = acts.perform(actor, post.track, hook=post.hook)
    worst, when = max(post.errors)
    print(f"{name}: the hands miss by {worst:.2f} mm at most, at {when:.2f} s")
    if worst > 2.5:
        print("misses:", sorted({(round(t, 1), round(e)) for e, t in post.errors if e > 2.5}))
        raise SystemExit(f"{name}: a hand does not reach its work")
    mover = carry(scene)
    tool = furnish(name, scene)
    if tool:
        tool.parent = mover
    mover.rotation_euler.z, mover.location.z = math.radians(post.yaw), post.height / stations.PPM
    if tool:
        for frame, tip, angle in post.nib[-len(frames):]:
            tool.location, tool.rotation_euler = tip / 1000, angle.to_euler()
            tool.keyframe_insert("location", frame=frame)
            tool.keyframe_insert("rotation_euler", frame=frame)
    return frames


def stand(name, act):
    at_work = act in ("working", "go", "home")
    objects = room() if at_work and name in stations.STATIONS else {}
    source = ROOT / f"art-src/studio/{name}/{name}.blend"
    bpy.ops.wm.open_mainfile(filepath=str(source))
    scene = bpy.context.scene
    rig = scene.objects[name.title() + "_Rig"]
    base = bpy.data.actions[name.title() + ("_Working" if at_work and name in ("art", "producer") else "_Idle")]
    actor = Actor(rig, base)
    extra, scales = {}, ()
    if act == "stool":
        for obj in scene.objects:
            obj.hide_render = obj.type == "MESH"
        pen = furnish(name, scene, catch=False)
        for obj in pen.children if pen else ():
            obj.hide_render = True
        return scene, base, dict(frames=1, fps=FPS), [source, Path(stations.__file__)], []
    if act in acts.ACTS:
        track, gestures = acts.ACTS[act](actor)
        frames = acts.perform(actor, track, gestures)
        furnish("", scene)
    elif act == "working":
        frames = work(actor, name, scene, objects)
        _, _, yaw, height = stations.STATIONS.get(name, (0, 0, 0, 0))
        extra["post"] = [(0, 0, height * routes.MM, math.radians(yaw))] * len(frames)
        extra["anchor"] = list(stations.STATIONS[name][:2]) if name in stations.STATIONS else None
    else:
        frames, extra["path"], scales, extra["trip"] = travel(actor, name, act, scene, objects)
    action = base.copy()
    action.name = f"{name.title()}_Stage_{act.title()}"
    if act != "working":
        quiet(actor, frames, act != "home", act != "go")
    places = joints(actor, frames, extra.pop("trip", None) or extra.pop("post", None))
    write(actor, action, frames, scales)
    return scene, action, dict(frames=len(frames), fps=FPS, **extra), [source], places


FAST = 27.0  # mm a frame squared: more looks like a snap, not like a muscle
POP = 32.0  # mm: a frame that leaves the line of its neighbours
CUT = 12.0  # mm: between the last frame of a clip and the first frame of the next
HIDDEN = ("Gaze", "root", "prop", "brush", "palette", "jar", "spoon", "glass", "laptop", "book", "page")


def joints(actor, frames, path=None):
    """The place of every joint in each frame, in millimetres, in the room when there is a path."""
    out = []
    for i, (R, M, _) in enumerate(frames):
        D, H, places = {}, {}, {}
        for n in actor.order:
            p = actor.parent[n]
            turn = D[p] if p else Matrix.Identity(3)
            D[n] = turn @ R[n]
            H[n] = (H[p] if p else Vector()) + turn @ (actor.head[n] - (actor.head[p] if p else Vector()) + M.get(n, actor.shift[n]))
            if not n.startswith(HIDDEN):
                places[n] = H[n] + D[n] @ (actor.tail[n] - actor.head[n])
        if path:
            x, y, height, yaw = path[i]
            turn = Matrix.Rotation(yaw, 3, "Z")
            places = {n: turn @ v + Vector((x, y, height)) for n, v in places.items()}
        out.append(places)
    return out


def shift(a, b):
    """The step on the floor between two poses: a clip starts at its own place in the room."""
    move = sum((a[n] - b[n] for n in ("toe_big_tip.L", "toe_big_tip.R")), Vector()) / 2
    return Vector((move.x, move.y, 0))


def check(clips):
    """No joint jumps inside a clip, at the seam of a loop, or at a cut from one clip to the next."""
    bad = []

    def compare(name, runs):
        push = [{n: b[n] * 2 - a[n] - c[n] for n in a} for a, b, c in runs]
        fast = max((v.length, n, i + 1) for i, frame in enumerate(push) for n, v in frame.items())
        pops = [(max(((q[n] - (p[n] + r[n]) / 2).length, n) for n in q), i + 2) for i, (p, q, r) in enumerate(zip(push, push[1:], push[2:]))]
        print(f"  {name}: fastest {fast[0]:.0f} ({fast[1]}, frame {fast[2]}); pops", " ".join(f"{i}:{n}:{v:.0f}" for (v, n), i in pops if v > POP)[:300] or "none")
        if fast[0] > FAST or max(pops)[0][0] > POP:
            bad.append(name)

    for act, places in clips.items():
        run = places + places[:2] if act in acts.ACTS or act == "working" else places
        compare(act, list(zip(run, run[1:], run[2:])))
    rest = [act for act in clips if act in acts.ACTS]
    trips = [act for act in clips if act not in rest and act != "working"]
    cuts = [(a, b) for a in rest for b in rest if a != b]
    cuts += [(act, "idle") for act in trips if act != "go"] + [("idle", act) for act in trips if act != "home"]
    cuts += [("go", "working"), ("working", "home")]
    for a, b in cuts:
        if a in clips and b in clips:
            gap, bone = max(((clips[a][-1][n] - clips[b][0][n] - shift(clips[a][-1], clips[b][0])).length, n) for n in clips[b][0])
            if gap > CUT:
                print(f"  cut {a} to {b}: {gap:.1f} mm, {bone}")
                bad.append(f"{a} to {b}")
    return bad


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("characters", nargs="+")
    ap.add_argument("--acts", default="idle,waiting,done")
    ap.add_argument("--gpu", action="store_true")
    ap.add_argument("--preview", action="store_true")
    ap.add_argument("--resume", action="store_true")
    ap.add_argument("--every", type=int, default=1)
    ap.add_argument("--only", type=lambda text: [int(f) for f in text.split(",")], help="these frames only")
    ap.add_argument("--big", action="store_true", help="full-size frames in the preview folder")
    ap.add_argument("--check", action="store_true", help="only solve, and look for jumps")
    opts = ap.parse_args(sys.argv[sys.argv.index("--") + 1 :])
    out = OUT / ("motion-preview" if opts.preview else "motion")
    wrong = []
    for name in opts.characters:
        clips = {}
        for act in opts.acts.split(","):
            started = time.time()
            scene, action, data, sources, places = stand(name, act)
            clips[act] = places
            if opts.check:
                continue
            print(f"solved {name} {act}: {data['frames']} frames in {time.time() - started:.1f} s", flush=True)
            folder = out / name
            folder.mkdir(parents=True, exist_ok=True)
            (folder / f"{act}.json").write_text(json.dumps(data) + "\n")
            scene.frame_start, scene.frame_end = 0, data["frames"] - 1
            camera(scene)
            settings(scene, opts)
            if not opts.preview:
                blend = folder / f"{name}-{act}.blend"
                bpy.context.preferences.filepaths.save_version = 0
                bpy.context.preferences.filepaths.file_preview_type = "NONE"
                bpy.ops.wm.save_as_mainfile(filepath=str(blend), compress=True)
                sidecar(blend, "jamgoblin", rel(Path(__file__)), f"{name}, {act}.", sources=[*sources, Path(__file__)])
            render(scene, folder / act, data["frames"], opts)
        if opts.check:
            print(name)
            wrong += [f"{name}: {clip}" for clip in check(clips)]
    if wrong:
        raise SystemExit("Jumps in " + ", ".join(wrong))


main()
