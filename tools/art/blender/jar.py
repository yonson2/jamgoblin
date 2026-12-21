"""Render the sidebar icon from the studio jar with Blender -b room.blend -P tools/art/blender/jar.py."""
from math import radians
from pathlib import Path
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import ROOT, rel, sidecar

scene = bpy.context.scene
jar = scene.objects['Jam']
for obj in scene.objects:
    if obj.type in ('MESH', 'CURVE'):
        obj.hide_render = obj.parent != jar.parent or obj.name.startswith(('Seat', 'Foot'))

camera = scene.camera
camera.rotation_euler = (radians(77), 0, radians(6))
camera.location = jar.parent.matrix_world @ Vector((0, 0, 69)) + camera.rotation_euler.to_matrix() @ Vector((0, 0, 5))
camera.data.ortho_scale = .36
render = scene.render
render.resolution_x = render.resolution_y = 120
render.resolution_percentage = 100
render.film_transparent = True
render.image_settings.file_format = 'PNG'
render.image_settings.color_mode = 'RGBA'
path = ROOT / 'crates/jg-app/assets/jar.png'
render.filepath = str(path)
bpy.ops.render.render(write_still=True)
sidecar(path, 'jamgoblin', rel(Path(__file__)), 'Render the producer’s jar for the navigation bar.',
        sources=[Path(bpy.data.filepath), Path(__file__)])
