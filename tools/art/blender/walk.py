"""Bake the route from the idle spot to the station. See tools/art/README.md."""
import json
from math import atan2, pi, sin, sqrt
from pathlib import Path
import runpy
import sys
import tomllib

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from common import OUT, ROOT, sidecar
from blender.room_parts import PPM
from blender.states import move, rot, turn
from blender.stations import ROOM, check_clearance, furniture


def leg(pose, side, goal, yaw, frame):
    """Two rigid leg links. Keep the sole parallel to the floor while the knee bends."""
    a, b = [pose[n+side].bone for n in ('thigh','shin')]
    target = goal - pose['thigh'+side].head
    mid = (target.length_squared+a.length**2-b.length**2)/(2*target.length)
    pole = Vector((0,-1,0))
    bend = target.cross(pole).cross(target).normalized()
    knee = target.normalized()*mid + bend*sqrt(max(0,a.length**2-mid**2))
    upper = (a.tail_local-a.head_local).rotation_difference(knee).to_matrix()
    lower = (b.tail_local-b.head_local).rotation_difference(target-knee).to_matrix()
    turn(pose,'thigh'+side,upper,frame)
    turn(pose,'shin'+side,upper.inverted() @ lower,frame)
    turn(pose,'foot'+side,lower.inverted() @ Matrix.Rotation(yaw,3,'Z'),frame)


