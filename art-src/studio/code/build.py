"""Check the saved Code rig and rebuild the four views, all four previews and the sprite frames with the blink."""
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

source = HERE / 'code.blend'
previews = HERE / 'renders'
previews.mkdir(exist_ok=True)
sprites = OUT / 'render/code'
bpy.ops.wm.open_mainfile(filepath=str(source))
scene = bpy.context.scene
rig = scene.objects['Code_Rig']
camera = scene.camera
meshes = [o for o in scene.objects if o.type == 'MESH']
props = ['Prop_Laptop']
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
# The chest heart is jam. The laptop sticker is matte.
glossy = {o.name for o in meshes for slot in o.material_slots if slot.material.node_tree.nodes[
    'Principled BSDF'].inputs['Roughness'].default_value < .3}
assert glossy and all(name.split('.')[0] == 'Code_Jam' for name in glossy), glossy


check_digits(rig, scene.objects['Code_Body'])
hand_bones = {name for base, tip, parent, _ in digits() if parent.startswith('hand.')
              for name in (base, tip, parent)}


def collisions(working):
    graph = bpy.context.evaluated_depsgraph_get()
    body = scene.objects['Code_Body'].evaluated_get(graph)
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
    clothes = ['Cardigan', 'Collar', 'Hem', 'Band', 'Pocket.L', 'Pocket.R',
               'Sleeve.L', 'Sleeve.R', 'Cuff.L', 'Cuff.R']
    head = ['Head', 'Ear.L', 'Ear.R']
    face = ['Rim.L', 'Rim.R', 'Lids.L', 'Lids.R']
    for name in clothes + head + face + (props if working else []):
        trees[name] = BVHTree.FromObject(scene.objects['Code_'+name], graph)

    def clear(a, others):
        for b in others:
            assert not trees[a].overlap(trees[b]), (scene.frame_current, a, b)

    clear('Hands', ['Core'] + head)
    clear('Body', clothes)
    for sleeve in ['Sleeve.L', 'Sleeve.R']:
        clear(sleeve, ['Pocket.L', 'Pocket.R'] + head)
    for side in ['.L', '.R']:
        clear('Rim'+side, ['Lids'+side])
    if working:
        for prop in props:
            clear(prop, ['Body'] + clothes + head)
        laptop = trees['Prop_Laptop']
        cuff = scene.objects['Code_Cuff.L'].evaluated_get(graph)
        assert any(laptop.find_nearest(v.co,.001)[0] is not None for v in cuff.data.vertices), (
            scene.frame_current, 'Left forearm lost contact')
        if scene.frame_current % 3 == 0:
            tip = 'index_tip.R' if scene.frame_current % 6 == 0 else 'middle_tip.R'
            index = body.vertex_groups[tip].index
            deck = scene.objects['Code_Prop_Laptop'].evaluated_get(graph).data
            hits = (laptop.find_nearest(v.co) for v in mesh.vertices
                    if any(g.group == index and g.weight > .5 for g in v.groups))
            gap = min(distance for _,_,i,distance in hits
                      if deck.materials[deck.polygons[i].material_index].name == 'Key')
            assert gap < .002, (scene.frame_current,tip,gap)
            print('Key contact', scene.frame_current, tip, round(gap*1000,2), 'mm', flush=True)


def face_clear():
    """No prop is between the sprite camera and the eyes, the brows, the nose or the mouth."""
    graph = bpy.context.evaluated_depsgraph_get()
    toward = camera.matrix_world.to_3x3() @ Vector((0,0,1))
    points = []
    for obj in meshes:
        part = obj.name.removeprefix('Code_').split('.')[0]
        mesh = obj.evaluated_get(graph).data
        if part in ('Eye_L', 'Eye_R', 'Lids', 'Brows', 'Freckle', 'Tooth', 'Rim', 'Bridge'):
            points += [v.co for v in mesh.vertices]
        elif part == 'Head':
            mouth = [i for i, slot in enumerate(obj.material_slots) if slot.material.name in ('Lip', 'Smile')]
            points += [mesh.vertices[i].co for f in mesh.polygons if f.material_index in mouth
                       for i in f.vertices]
    for prop in props:
        tree = BVHTree.FromObject(scene.objects['Code_'+prop], graph)
        assert all(tree.ray_cast(p+toward*.002, toward)[0] is None for p in points), (
            scene.frame_current, prop)


def curves(name):
    return {(c.data_path, c.array_index): [k.co[:] for k in c.keyframe_points]
            for layer in actions[name].layers for strip in layer.strips
            for bag in strip.channelbags for c in bag.fcurves}


