"""Bake the studio work loops. blender -b -t 3 -P tools/art/blender/stations.py -- art code audio story qa"""
import json
from math import atan2, cos, sin, tau
from pathlib import Path
import runpy
import sys

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import OUT, ROOT, rel, sidecar
from blender.room_parts import PPM, ball, box, point, rod, tint
from blender.states import move, palm, reach, rot, turn

ROOM = ROOT / 'art-src/studio/room/room.blend'
# Centre of the sprite's bottom edge, yaw, and height of the step in room pixels.
STATIONS = {
    'art': (156, 375, -86, 0),
    'code': (853, 671, 131, 0),
    'audio': (846, 361, 126, 21),
    'story': (250, 668, 147, 15),
    'qa': (399, 352, -151, 30),
}


def surface(obj, graph, offset=Vector()):
    mesh = obj.evaluated_get(graph)
    return BVHTree.FromPolygons([mesh.matrix_world @ v.co + offset for v in mesh.data.vertices],
                                [p.vertices[:] for p in mesh.data.polygons])


def furniture():
    graph = bpy.context.evaluated_depsgraph_get()
    groups = {name: {} for name in (*STATIONS, 'producer', 'tufted', 'discarded')}
    for obj in bpy.context.scene.objects:
        if obj.type != 'MESH':
            continue
        parent = obj
        while parent.parent:
            parent = parent.parent
        name = parent.name.split(' ')[0].lower()
        if name in groups:
            groups[name][obj.name] = surface(obj, graph)
    return groups


def check_clearance(actor, meshes, path=None):
    scene = bpy.context.scene
    scene.render.use_simplify = True
    scene.render.simplify_subdivision = 1
    parts = ('_Body', '_Head', '_Prop_Brush', '_Prop_Palette', '_Tunic', '_Cardigan', '_Hoodie',
             '_Vest', '_Smock', '_Cape', '_Sleeve.L', '_Sleeve.R', 'Pen', 'Step')
    for frame, (x, y) in enumerate(path or [STATIONS[actor][:2]]*12):
        offset = point(x, y-19.2)
        scene.frame_set(frame)
        graph = bpy.context.evaluated_depsgraph_get()
        for obj in scene.objects:
            if obj.type != 'MESH' or obj.hide_render or not obj.name.endswith(parts):
                continue
            body = surface(obj, graph, offset)
            for name, prop in meshes.items():
                contact = (actor, obj.name, name.split('.')[0])
                if contact in {('qa', 'Qa_Body', 'Fire'), ('code', 'Code_Body', 'Key'),
                               ('audio', 'Audio_Body', 'Natural'), ('art', 'Art_Prop_Brush', 'Hills')}:
                    continue
                assert not body.overlap(prop), (frame, obj.name, name)


def props(actor):
    if STATIONS[actor][3]:
        h = STATIONS[actor][3]
        step = bpy.data.objects.new('Footstool', None)
        bpy.context.scene.collection.objects.link(step)
        step.scale = (1/PPM,)*3
        wood = tint('Beech', 'cc844c')
        for s in (-1, 1):
            box(step, 'Foot', wood, (s*15, 0, (h-6)/2), (7, 27, h-6), 2)
        box(step, 'Step', tint('Lacquer', '954356'), (0, 0, h-4), (47, 31, 8), 3)
    if actor == 'story':
        base = bpy.data.objects.new('Pen grip', None)
        bpy.context.scene.collection.objects.link(base)
        base.scale = (1/PPM,)*3
        ink = tint('Nib', '403046')
        rod(base, 'Nib', ink, (0, 0, 0), (0, 0, 6), .4, .25, 2)
        rod(base, 'Pen', tint('Barrel', 'bd5633'), (0, 0, 5), (0, 0, 28), 2, .8)
        rod(base, 'Ring', tint('Brass', 'ffb747'), (0, 0, 22), (0, 0, 26), 2.3, .6)
        ball(base, 'End', ink, (0, 0, 28), (2, 2, 3))
        return base


def delta(bone):
    return bone.matrix.to_3x3() @ bone.bone.matrix_local.to_3x3().inverted()