def bake(spec, meshes):
    actor = spec['id']
    station = OUT/'stations'/actor
    dest = OUT/'walk'/actor
    bpy.ops.wm.open_mainfile(filepath=str(station/f'{actor}.blend'))
    scene = bpy.context.scene
    rig = scene.objects[actor.title()+'_Rig']
    pose = rig.pose.bones
    body = scene.objects['Studio pose']
    scene.frame_set(0)
    yaw = body.rotation_euler.z
    step = body.location.z * PPM
    start = Vector(spec['anchor'])
    end = Vector(json.loads((station/'anchor.json').read_text()))
    travel = Vector((end.x-start.x,2*(start.y-end.y),0))
    heading = atan2(travel.x,-travel.y)
    # Turn into the first step, bring the other foot through, then settle or spring up.
    lead = '.L' if yaw > 0 else '.R'
    other = '.R' if yaw > 0 else '.L'
    feet = {s: pose['foot'+s].bone.head_local*PPM for s in (lead,other)}
    approach = max(0.,1-max(44,travel.length*.5)/travel.length) if step else 1.
    marks = [(0.,0.),(.25*approach,heading*.65),(.67*approach,heading),
             (approach,heading if step else yaw),(approach,heading if step else yaw)]
    work = {b.name:b.rotation_quaternion.copy() for b in pose}
    action = bpy.data.actions[actor.title()+'_Idle'].copy()
    action.name = actor.title()+'_Walk'
    rig.animation_data.action = action
    rig.animation_data.action_slot = action.slots[0]
    scene.frame_set(0)
    resting = {b.name:b.rotation_quaternion.copy() for b in pose}
    if step:
        stool = scene.objects['Footstool']
        for obj in stool.children:
            obj.hide_render = True
    if actor == 'story':
        for obj in scene.objects['Station'].children:
            obj.hide_render = True
    # Step out from the desk before turning. Keep the stance foot planted.
    def footprint(distance, angle, side):
        foot = travel*distance + Matrix.Rotation(angle,3,'Z')@feet[side]
        if actor == 'code' and 0 < distance < 1:
            foot.y -= 28
        if actor == 'story' and distance > 0:
            foot.y -= 16*(1-distance)/(1-approach)
        return foot

    path = []
    for i in range(14):
        scene.frame_set(i)
        j = min(3,i//3)
        f = min(1.,(i-3*j)/3)
        lift = sin(pi*f)
        angle = marks[j][1]*(1-f)+marks[j+1][1]*f
        goals = {}
        for side in feet:
            if side == (lead if j%2 == 0 else other):
                # The moving foot leaves the previous print and passes the stance foot.
                d0, a0 = marks[max(0,j-1)]
                d1, a1 = marks[j+1]
                p0 = footprint(d0,a0,side)
                p1 = footprint(d1,a1,side)
                goals[side] = (p0.lerp(p1,f)+Vector((0,0,6*lift)),a0+(a1-a0)*f)
            else:
                d, a = marks[j]
                goals[side] = (footprint(d,a,side),a)
        height = 0.
        if step and i >= 9:
            t = (i-9)/4
            height = step*t+4*(step*.6+7)*t*(1-t)
            angle = heading+(yaw-heading)*t
            goals = {s:(footprint(approach+(1-approach)*t,angle,s),angle) for s in feet}
        centre = (goals[lead][0]+goals[other][0])*.5
        centre.z = 0.
        path.append([round(start.x+centre.x,2),round(start.y-centre.y*.5,2)])
        body.rotation_euler.z = angle
        body.location.z = height/PPM
        for key in ('rotation_euler','location'):
            body.keyframe_insert(key,frame=i)
        local = Matrix.Rotation(-angle,3,'Z')
        ankles = {s:local@(p-centre)/PPM for s,(p,_) in goals.items()}
        drop = .002
        for side, ankle in ankles.items():
            thigh = pose['thigh'+side].bone
            span = thigh.length+pose['shin'+side].bone.length
            diff = thigh.head_local-ankle
            drop = max(drop,diff.z-sqrt(max(0,span**2-diff.xy.length_squared))+.0005)
            move(pose,'thigh'+side,(0,0,0),i)
        move(pose,'hips',(0,0,-1000*drop),i)
        blend = min(1.,max(0.,(i-6)/4)) if actor == 'code' else max(0.,(i-10)/3)
        for name, q in resting.items():
            if q != work[name]:
                bone = pose[name]
                bone.rotation_quaternion = q.slerp(work[name],blend)
                bone.keyframe_insert('rotation_quaternion',frame=i)
        sway = sin(pi*i/3)*(1-blend)
        for side, sign in ((lead,1),(other,-1)):
            arm = pose['upper_arm'+side]
            arm.rotation_quaternion = rot('X',sign*12*sway).to_quaternion() @ arm.rotation_quaternion
            arm.keyframe_insert('rotation_quaternion',frame=i)
        bpy.context.view_layer.update()
        for side, ankle in ankles.items():
            leg(pose,side,ankle,goals[side][1]-angle,i)
        bpy.context.view_layer.update()
        for s in feet:
            err = (pose['foot'+s].head-ankles[s]).length*PPM
            assert err < .15, (actor,i,s,err)
    print(actor,path,flush=True)
    if meshes is not None:
        check_clearance(actor, meshes[actor], path)
        return
    dest.mkdir(parents=True,exist_ok=True)
    (dest/'path.json').write_text(json.dumps(path)+'\n')
    scene.frame_end = 13
    scene.frame_set(0)
    blend = dest/f'{actor}.blend'
    bpy.context.preferences.filepaths.save_version = 0
    bpy.context.preferences.filepaths.file_preview_type = 'NONE'
    bpy.ops.wm.save_as_mainfile(filepath=str(blend),compress=True)
    sidecar(blend,'jamgoblin',str(Path(__file__).relative_to(ROOT)),f'{actor} walking to work.',
            sources=[station/f'{actor}.blend',Path(__file__)])
    def render(state,count,size):
        sys.argv = ['blender','--','--loops',action.name+':'+state,'--frames',str(count),'--size',str(size),'--out',str(dest)]
        runpy.run_path(str(Path(__file__).with_name('render.py')),run_name='__main__')
    render('walk',14,384)
    if step:
        for obj in scene.objects:
            if obj.type=='MESH':
                obj.hide_render = obj.parent != stool
        render('stool',1,192)


if __name__ == '__main__':
    args = sys.argv[sys.argv.index('--')+1:]
    manifest = tomllib.loads((ROOT/'crates/jg-app/assets/studio/manifest.toml').read_text())
    meshes = None
    if 'check' in args:
        bpy.ops.wm.open_mainfile(filepath=str(ROOM))
        meshes = furniture()
    for name in args:
        if name != 'check':
            bake(next(c for c in manifest['character'] if c['id']==name),meshes)
