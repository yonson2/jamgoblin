"""Make the studio producer in a copy of the approved Pec rig."""
import sys
from functools import partial
from math import cos, sin, tau, radians
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

sys.path.insert(0,str(Path(__file__).parent))
from common import ROOT, sidecar
from blender.loft import loft
from blender.states import move, palm, reactions, reach, rot, turn

pec = ROOT/'art-src/brand/pec/3d/turnaround/pec.blend'
jar = ROOT/'art-src/brand/pec/round-b/jar-front.png'
studio = ROOT/'art-src/studio/producer'
bpy.ops.wm.open_mainfile(filepath=str(pec))
scene = bpy.context.scene
data = bpy.data
group = data.collections['Pec']
group.name = scene.name = 'Producer'
rig = group.objects['Pec_Rig']
for o in group.objects:
    o.name = o.data.name = o.name.replace('Pec_', 'Producer_')
rig.animation_data.action = None
data.actions.remove(data.actions['Pec_Idle'])
for p in rig.pose.bones:
    p.matrix_basis = Matrix.Identity(4)
    if 'Blink' in p:
        p['Blink'] = 0.0

bpy.context.view_layer.objects.active = rig
rig.select_set(True)
bpy.ops.object.mode_set(mode='EDIT')
bones = rig.data.edit_bones
for name,x in [('jar',400),('spoon',-400)]:
    bone = bones.new(name)
    bone.parent = bones['chest']
    bone.head = (x/1000,0,.4)
    bone.tail = (x/1000,0,.55)
bpy.ops.object.mode_set(mode='OBJECT')
pose = rig.pose.bones
point = lambda x,y,z: Vector((x,y,z))/1000
surface = partial(loft,rig,group,'Producer_',point,1000)


def spin(bone, name, profile, mat, *, centre=(0,0,0), ratio=1, loop=False):
    x,y,z = centre
    x += 400 if bone=='jar' else -400
    angles = [tau*i/32 for i in range(32)]
    rings = [[(x+r*cos(a),y+ratio*r*sin(a),400+z+h) for a in angles] for h,r in profile]
    return surface(name,rings,mat,bone,closed=not loop,loop=loop)


def combine(bone):
    bpy.ops.object.select_all(action='DESELECT')
    parts = [o for o in group.objects if o.type=='MESH' and bone in o.vertex_groups]
    for part in parts:
        part.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join()
    parts[0].name = 'Producer_Prop_'+bone.title()


# The lid is off. Leave the tie, the rolled rim and a pixel heart on the jar.
spin('jar','Pot',[(-70,24),(-70,49),(-68,58),(-63,65),(-53,67),(12,67),
     (26,64),(31,60),(42,60),(43,65),(51,65),(55,62),(55,54),(53,51),
     (45,51),(28,54),(12,59),(-53,59),(-61,49),(-61,20)],'Fruit')
