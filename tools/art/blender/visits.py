"""Bake one round trip per neighboring workstation, using the studio rigs and camera."""
import json
from math import atan2, ceil, pi, radians, sin, sqrt
from pathlib import Path
import runpy
import sys
import tomllib

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import OUT, ROOT, rel, sidecar
from blender.room_parts import PPM
from blender.states import move, rot, turn
from blender.stations import ROOM, check_clearance, furniture
from blender.walk import leg

# Waypoints in room pixels, then yaw at the greeting. Pass in front of desks and stools.
ROUTES = {
    ('producer','code'): ([(701,659)], 95),
    ('producer','story'): ([(398,653)], -89),
    ('story','producer'): ([(190,684),(246,697),(326,691),(375,669)], 115),
    ('code','producer'): ([(834,686),(712,686),(654,660)], -115),
    ('art','qa'): ([(271,408)], 110),
    ('qa','art'): ([(455,398),(290,404)], -102),
    ('qa','audio'): ([(661,379)], 97),
    ('audio','qa'): ([(710,405),(547,386)], -104),
}
MANIFEST = ROOT/'crates/jg-app/assets/studio/manifest.toml'


def steps(points, facing, stride):
    """Plant alternating feet at consecutive marks. Turn on the spot at each end."""
    angle = 0.
    marks = []
    for route, end in [(points,facing),(points[::-1],0.)]:
        for start, finish in zip(route,route[1:]):
            delta = finish-start
            # Back up to the desk on the last short step.
            heading = 0. if delta.x == 0 and delta.y > 0 else atan2(delta.x,-delta.y)
            count = ceil(abs(heading-angle)/radians(55))
            for j in range(1,count+1):
                marks.append((start,angle+(heading-angle)*j/count))
            angle = heading
            count = ceil(delta.length/stride)
            for j in range(1,count+1):
                marks.append((start.lerp(finish,j/count),angle))
        marks.extend([(route[-1],end)]*2)
        yield marks
        marks = []
        angle = end


def motion(feet, points, facing, stride):
    yaw = 0.
    planted = {s:(foot+points[0],0.) for s,foot in feet.items()}
    moving = '.L' if facing > 0 else '.R'
    for trip,marks in enumerate(steps(points,facing,stride)):
        for destination,angle in marks:
            a, previous = planted[moving]
            b = destination+Matrix.Rotation(angle,3,'Z')@feet[moving]
            for t in (0.,.5):
                lift = sin(pi*t)
                pose = dict(planted)
                pose[moving] = (a.lerp(b,t)+Vector((0,0,6*lift)),previous+(angle-previous)*t)
                yield pose,yaw+(angle-yaw)*t,(1 if moving=='.L' else -1)*lift,0.
            planted[moving] = (b,angle)
            moving = '.R' if moving=='.L' else '.L'
            yaw = angle
        if trip == 0:
            for i in range(12):
                yield planted,yaw,0.,sin(pi*i/12)
    yield planted,0.,0.,0.