def bake(actor, objects, preview):
    x, y, yaw, height = STATIONS[actor]
    basis = rot('Z', yaw)
    origin = point(x, y-19.2, height)

    def target(name, xyz):
        return basis.transposed() @ (objects[name] @ Vector(xyz) - origin) * PPM

    source = ROOT / f'art-src/studio/{actor}/{actor}.blend'
    bpy.ops.wm.open_mainfile(filepath=str(source))
    scene = bpy.context.scene
    title = actor.title()
    rig = scene.objects[title+'_Rig']
    pose = rig.pose.bones
    action = bpy.data.actions[title+('_Working' if actor == 'art' else '_Idle')].copy()
    action.name = title+'_Station'
    rig.animation_data.action = action
    rig.animation_data.action_slot = action.slots[0]
    scene.frame_set(0)
    tool = props(actor)
    if actor == 'art':
        brush = scene.objects['Art_Prop_Brush'].evaluated_get(bpy.context.evaluated_depsgraph_get())
        axis = (pose['brush'].tail-pose['brush'].head).normalized()
        start = delta(pose['hand.R'])
        local = start.inverted()
        grip = [local @ (v.co-pose['hand.R'].head)*PPM for v in brush.data.vertices]
        tip = max(grip, key=(local@axis).dot)
        normal = target('Canvas', (0,-1,0))-target('Canvas', (0,0,0))
    scene.render.use_simplify = True
    scene.render.simplify_subdivision = 0
    feet = [pose['foot.'+side].head.copy() for side in 'LR']

    def place(sign, wrist, hand):
        side = '.L' if sign == 1 else '.R'
        bone = pose['upper_arm'+side]
        offset = wrist/PPM - bone.head
        span = bone.bone.length + pose['forearm'+side].bone.length
        if offset.length > span:
            raise ValueError(f'{actor} {i} {side} reach {offset.length*PPM:.2f} > {span*PPM:.2f}, wrist {wrist}')
        reach(pose, side, offset*1000, (sign, .18, -.85), hand, i, delta(bone.parent))

    def press(sign, contact, lift):
        side = '.L' if sign == 1 else '.R'
        # Both palms down, thumbs inside. Curl each digit before solving for the key.
        down = rot('Z', -180+sign*11) @ rot('X', (-2 if actor == 'qa' else -10)+lift)
        if sign == 1:
            down = down @ Matrix.Diagonal((-1,1,1))
        hand = down @ palm(sign).inverted()
        for digit, angle in [('index', 34-lift*2), ('middle', 19), ('little', 10), ('thumb', 4)]:
            for part, factor in [('', 1), ('_tip', .65)]:
                turn(pose, digit+part+side, rot(palm(sign).col[0], sign*angle*factor), i)
        bpy.context.view_layer.update()
        wrist = pose['hand'+side]
        end = pose['index_tip'+side]
        offset = hand @ delta(wrist).inverted() @ (end.tail-wrist.head)*PPM
        place(sign, contact + Vector((0,0,lift+1.1)) - offset, hand)
        bpy.context.view_layer.update()
        assert (end.tail*PPM-contact-Vector((0,0,lift+1.1))).length < .1

    glance = {'art': 0, 'audio': -39, 'story': -49, 'code': -26, 'qa': 35}[actor]
    for i in range(13):
        scene.frame_set(i)
        t = tau*(i%12)/12
        beat = sin(t*2) if actor == 'audio' else sin(t)
        turn(pose, 'spine', rot('Z', 3*sin(t)) @ rot('X', 3+2*beat), i)
        turn(pose, 'chest', rot('Y', 2*cos(t)), i)
        turn(pose, 'head', rot('X', (15 if actor in ('audio','story') else 5)+5*beat)
             @ rot('Z', glance + 6*sin(t-.4)) @ rot('Y', 4*cos(t-.6)), i)
        move(pose, 'Gaze', (30*sin(t)-2*glance,0,-60 if actor != 'qa' else 20), i)
        bpy.context.view_layer.update()
        if actor == 'art':
            # Add a highlight on the near face of the right hill. Lift off along the canvas normal.
            u = .5-.5*cos(t)
            lift = 9*max(0,-sin(t))**2
            wet = target('Canvas', (27+3*sin(t),-7.5-lift,-12-9*u))
            direction = wet-pose['upper_arm.R'].head*PPM
            hand = (start@tip).rotation_difference(direction).to_matrix() @ start
            along = direction.normalized()
            out = along.cross(hand@local@axis)
            into = along.cross(-normal)
            hand = Matrix.Rotation(atan2(along.dot(out.cross(into)),out.dot(into)),3,along) @ hand
            # The rounded wet bristles touch first. The grip stays rigid as the wrist turns.
            contact = min(grip, key=(hand.transposed()@normal).dot)
            place(-1, wet-hand@contact, hand)
            bpy.context.view_layer.update()
            assert (pose['hand.R'].head*PPM+delta(pose['hand.R'])@contact-wet).length < .1
            graph = bpy.context.evaluated_depsgraph_get()
            tool_mesh = BVHTree.FromObject(scene.objects['Art_Prop_Brush'],graph)
            for part in ('Head','Eye_L','Eye_R','Smock','Prop_Palette','Sleeve.R'):
                assert not tool_mesh.overlap(BVHTree.FromObject(scene.objects['Art_'+part],graph)), (i,part)
        elif actor == 'story':
            nib = target('Manuscript.003', (-5+4*sin(t), -16+1.2*sin(3*t), 2.5+5*max(0,-cos(t))**2))
            angle = rot('Y', -16+4*cos(t)) @ rot('X', -39)
            tool.location = nib/PPM
            tool.rotation_euler = angle.to_euler()
            for key in ('location','rotation_euler'):
                tool.keyframe_insert(key,frame=i)
            palm_down = rot('Z',-177) @ rot('X',-18)
            for digit, bend in [('index',56),('middle',55),('little',45),('thumb',48)]:
                turn(pose,digit+'.R',rot(palm(-1).col[0],-bend),i)
                turn(pose,digit+'_tip.R',rot(palm(-1).col[0],-58),i)
            place(-1,nib+angle@Vector((0,0,10))-palm_down@Vector((1,11,-2)),palm_down@palm(-1).inverted())
        elif actor == 'qa':
            press(1, target('Fire', (1,-3.7,2.1)), 4*(.5-.5*cos(2*t)))
        elif actor == 'audio':
            key = target('Audio • keyboard', (-33.6+3.2*cos(t),-20,75))
            press(-1, key, 7*sin(t)**2)
        else:
            for s in (1,-1):
                key = target('Keyboard', (-9.9*s-13.2+3.3*sin(t)**3, -7, 7))
                press(s, key, 3*(1-s*cos(2*t)))
        bpy.context.view_layer.update()
        for foot, side in zip(feet,'LR'):
            assert (foot-pose['foot.'+side].head).length*PPM < .15, (actor,i,side)

    scene.render.use_simplify = False
    root = bpy.data.objects.new('Studio pose', None)
    scene.collection.objects.link(root)
    for obj in list(scene.objects):
        if not obj.parent and obj.type in ('MESH','ARMATURE'):
            obj.parent = root
    root.rotation_euler.z = yaw*tau/360
    root.location.z = height/PPM
    if actor == 'story':
        tool.parent = root
    scene.frame_set(0)
    print('Station ready:',actor,flush=True)
    if preview == 'check':
        return
    out = OUT/('stations' if preview == 'full' else 'previews')/actor
    out.mkdir(parents=True, exist_ok=True)
    (out/'anchor.json').write_text(json.dumps([x,y])+'\n')
    if preview == 'full':
        blend = out/f'{actor}.blend'
        bpy.context.preferences.filepaths.save_version = 0
        bpy.context.preferences.filepaths.file_preview_type = 'NONE'
        bpy.ops.wm.save_as_mainfile(filepath=str(blend),compress=True)
        sidecar(blend,'jamgoblin',rel(Path(__file__)),f'{title} working at the studio station.',
                sources=[source,ROOM,Path(__file__)])
    sys.argv = ['blender','--','--loops',action.name+':working','--out',str(out)]
    if preview == 'test':
        sys.argv += ['--samples','4','--frames','1']
    runpy.run_path(str(Path(__file__).with_name('render.py')),run_name='__main__')


if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--')+1:]
    mode = args.pop(0) if args[0] in ('check','test') else 'full'
    bpy.ops.wm.open_mainfile(filepath=str(ROOM))
    objects = {name: bpy.context.scene.objects[name].matrix_world.copy()
               for name in ('Canvas', 'Keyboard', 'Audio • keyboard', 'Manuscript.003', 'Fire')}
    if mode == 'check':
        props_by_actor = furniture()
    for name in args:
        bake(name, objects, mode)
        if mode == 'check':
            check_clearance(name, props_by_actor[name])
