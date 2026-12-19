"""Validate the saved studio rig, then render the four views and four loops."""
from math import pi, radians
from pathlib import Path
import runpy
import subprocess
import sys

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

character = HERE.name
prefix = character.title()+'_'
story = character == 'story'
producer = character == 'producer'
TOOLS = HERE.parents[2] / 'tools/art'
sys.path.insert(0, str(TOOLS))
from common import OUT, rel, sidecar
from blender.digits import check_digits, digits

source = HERE / (character+'.blend')
previews = HERE / 'renders'
previews.mkdir(exist_ok=True)
sprites = OUT / 'render'/character
bpy.ops.wm.open_mainfile(filepath=str(source))
scene = bpy.context.scene
rig = scene.objects[prefix+'Rig']
camera = scene.camera
meshes = [o for o in scene.objects if o.type == 'MESH']
props = {'story':['Prop_Book','Prop_Page'], 'qa':['Prop_Glass'],
         'producer':['Prop_Jar','Prop_Spoon']}[character]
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
glossy = {o.name for o in meshes for slot in o.material_slots if slot.material.node_tree.nodes[
    'Principled BSDF'].inputs['Roughness'].default_value < .3}
if producer:
    # Preserve the approved Pec materials on the ear and pocket tools.
    assert glossy.isdisjoint(prefix+p for p in props)
else:
    assert glossy and all(name.split('.')[0] in (prefix+'Jam', prefix+'Speck', prefix+'Print') for name in glossy)


check_digits(rig, scene.objects[prefix+'Body'])
hand_bones = {name for base, tip, parent, _ in digits() if parent.startswith('hand.')
              for name in (base, tip, parent)}


def collisions(working):
    graph = bpy.context.evaluated_depsgraph_get()
    body = scene.objects[prefix+'Body'].evaluated_get(graph)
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

    sleeves = ['Sleeve.L', 'Sleeve.R']
    clothes = sleeves + (['Tunic','Cape','Mantle','Scarf.L','Scarf.R','Hood','Wrap'] if story else
                         ['Shirt','Vest','Cuff.L','Cuff.R','Collar','Welt.L','Welt.R'])
    if producer:
        sleeves = []
        clothes = ['Apron','Pocket','Skirt','Sash','Straps','Brush','Wrench','Pencil','Buttons','Hem']
    head = ['Head','Ear.L','Ear.R']
    for name in clothes + head + (props if working else []):
        trees[name] = BVHTree.FromObject(scene.objects[prefix+name],graph)

    def clear(a, others):
        for b in others:
            assert not trees[a].overlap(trees[b]), (scene.frame_current, a, b)

    clear('Hands', ['Core'] + head)
    if producer:
        # The original skirt, straps and sash are fitted into the torso.
        clear('Hands',clothes)
        clear('Body',[p for p in clothes if p not in ('Skirt','Sash','Straps')])
    else:
        clear('Body',clothes)
    for sleeve in sleeves:
        clear(sleeve,head)
    if character == 'qa':
        for obj in meshes:
            if obj.name.startswith(prefix+'Jam'):
                assert trees['Cuff.L'].overlap(BVHTree.FromObject(obj,graph)), (scene.frame_current,obj.name)
        assert trees['Shirt'].overlap(BVHTree.FromObject(scene.objects[prefix+'Knot'],graph))
    if working:
        for prop in props:
            clear(prop, ['Body'] + clothes + head)

        def gap(prop, part):
            groups = {g.index for g in body.vertex_groups if g.name in hand_bones
                      and g.name.endswith(part)}
            return min(trees[prop].find_nearest(v.co)[3] for v in mesh.vertices
                       if any(g.group in groups and g.weight > .5 for g in v.groups))

        frame = scene.frame_current
        if story:
            assert gap('Prop_Book','.L') < .002, frame
            if 1 <= frame <= 5:
                assert gap('Prop_Page','.R') < .002, frame
        elif producer:
            assert gap('Prop_Jar','.L') < .002 and gap('Prop_Spoon','.R') < .002, frame
            jar = scene.objects['Producer_Prop_Jar'].evaluated_get(graph).data
            hits = trees['Prop_Spoon'].overlap(trees['Prop_Jar'])
            parts = {jar.materials[jar.polygons[j].material_index].name for _,j in hits}
            assert parts == {'Filling'}, (frame,parts)
        else:
            assert gap('Prop_Glass','.R') < .002, frame


def face_clear():
    graph = bpy.context.evaluated_depsgraph_get()
    toward = camera.matrix_world.to_3x3() @ Vector((0,0,1))
    eyes = []
    for side in 'LR':
        mesh = scene.objects[prefix+'Eye_'+side].evaluated_get(graph).data
        eyes.append(sum((v.co for v in mesh.vertices),Vector())/len(mesh.vertices))
    head = scene.objects[prefix+'Head'].evaluated_get(graph).data
    mouth = [v.co for f in head.polygons if head.materials[f.material_index].name in ('Lip','Smile')
             for v in (head.vertices[j] for j in f.vertices)]
    points = eyes+[sum(mouth,Vector())/len(mouth)]
    for name in props:
        mesh = scene.objects[prefix+name].evaluated_get(graph).data
        opaque = [p.vertices[:] for p in mesh.polygons if mesh.materials[p.material_index].name != 'Lens']
        tree = BVHTree.FromPolygons([v.co for v in mesh.vertices],opaque)
        for p in points:
            assert tree.ray_cast(p,toward)[0] is None, (scene.frame_current,name,p)
    if character == 'qa' and 4 <= scene.frame_current <= 8:
        centre = rig.pose.bones['glass'].matrix @ Vector((0,143/680,0))
        assert (centre-eyes[1]).cross(toward).length < .035, scene.frame_current