spin('jar','Cord',[(30,59),(30,62),(34,64),(39,63),(40,59)],'Yellow',loop=True)
spin('jar','Lip',[(46,63),(46,66),(54,66),(56,62),(56,54),(54,51),(47,51)],'Canvas',loop=True)
data.materials['Fruit'].copy().name = 'Filling'
spin('jar','Jam',[(-59,40),(-57,59),(-22,60),(12,60),(19,56),(21,31),(20,13)],'Filling')
for j,width in enumerate((1,3,5,5,5)):
    for i in range(width):
        if j==4 and i==2:
            continue
        x = (i-width//2)*9
        spin('jar','Pixel',[(-5,3),(-4,5),(4,5),(5,3)],'Ivory',
             centre=(x,-67+.007*x*x,-42+j*9))
combine('jar')
spin('spoon','Handle',[(-146,9),(-95,11),(-52,11),(26,11),(36,14),(46,11),(49,4)],'Cocoa')
spin('spoon','Bowl',[(-165,4),(-161,17),(-143,25),(-120,23),(-100,9)],'Cocoa',ratio=.54,centre=(0,0,-23))
combine('spoon')


def stir(t,frame):
    # The bowl traces a circle in the jam. Solve back from there to the wrist.
    jar_centre = Vector((43,-272,386))
    move(pose,'jar',jar_centre-Vector((400,0,400)),frame)
    hold = rot('Z',-21) @ rot('X',32) @ Matrix(((0,0,1),(0,-1,0),(-1,0,0)))
    def arm(s,side,wrist,hand):
        parent = rot('Z',-s*40)
        turn(pose,'shoulder'+side,parent,frame)
        spread = 22 if s>0 else 47
        move(pose,'shoulder'+side,(s*spread,-16,0),frame)
        shoulder = Vector((s*(30+spread),-16,513))+parent @ Vector((s*66,0,-17))
        reach(pose,side,wrist-shoulder,(s,.25,-.1),hand @ palm(s).inverted(),frame,parent)
    arm(1,'.L',Vector((148,-173,441)),hold)
    bowl = jar_centre+Vector((12+16*cos(t),-5+9*sin(t),13))
    angle = rot('Y',-34-6*cos(t)) @ rot('X',-18+2*sin(t))
    centre = bowl+angle @ Vector((0,0,160))
    wrist_angle = angle @ rot('Z',21)
    wrist = centre-wrist_angle @ Vector((45,-51,10))
    turn(pose,'spoon',angle,frame)
    move(pose,'spoon',centre-Vector((-400,0,400)),frame)
    grip = Matrix(((0,0,-1),(0,-1,0),(-1,0,0)))
    arm(-1,'.R',wrist,wrist_angle @ grip)


scene.frame_start,scene.frame_end = 0,11
scene.render.fps,scene.render.fps_base = 12,1
for state in ('Working','Blink','Idle'):
    action = data.actions.new('Producer_'+state)
    action.use_fake_user = True
    rig.animation_data.action = action
    working = state=='Working'
    for frame in range(13):
        t = tau*(frame%12)/12
        lift, follow = -cos(t), -cos(t-.86)
        move(pose,'hips',(0,0,5*lift),frame)
        turn(pose,'spine',rot('X',1.8*lift),frame)
        turn(pose,'chest',rot('Z',6*sin(t) if working else 0),frame)
        turn(pose,'head',rot('Y',3*lift) @ rot('X',10 if working else -lift),frame)
        move(pose,'Gaze',(70 if working else 0,0,-188 if working else 15),frame)
        turn(pose,'jam_3.L',rot('Y',6*follow),frame)
        for s,side in ((1,'.L'),(-1,'.R')):
            move(pose,'thigh'+side,(0,0,-5*lift),frame)
            turn(pose,'ear_1'+side,rot('Y',s*(4*follow+2*lift)),frame)
            turn(pose,'ear_2'+side,rot('X',5*follow),frame)
            turn(pose,'ear_3'+side,rot('Y',s*4*follow),frame)
            move(pose,'brow'+side,(0,0,3*lift),frame)
            eye = pose['pupil'+side]
            eye['Blink'] = 1.0 if state=='Blink' and frame==7 else 0.0
            eye.keyframe_insert('["Blink"]',frame=frame,group=eye.name)
            u,v = palm(s).col[0],palm(s).col[1]
            if not working:
                turn(pose,'shoulder'+side,rot('Z',0),frame)
                move(pose,'shoulder'+side,(0,0,0),frame)
                turn(pose,'upper_arm'+side,rot('Y',s*(2-3*follow)),frame)
                turn(pose,'forearm'+side,rot(u,-s*(15+4*lift)) @ rot(v,-s*28),frame)
                turn(pose,'hand'+side,rot('Y',9*s) @ rot(v,-s*18),frame)
            for digit,bend,curl in [('index',52,80),('middle',46,74),('little',19,65),('thumb',126,-92)]:
                if not working or s>0:
                    bend,curl = (5,8) if not working else (0,0)
                turn(pose,digit+side,rot(u,s*bend),frame)
                turn(pose,digit+'_tip'+side,rot(u,s*curl),frame)
        move(pose,'thumb.R',palm(-1) @ Vector((20,-15,-40))*(1 if working else 0),frame)
        for name in ('jar','spoon'):
            pose[name].scale = (1,1,1) if working else (0,0,0)
            pose[name].keyframe_insert('scale',frame=frame,group=name)
        move(pose,'prop_pencil',(0,0,-29 if working else 0),frame)
        if working:
            stir(t,frame)
reactions(rig,'Producer')

camera = scene.camera
unturn = Matrix.Rotation(-camera.rotation_euler.z,4,'Z')
for light in scene.objects:
    if light.type == 'LIGHT':
        light.matrix_world = unturn @ light.matrix_world
camera.rotation_euler = (radians(75),0,0)
# Shared sprite scale and ground line in tools/art/blender/render.py.
camera.data.ortho_scale = 1.4
camera.location = camera.rotation_euler.to_matrix() @ Vector((0,.56,10))
scene.render.resolution_x = scene.render.resolution_y = 384
scene.render.resolution_percentage = 100
scene.render.use_stamp_filename = False
scene.render.filepath = '//renders/'
scene.render.image_settings.color_mode = 'RGBA'

for area in bpy.context.screen.areas:
    if area.type == 'VIEW_3D':
        area.spaces.active.region_3d.view_perspective = 'CAMERA'
        area.spaces.active.overlay.show_overlays = False
        area.spaces.active.shading.color_type = 'MATERIAL'
bpy.context.preferences.filepaths.save_version = 0
bpy.context.preferences.filepaths.file_preview_type = 'NONE'
data.orphans_purge(do_recursive=True)
target = studio/'producer.blend'
bpy.ops.wm.save_as_mainfile(filepath=str(target),compress=True)
sidecar(target,'jamgoblin','tools/art/make_producer.py','Pec with four studio loops and a blink',
        sources=[pec,jar,Path(__file__),ROOT/'tools/art/blender/states.py',ROOT/'tools/art/blender/loft.py'])
