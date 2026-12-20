"""Validate and render the studio. Run in Blender on room.blend with -- --out DIR [--cast]."""
import argparse
import json
import math
from pathlib import Path
import subprocess
import sys
import time
import tomllib

import bpy
import numpy as np
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import OUT, ROOT, rel, sidecar

MANIFEST = ROOT / 'crates/jg-app/assets/studio/manifest.toml'
WIDTH, HEIGHT = 1024, 768  # room pixels: the app's layout units, as in the manifest
PIXELS = 2  # image pixels per room pixel, so the room stays sharp on 2x screens
HORIZON = 260
EDGE = 16


def check(scene, cast):
    camera = scene.camera
    view = camera.matrix_world.inverted()
    scale = WIDTH / camera.data.ortho_scale

    def project(p):
        v = view @ p
        return Vector((WIDTH/2+v.x*scale, HEIGHT/2-v.y*scale))

    if (camera.data.type != 'ORTHO' or abs(scale-192/1.4) > .001 or
            max(abs(a-b) for a,b in zip(camera.rotation_euler, (math.pi/3,0,0))) > 1e-5 or
            camera.data.shift_x or camera.data.shift_y):
        raise ValueError('Expected the unshifted 30 degree studio camera at 192 px per 1.4 m')
    if (project(Vector((0,0,0)))-Vector((512,580.8))).length > 1:
        raise ValueError('The world origin must project to the producer feet')

    wall = scene.objects['Wall']
    floor = scene.objects['Floor']
    wall_base = [wall.matrix_world @ Vector(p) for p in wall.bound_box]
    if (wall.hide_render or floor.hide_render or
            abs(max(project(p).y for p in wall_base)-HORIZON) > .1 or
            abs(max((floor.matrix_world @ Vector(p)).z for p in floor.bound_box)) > .0001):
        raise ValueError('The wall must meet the floor at y = 260 px')

    spots = {}
    boxes = []
    if {o.name for o in scene.objects if o.name.startswith('Room_Spot_')} != {'Room_Spot_'+c['id'] for c in cast}:
        raise ValueError('Room spots must match the studio manifest')
    for actor in cast:
        name, (x, y) = actor['id'], actor['anchor']
        spot = scene.objects['Room_Spot_'+name]
        pos = spot.matrix_world.translation
        pixel = project(pos)
        if spot.type != 'EMPTY' or abs(pos.z) > .0001 or (pixel-Vector((x,y-19.2))).length > 1:
            raise ValueError(f'{spot.name} at {tuple(pixel)} must be on the floor at {(x,y-19.2)}')
        spots[name] = [round(v, 2) for v in pixel]
        boxes.extend([(name, pos.y, x-96, y-192, x+96, y), (name+' label', pos.y, x-110, y, x+110, y+60)])

    errors = []
    graph = bpy.context.evaluated_depsgraph_get()
    for obj in graph.objects:
        if obj.hide_render or obj.type in ('EMPTY', 'LIGHT', 'CAMERA'):
            continue
        corners = [obj.matrix_world @ Vector(p) for p in obj.bound_box]
        xs, ys = zip(*(project(p) for p in corners))
        left, right, top, bottom = min(xs), max(xs), min(ys), max(ys)
        if obj.name in ('Wall', 'Floor'):
            continue
        if left < EDGE or right > WIDTH-EDGE or top < 100:
            errors.append(f'{obj.name} enters plain margin at x {left:.2f}..{right:.2f}, y {top:.2f}')
        # The floor covering lies under the producer. Keep the exception below 8 cm.
        if obj.parent and obj.parent.name == 'Round rug' and max(p.z for p in corners) < .08:
            continue
        near = min(p.y for p in corners)
        for label, depth, x0, y0, x1, y1 in boxes:
            if near < depth and left < x1 and right > x0 and top < y1 and bottom > y0:
                errors.append(f'{obj.name} in front of {label} at x {left:.2f}..{right:.2f}, y {top:.2f}..{bottom:.2f}')
    if errors:
        raise ValueError('\n'.join(errors))
    return spots