def curves(name):
    return {(c.data_path, c.array_index): [k.co[:] for k in c.keyframe_points]
            for layer in actions[name].layers for strip in layer.strips
            for bag in strip.channelbags for c in bag.fcurves}


def check_loop(name):
    rig.animation_data.action = actions[name]
    closed, moved = [], []
    seen = set()
    for frame in range(13):
        scene.frame_set(frame)
        pose = [p.matrix.copy() for p in rig.pose.bones]
        if frame == 0:
            initial = pose
        if frame == 12:
            assert all((a-b).magnitude < 1e-5 for x,y in zip(initial, pose)
                       for a,b in zip(x,y)), name
            break
        key = tuple(v for matrix in pose for row in matrix for v in row)
        assert key not in seen, (name, frame, 'Repeated pose')
        seen.add(key)
        lids = [scene.objects[prefix+'Lids.'+s].data.shape_keys.key_blocks for s in 'LR']
        if all(keys['Closed'].value > .99 for keys in lids):
            closed.append(frame)
        if any(abs(rig.pose.bones['pupil.'+side]['Blink']) > .001 for side in 'LR'):
            moved.append(frame)
        graph = bpy.context.evaluated_depsgraph_get()
        to_camera = camera.matrix_world.inverted()
        for obj in meshes:
            evaluated = obj.evaluated_get(graph)
            for corner in evaluated.bound_box:
                p = to_camera @ evaluated.matrix_world @ Vector(corner)
                assert max(abs(p.x), abs(p.y)) < camera.data.ortho_scale/2, (obj.name, frame)
        body = scene.objects[prefix+'Body'].evaluated_get(graph)
        floor = min(v.co.z for v in body.data.vertices)
        assert floor >= -.0001 and (name == prefix+'Done' or floor < .0001), (name,frame,floor)
        if name == prefix+'Done' and frame == 6:
            assert floor > .07
        collisions(name == prefix+'Working')
        if name == prefix+'Working':
            face_clear()

    assert (len(closed), len(moved)) == ((1, 1) if name == prefix+'Blink' else (0, 0)), (name, closed, moved)
    print(name, 'passed', flush=True)


check_loop(prefix+'Idle')
check_loop(prefix+'Blink')
check_loop(prefix+'Waiting')
check_loop(prefix+'Done')
check_loop(prefix+'Working')
# The blink is the idle plus the two Blink channels, so the app can swap its frames into the idle.
idle, blink = curves(prefix+'Idle'), curves(prefix+'Blink')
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
rig.animation_data.action = actions[prefix+'Idle']
scene.frame_set(0)
rig.data.pose_position = 'REST'
collisions(False)
head = scene.objects[prefix+'Head'].evaluated_get(bpy.context.evaluated_depsgraph_get())
z = [v.co.z for v in head.data.vertices]
assert .35 <= (max(z)-min(z))/max(z) <= .45
for prop in props:
    scene.objects[prefix+prop].hide_render = True
scene.render.resolution_x = scene.render.resolution_y = 1024
lights = [(o, o.matrix_world.copy()) for o in scene.objects if o.type == 'LIGHT']
height = {'story':731, 'qa':614, 'producer':680}[character]
camera.data.ortho_scale = height / (.88*680)
for view, yaw in [('front',0), ('left',90), ('back',180), ('right',-90)]:
    spin = Matrix.Rotation(radians(yaw), 4, 'Z')
    for light, original in lights:
        light.matrix_world = spin @ original
    camera.location = spin @ Vector((0,-4,height/1360))
    camera.rotation_euler = (pi/2,0,radians(yaw))
    path = previews / (view+'.png')
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    sidecar(path, 'jamgoblin', rel(HERE/'build.py'), f'{character.title()}, {view} rest view', sources=[source, Path(__file__)])

# Restore the saved camera and pass all four loops to the shared sprite renderer.
bpy.ops.wm.open_mainfile(filepath=str(source))
renderer = TOOLS / 'blender/render.py'
states = ('idle','working','waiting','done')
loops = ','.join(prefix+s.title()+':'+s for s in states)
sys.argv = [str(renderer), '--', '--loops', loops,
            '--blink', prefix+'Blink:idle', '--out', str(sprites)]
runpy.run_path(str(renderer), run_name='__main__')
for state in states:
    movie = previews / (state+'.mp4')
    subprocess.run(['ffmpeg', '-v', 'error', '-y', '-framerate', '12',
                    '-i', str(sprites/state/'%02d.png'), '-filter_complex',
                    'color=c=0xccced5:s=384x384:r=12[bg];[bg][0:v]overlay=shortest=1:format=auto',
                    '-frames:v', '12', '-c:v', 'libx264', '-crf', '14', '-pix_fmt', 'yuv420p',
                    '-movflags', '+faststart', str(movie)], check=True)
    sidecar(movie, 'jamgoblin', rel(HERE/'build.py'), f'{character.title()} {state}, 12 frames at 12 fps',
            sources=[source, Path(__file__), renderer])