def bake(actor, host, spec, obstacles):
    source = ROOT/f'art-src/studio/{actor}/{actor}.blend'
    bpy.ops.wm.open_mainfile(filepath=str(source))
    scene = bpy.context.scene
    title = actor.title()
    rig = scene.objects[title+'_Rig']
    pose = rig.pose.bones
    body = bpy.data.objects.new('Visitor',None)
    scene.collection.objects.link(body)
    for obj in list(scene.objects):
        if not obj.parent and obj.type in ('MESH','ARMATURE'):
            obj.parent = body
    scene.render.use_simplify = True
    scene.render.simplify_subdivision = 0
    arm = ('upper_arm','forearm','hand')

    def switch(action):
        rig.animation_data.action = action
        rig.animation_data.action_slot = action.slots[0]
        scene.frame_set(0)

    switch(bpy.data.actions[title+'_Waiting'])
    wave = [pose[n+'.L'].rotation_quaternion.copy() for n in arm]
    action = bpy.data.actions[title+'_Idle'].copy()
    action.name = title+'_Visit_'+host.title()
    switch(action)
    rest = {n+s:pose[n+s].rotation_quaternion.copy() for n in arm for s in ('.L','.R')}
    via, yaw = ROUTES[actor,host]
    points = [Vector((x,-2*y,0)) for x,y in [spec['anchor'],*via]]
    feet = {s:pose['foot'+s].bone.head_local*PPM for s in ('.L','.R')}
    span = pose['thigh.L'].bone.length+pose['shin.L'].bone.length
    stride = min(36,span*PPM*.94)
    path = []
    for i,(goals,angle,swing,hello) in enumerate(motion(feet,points,radians(yaw),stride)):
        scene.frame_set(i)
        centre = (goals['.L'][0]+goals['.R'][0])*.5
        centre.z = 0.
        path.append([round(centre.x,2),round(-centre.y*.5,2)])
        body.rotation_euler.z = angle
        body.keyframe_insert('rotation_euler',frame=i)
        local = Matrix.Rotation(-angle,3,'Z')
        ankles = {s:local@(p-centre)/PPM for s,(p,_) in goals.items()}
        drop = .004
        for s,ankle in ankles.items():
            diff = pose['thigh'+s].bone.head_local-ankle
            drop = max(drop,diff.z-sqrt(max(0,span**2-diff.xy.length_squared))+.0005)
            move(pose,'thigh'+s,(0,0,0),i)
            for name,q in zip(arm,wave):
                bone = pose[name+s]
                value = rest[bone.name]
                if name == 'upper_arm':
                    value = value @ rot('X',swing*(14 if s=='.L' else -14)).to_quaternion()
                if s=='.L':
                    value = value.slerp(q,hello)
                bone.rotation_quaternion = value
                bone.keyframe_insert('rotation_quaternion',frame=i)
            turn(pose,'ear_2'+s,rot('X',6*swing-9*hello),i)
        move(pose,'hips',(0,0,-1000*drop),i)
        turn(pose,'head',rot('X',-6*hello+13*hello**4) @ rot('Y',4*swing),i)
        bpy.context.view_layer.update()
        for s,ankle in ankles.items():
            leg(pose,s,ankle,goals[s][1]-angle,i)
        bpy.context.view_layer.update()
        for s in feet:
            err = (pose['foot'+s].head-ankles[s]).length*PPM
            assert err < .15, (actor,host,i,s,err)
    print(actor,host,len(path),flush=True)
    if obstacles is not None:
        check_clearance(actor,obstacles,path)
        return
    scene.render.use_simplify = False
    scene.render.use_persistent_data = True
    scene.frame_end = len(path)-1
    scene.frame_set(0)
    state = 'visit-'+host
    folder = OUT/'visits'/actor
    folder.mkdir(parents=True,exist_ok=True)
    blend = folder/(state+'.blend')
    bpy.context.preferences.filepaths.save_version = 0
    bpy.context.preferences.filepaths.file_preview_type = 'NONE'
    bpy.ops.wm.save_as_mainfile(filepath=str(blend),compress=True)
    sidecar(blend,'jamgoblin',rel(Path(__file__)),f'{actor} visiting {host}.',
            sources=[source,ROOM,Path(__file__)])
    (folder/(state+'.json')).write_text(json.dumps(path)+'\n')
    sys.argv = ['blender','--','--loops',action.name+':'+state,'--frames',str(len(path)),'--out',str(folder)]
    runpy.run_path(str(Path(__file__).with_name('render.py')),run_name='__main__')


args = sys.argv[sys.argv.index('--')+1:]
manifest = tomllib.loads(MANIFEST.read_text())
obstacles = None
if 'check' in args:
    bpy.ops.wm.open_mainfile(filepath=str(ROOM))
    obstacles = {name:mesh for group in furniture().values() for name,mesh in group.items()}
for guest, host in ROUTES:
    if guest in args:
        bake(guest,host,next(c for c in manifest['character'] if c['id']==guest),obstacles)
