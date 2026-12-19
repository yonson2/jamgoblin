"""Add the two studio reactions to a saved rig. Run Blender with -b file.blend -P tools/art/blender/states.py."""
import json
import sys
from math import atan2, cos, radians, sin, sqrt, tau
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0,str(Path(__file__).resolve().parents[1]))
from common import ROOT, sidecar


def rot(axis, angle):
    return Matrix.Rotation(radians(angle),3,axis)


def turn(pose, name, delta, frame):
    bone = pose[name]
    basis = bone.bone.matrix_local.to_3x3()
    bone.rotation_mode = 'QUATERNION'
    if delta == Matrix.Identity(3):
        bone.rotation_quaternion = (1,0,0,0)
    else:
        bone.rotation_quaternion = (basis.inverted() @ delta @ basis).to_quaternion()
    bone.keyframe_insert('rotation_quaternion', frame=frame, group=name)


def move(pose, name, delta, frame):
    bone = pose[name]
    bone.location = bone.bone.matrix_local.to_3x3().inverted() @ Vector(delta)/1000
    bone.keyframe_insert('location', frame=frame, group=name)


def palm(sign):
    u = Vector((sign*54,0,36)).normalized()
    v = Vector((sign*36,0,-54)).normalized()
    return Matrix((u,v,Vector((0,-1,0)))).transposed()


def reach(pose, side, target, pole, hand, frame, parent=Matrix.Identity(3)):
    """Solve the two arm links. Target is a shoulder-relative vector in millimetres."""
    upper, lower = 'upper_arm'+side, 'forearm'+side
    a, b = [pose[n].bone for n in (upper,lower)]
    l1,l2 = a.length*1000,b.length*1000
    mid = (target.length_squared+l1*l1-l2*l2)/(2*target.length)
    out = target.cross(Vector(pole)).cross(target).normalized()
    elbow = target.normalized()*mid+out*sqrt(l1*l1-mid*mid)
    arm = (a.tail_local-a.head_local).rotation_difference(elbow).to_matrix()
    forearm = (b.tail_local-b.head_local).rotation_difference(target-elbow).to_matrix()
    axis = (b.tail_local-b.head_local).normalized()
    twist = (forearm.inverted() @ hand).to_quaternion()
    angle = 2*atan2(axis.dot(Vector(twist[1:])),twist.w)
    forearm = forearm @ Matrix.Rotation(angle*.72,3,axis)
    turn(pose,upper,parent.inverted() @ arm,frame)
    turn(pose,lower,arm.inverted() @ forearm,frame)
    turn(pose,'hand'+side,forearm.inverted() @ hand,frame)


def reactions(rig, title):
    scene = bpy.context.scene
    actions = bpy.data.actions
    idle = actions[title+'_Idle']
    pose = rig.pose.bones
    span = 1000*sum(pose[n].bone.length for n in ('upper_arm.L','forearm.L'))
    for state in ('Waiting','Done'):
        name = title+'_'+state
        if name in actions:
            actions.remove(actions[name])
        action = idle.copy()
        action.name = name
        action.use_fake_user = True
        rig.animation_data.action = action
        rig.animation_data.action_slot = action.slots[0]
        for frame in range(13):
            i = frame%12
            t = tau*i/12
            scene.frame_set(frame)
            if state == 'Waiting':
                sway = sin(t)
                lift = -5*cos(t)
                move(pose,'hips',(5*sway,0,lift),frame)
                turn(pose,'chest',rot('Y',-1*sway),frame)
                for side in ('.L','.R'):
                    move(pose,'thigh'+side,(-5*sway,0,-lift),frame)
                move(pose,'Gaze',(-15*sway,0,12),frame)
                wave = rot('X',24) @ rot('Y',32+17*sin(2*t)) @ Matrix(((1,0,0),(0,0,1),(0,1,0)))
                if title == 'Code':
                    target = Vector((.74,-.48,.14+.05*cos(t)))*span
                elif title == 'Audio':
                    target = Vector((.66,-.59,-.04+.04*cos(t)))*span
                else:
                    target = Vector((.78,-.56,.11+.045*cos(t)))*span
                reach(pose,'.L',target,(1,0,-1),wave @ palm(1).inverted(),frame)
                continue

            height = [-5,-16,-26,12,53,78,85,78,53,12,-19,0][i]
            rise = max(0,height)/85
            if title == 'Art':
                height *= .68
            move(pose,'hips',(0,0,height),frame)
            turn(pose,'spine',rot('X',0),frame)
            turn(pose,'chest',rot('Y',0),frame)
            turn(pose,'head',rot('X',-5*rise),frame)
            move(pose,'Gaze',(0,0,12*rise),frame)
            for s, side in ((1,'.L'),(-1,'.R')):
                move(pose,'thigh'+side,(0,0,-min(0,height)),frame)
                across,along = palm(s).col[0],palm(s).col[1]
                upper = rot('Y',-s*(27 if title=='Audio' else 70)*rise) @ rot('X',-32*rise)
                lower = rot('Y',-s*(77 if title=='Audio' else 31)*rise) @ upper @ rot(across,-s*24*rise) @ rot(along,-s*24*rise)
                hand = rot('Y',-s*18*rise) @ lower @ rot(along,-s*19*rise)
                turn(pose,'upper_arm'+side,upper,frame)
                turn(pose,'forearm'+side,upper.inverted() @ lower,frame)
                turn(pose,'hand'+side,lower.inverted() @ hand,frame)
                for base in ('thumb','index','middle','little'):
                    turn(pose,base+side,rot(across,s*55*rise),frame)
                    turn(pose,base+'_tip'+side,rot(across,s*65*rise),frame)
    rig.animation_data.action = idle
    rig.animation_data.action_slot = idle.slots[0]
    scene.frame_set(0)


if __name__ == '__main__':
    blend = Path(bpy.data.filepath)
    title = blend.stem.title()
    reactions(bpy.data.objects[title+'_Rig'],title)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.context.preferences.filepaths.file_preview_type = 'NONE'
    bpy.ops.wm.save_as_mainfile(filepath=str(blend),compress=True)
    meta = json.loads(blend.with_suffix('.blend.json').read_text())
    sources = [ROOT / s for s in meta['sources'] if not s.endswith('/states.py')]
    sidecar(blend,meta['provider'],meta['model'],title+' with four loops and a blink',
            sources=sources+[Path(__file__)])