def check_loop(name):
    rig.animation_data.action = actions[name]
    closed, moved = [], []
    for frame in range(13):
        scene.frame_set(frame)
        pose = [p.matrix.copy() for p in rig.pose.bones]
        if frame == 0:
            initial = pose
        if frame == 12:
            assert all((a-b).magnitude < 1e-5 for x,y in zip(initial, pose)
                       for a,b in zip(x,y)), name
            break
        lids = [scene.objects['Code_Lids.'+s].data.shape_keys.key_blocks for s in 'LR']
        if all(keys['Closed'].value > .99 for keys in lids):
            closed.append(frame)
        if any(abs(rig.pose.bones['pupil.'+side]['Blink']-.36) > .001 for side in 'LR'):
            moved.append(frame)
        graph = bpy.context.evaluated_depsgraph_get()
        to_camera = camera.matrix_world.inverted()
        for obj in meshes:
            evaluated = obj.evaluated_get(graph)
            for corner in evaluated.bound_box:
                p = to_camera @ evaluated.matrix_world @ Vector(corner)
                assert max(abs(p.x), abs(p.y)) < camera.data.ortho_scale/2, (obj.name, frame)
        if name == 'Code_Done':
            body = scene.objects['Code_Body'].evaluated_get(graph)
            floor = min(v.co.z for v in body.data.vertices)
            assert floor > .001 if 3 <= frame <= 9 else abs(floor) < .001, (frame, floor)
        collisions(name == 'Code_Working')
        if name == 'Code_Working':
            face_clear()

    # Code's relaxed eyelids use a partial blink.
    assert (len(closed), len(moved)) == ((1, 1) if name == 'Code_Blink' else (0, 0)), (name, closed, moved)
    print(name, 'passed', flush=True)


check_loop('Code_Waiting')
check_loop('Code_Done')
check_loop('Code_Idle')
check_loop('Code_Blink')
check_loop('Code_Working')
# The blink is the idle plus the two Blink channels, so the app can swap its frames into the idle.
idle, blink = curves('Code_Idle'), curves('Code_Blink')
assert idle.keys() == blink.keys()
assert all(idle[c] == blink[c] for c in idle if 'Blink' not in c[0])
# Hold the reach, then add Pec's bend test in the rig's coordinate system.
scene.frame_set(5)
rig.animation_data.action = None
for name, axis, degrees in [('spine', 'X', 12), ('chest', 'Z', 10)]:
    bone = rig.pose.bones[name]
    basis = bone.bone.matrix_local.to_3x3()
    bone.rotation_quaternion = (basis.inverted() @ Matrix.Rotation(
        radians(degrees), 3, axis) @ basis).to_quaternion()
collisions(True)
print('Reach and bend passed', flush=True)


# Register all views to the same ground line and scale as views.py.
rig.animation_data.action = actions['Code_Idle']
scene.frame_set(0)
rig.data.pose_position = 'REST'
collisions(False)
head = scene.objects['Code_Head'].evaluated_get(bpy.context.evaluated_depsgraph_get())
z = [v.co.z for v in head.data.vertices]
assert .35 <= (max(z)-min(z))/max(z) <= .45
for prop in props:
    scene.objects['Code_'+prop].hide_render = True
scene.render.resolution_x = scene.render.resolution_y = 1024
lights = [(o, o.matrix_world.copy()) for o in scene.objects if o.type == 'LIGHT']
camera.data.ortho_scale = 789 / (.88*680)
for view, yaw in [('front',0), ('left',90), ('back',180), ('right',-90)]:
    spin = Matrix.Rotation(radians(yaw), 4, 'Z')
    for light, original in lights:
        light.matrix_world = spin @ original
    camera.location = spin @ Vector((0,-4,394/680))
    camera.rotation_euler = (pi/2,0,radians(yaw))
    path = previews / (view+'.png')
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    sidecar(path, 'jamgoblin', rel(Path(__file__)), f'Code, {view} rest view', sources=[source])

# Restore the saved camera and pass all four loops to the shared sprite renderer.
bpy.ops.wm.open_mainfile(filepath=str(source))
renderer = TOOLS / 'blender/render.py'
sys.argv = [str(renderer), '--', '--loops', 'Code_Idle:idle,Code_Working:working,Code_Waiting:waiting,Code_Done:done',
            '--blink', 'Code_Blink:idle', '--out', str(sprites)]
runpy.run_path(str(renderer), run_name='__main__')
for state in ('idle', 'working', 'waiting', 'done'):
    movie = previews / (state+'.mp4')
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-framerate', '12',
                    '-i', str(sprites/state/'%02d.png'), '-filter_complex',
                    'color=c=0xccced5:s=384x384:r=12[bg];[bg][0:v]overlay=shortest=1:format=auto',
                    '-frames:v', '12', '-c:v', 'libx264', '-crf', '14', '-pix_fmt', 'yuv420p',
                    '-movflags', '+faststart', str(movie)], check=True)
    sidecar(movie, 'jamgoblin', rel(Path(__file__)), f'Code {state}, 12 frames at 12 fps',
            sources=[source, renderer])
