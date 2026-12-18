"""Check the saved Art rig and rebuild the four views and both previews."""
from math import pi, radians
from pathlib import Path
import runpy
import subprocess
import sys

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

HERE = Path(__file__).resolve().parent
TOOLS = HERE.parents[2] / 'tools/art'
sys.path.insert(0, str(TOOLS))
from common import OUT, rel, sidecar
from blender.digits import check_digits, digits

source = HERE / 'art.blend'
previews = HERE / 'renders'
previews.mkdir(exist_ok=True)
sprites = OUT / 'render/art'
bpy.ops.wm.open_mainfile(filepath=str(source))
scene = bpy.context.scene
rig = scene.objects['Art_Rig']
camera = scene.camera
meshes = [o for o in scene.objects if o.type == 'MESH']
props = ['Prop_Brush', 'Prop_Palette']
actions = bpy.data.actions
assert (scene.frame_start, scene.frame_end, scene.render.fps) == (0, 11, 12)
assert scene.render.engine == 'CYCLES' and scene.cycles.samples == 22
assert camera.data.type == 'ORTHO' and abs(camera.rotation_euler.x-radians(75)) < 1e-5
assert sum(o.type == 'LIGHT' for o in scene.objects) == 4
for obj in meshes:
    assert obj.find_armature() == rig and obj.data.uv_layers, obj.name
    assert all(len(p.vertices) == 4 for p in obj.data.polygons), obj.name
    indices = {g.index for g in obj.vertex_groups if g.name in rig.data.bones}
    for v in obj.data.vertices:
        weights = [g.weight for g in v.groups if g.group in indices]
        assert len(weights) <= 4 and abs(sum(weights)-1) < .001, (obj.name, v.index)


check_digits(rig, scene.objects['Art_Body'])
hand_bones = {name for base, tip, parent, _ in digits() if parent.startswith('hand.')
              for name in (base, tip, parent)}


def collisions(working):
    graph = bpy.context.evaluated_depsgraph_get()
    body = scene.objects['Art_Body'].evaluated_get(graph)
    mesh = body.data
    hand_groups = {g.index for g in body.vertex_groups if g.name in hand_bones}
    fingers = {v.index for v in mesh.vertices if any(
        g.group in hand_groups and g.weight > .5 for g in v.groups)}
    points = [v.co.copy() for v in mesh.vertices]
    hands, core = [], []
    for f in mesh.polygons:
        ids = f.vertices[:]
        if fingers.issuperset(ids):
            hands.append(ids)
        elif fingers.isdisjoint(ids):
            core.append(ids)
    trees = {'Body': BVHTree.FromObject(body.original, graph),
             'Hands': BVHTree.FromPolygons(points, hands),
             'Core': BVHTree.FromPolygons(points, core)}
    clothes = ['Smock', 'Collar', 'Pocket', 'Jam', 'Spill', 'Sleeve.L', 'Sleeve.R']
    head = ['Head', 'Ear.L', 'Ear.R']
    for name in clothes + head + (props if working else []):
        trees[name] = BVHTree.FromObject(scene.objects['Art_'+name], graph)

    def clear(a, others):
        for b in others:
            assert not trees[a].overlap(trees[b]), (scene.frame_current, a, b)

    clear('Hands', ['Core'] + head)
    clear('Body', clothes)
    for sleeve in ['Sleeve.L', 'Sleeve.R']:
        clear(sleeve, ['Pocket', 'Jam', 'Spill'] + head)
    if working:
        clear(props[0], [props[1]])
        for prop in props:
            clear(prop, ['Core'] + clothes + head)


def check_loop(name):
    rig.animation_data.action = actions[name]
    closed = []
    for frame in range(13):
        scene.frame_set(frame)
        pose = [p.matrix.copy() for p in rig.pose.bones]
        if frame == 0:
            initial = pose
        if frame == 12:
            assert all((a-b).magnitude < 1e-5 for x,y in zip(initial, pose)
                       for a,b in zip(x,y)), name
            break
        if all(scene.objects['Art_Lids.'+s].data.shape_keys.key_blocks['Closed'].value > .99
               for s in 'LR'):
            closed.append(frame)
        graph = bpy.context.evaluated_depsgraph_get()
        to_camera = camera.matrix_world.inverted()
        for obj in meshes:
            evaluated = obj.evaluated_get(graph)
            for corner in evaluated.bound_box:
                p = to_camera @ evaluated.matrix_world @ Vector(corner)
                assert max(abs(p.x), abs(p.y)) < camera.data.ortho_scale/2, (obj.name, frame)
        collisions(name == 'Art_Working')
    if name == 'Art_Idle':
        assert len(closed) == 1
    print(name, 'passed', flush=True)


check_loop('Art_Idle')
check_loop('Art_Working')
# Hold the reach, then add Pec's bend test in the rig's coordinate system.
scene.frame_set(5)
rig.animation_data.action = None
for name, axis, degrees in [('spine', 'X', -12), ('chest', 'Z', 10)]:
    bone = rig.pose.bones[name]
    basis = bone.bone.matrix_local.to_3x3()
    bone.rotation_quaternion = (basis.inverted() @ Matrix.Rotation(
        radians(degrees), 3, axis) @ basis).to_quaternion()
collisions(True)
print('Reach and bend passed', flush=True)


# Register all views to the same ground line and scale as views.py.
rig.animation_data.action = actions['Art_Idle']
scene.frame_set(0)
rig.data.pose_position = 'REST'
collisions(False)
for prop in props:
    scene.objects['Art_'+prop].hide_render = True
scene.render.resolution_x = scene.render.resolution_y = 1024
lights = [(o, o.matrix_world.copy()) for o in scene.objects if o.type == 'LIGHT']
camera.data.ortho_scale = 749 / (.88*680)
for view, yaw in [('front',0), ('left',90), ('back',180), ('right',-90)]:
    spin = Matrix.Rotation(radians(yaw), 4, 'Z')
    for light, original in lights:
        light.matrix_world = spin @ original
    camera.location = spin @ Vector((0,-4,373.5/680))
    camera.rotation_euler = (pi/2,0,radians(yaw))
    path = previews / (view+'.png')
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    sidecar(path, 'jamgoblin', rel(Path(__file__)), f'Art, {view} rest view', sources=[source])

# Restore the saved camera and pass both actions to the shared sprite renderer.
bpy.ops.wm.open_mainfile(filepath=str(source))
renderer = TOOLS / 'blender/render.py'
sys.argv = [str(renderer), '--', '--loops', 'Art_Idle:idle,Art_Working:working', '--out', str(sprites)]
runpy.run_path(str(renderer), run_name='__main__')
for state in ('idle', 'working'):
    movie = previews / (state+'.mp4')
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-framerate', '12',
                    '-i', str(sprites/state/'%02d.png'), '-filter_complex',
                    'color=c=0xccced5:s=384x384:r=12[bg];[bg][0:v]overlay=shortest=1:format=auto',
                    '-frames:v', '12', '-c:v', 'libx264', '-crf', '14', '-pix_fmt', 'yuv420p',
                    '-movflags', '+faststart', str(movie)], check=True)
    sidecar(movie, 'jamgoblin', rel(Path(__file__)), f'Art {state}, 12 frames at 12 fps',
            sources=[source, renderer])