def edge_colors(path):
    raw = subprocess.check_output(['ffmpeg', '-v', 'error', '-i', str(path), '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-'])
    rgb = np.frombuffer(raw, np.uint8).reshape(HEIGHT*PIXELS, WIDTH*PIXELS, 3)
    edges = np.concatenate((rgb[:, :EDGE*PIXELS], rgb[:, -EDGE*PIXELS:]), axis=1)

    def mean(rows):
        return '#'+np.rint(rows.mean(axis=(0,1))).astype(np.uint8).tobytes().hex()

    return mean(edges[:HORIZON*PIXELS]), mean(edges[HORIZON*PIXELS:])


def preview(background, cast, target):
    inputs, filters, frames = [], [], []
    layer = '[0:v]'
    for i, actor in enumerate(cast, 1):
        frame = OUT / 'render' / actor['id'] / 'idle/00.png'
        frames.append(frame)
        inputs.extend(['-i', str(frame)])
        x, y = actor['anchor']
        filters.append(f'[{i}:v]scale={192*PIXELS}:{192*PIXELS}:flags=lanczos[s{i}]')
        filters.append(f'{layer}[s{i}]overlay={(x-96)*PIXELS}:{(y-192)*PIXELS}:format=rgb[v{i}]')
        layer = f'[v{i}]'
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-i', str(background), *inputs, '-filter_complex',
                    ';'.join(filters), '-map', layer, '-frames:v', '1', '-pix_fmt', 'rgb24', str(target)], check=True)
    return frames


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('--cast', action='store_true')
    opts = parser.parse_args(sys.argv[sys.argv.index('--')+1:])
    scene = bpy.context.scene
    cast = tomllib.loads(MANIFEST.read_text())['character']
    render = scene.render
    render.engine = 'CYCLES'
    scene.cycles.samples = 22
    render.resolution_x, render.resolution_y = WIDTH, HEIGHT
    render.resolution_percentage = 100 * PIXELS
    render.pixel_aspect_x = render.pixel_aspect_y = 1
    render.film_transparent = render.use_stamp = False
    render.image_settings.file_format = 'PNG'
    render.image_settings.color_mode = 'RGB'
    render.image_settings.color_depth = '8'
    scene.view_settings.view_transform = 'Standard'
    scene.view_settings.look = 'None'
    scene.view_settings.exposure = 0
    bpy.context.view_layer.update()
    spots = check(scene, cast)
    output = opts.out.resolve()
    output.mkdir(exist_ok=True, parents=True)
    path = output / 'background.png'
    render.filepath = str(path)
    started = time.perf_counter()
    bpy.ops.render.render(write_still=True)
    seconds = time.perf_counter()-started
    sources = [Path(bpy.data.filepath), MANIFEST, Path(__file__)]
    sidecar(path, 'jamgoblin', rel(Path(__file__)), 'Render the studio room, without the cast.', sources=sources)
    wall, floor = edge_colors(path)
    report = dict(width=WIDTH, height=HEIGHT, pixels=PIXELS, camera=scene.camera.data.type, elevation_deg=30,
                  ortho_scale=scene.camera.data.ortho_scale, location=list(scene.camera.location),
                  feet_px=spots, samples=scene.cycles.samples, render_seconds=round(seconds, 2),
                  horizon=HORIZON, edge_px=EDGE, wall=wall, floor=floor)
    (output / 'render.json').write_text(json.dumps(report, indent=2)+'\n')
    print(json.dumps(report))
    if opts.cast:
        target = output / 'with-cast.png'
        frames = preview(path, cast, target)
        sidecar(target, 'jamgoblin', rel(Path(__file__)), 'Preview the room with the six idle sprites at their anchors.',
                sources=sources+frames)


main()
