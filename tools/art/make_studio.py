"""Build one step 6d character from Pec. Run Blender with -P tools/art/make_studio.py -- story or qa."""
from math import atan2, cos, exp, pi, radians, sin, sqrt, tau
from pathlib import Path
import sys

from functools import partial
import bpy
from mathutils import Color, Matrix, Vector

sys.path.insert(0, str(Path(__file__).parent))
from common import ROOT, sidecar
from blender.digits import fit_digits
from blender.loft import loft as surface

character = sys.argv[sys.argv.index('--')+1]
assert character in ('story','qa')
story = character == 'story'
title = character.title()
prefix = title+'_'
studio = ROOT / 'art-src/studio' / character
ground = 795 if story else 717
pec = ROOT / 'art-src/brand/pec/3d/turnaround/pec.blend'
bpy.ops.wm.open_mainfile(filepath=str(pec))
scene = bpy.context.scene
data = bpy.data
group = data.collections['Pec']
group.name = title
rig = group.objects['Pec_Rig']
rig.name = rig.data.name = prefix+'Rig'
rig.animation_data.action = None
sides = [(1, '.L'), (-1, '.R')]
for p in rig.pose.bones:
    p.matrix_basis = Matrix.Identity(4)
    if 'Blink' in p:
        p['Blink'] = 0.0
for driver in rig.animation_data.drivers:
    driver.driver.expression = '-0.005*blink'
for obj in list(group.objects):
    if obj == rig:
        continue
    part = obj.name[4:]
    if part.startswith(('Head','Body','Eye_','Lids.')) or (story and part in ('Brows','Tongue')):
        obj.name = obj.data.name = prefix + part
        if obj.vertex_groups.get('no_outline'):
            obj.vertex_groups.remove(obj.vertex_groups['no_outline'])
    else:
        data.objects.remove(obj, do_unlink=True)

# Sheet pixels, relative to the centre line. Depth increases towards the back.
unit = 680


def point(x, depth, row):
    return Vector((x, depth, ground - row)) / unit


def interp(x, knots):
    for (a, u), (b, v) in zip(knots, knots[1:]):
        if x <= b:
            return u + (v-u)*(x-a)/(b-a)
    return knots[-1][1]


def colour(code):
    return (*Color(tuple(v/255 for v in bytes.fromhex(code))).from_srgb_to_scene_linear(), 1)


def tint(name, code, base=None):
    m = data.materials[base].copy() if base else data.materials[name]
    m.name = name
    m.diffuse_color = colour(code)
    m.node_tree.nodes['Principled BSDF'].inputs['Base Color'].default_value = colour(code)
    return m


tint('Mint','39bd9c' if story else '84b29f')
tint('Freckle','ff797d')
tint('Locks','004f4b' if story else 'f7efe6','Mint')
tint('Cream','f6e1ca' if story else 'ffecd9','Canvas')
tint('Timber','86512e','Cocoa')
if story:
    tint('Brow','033f39')
    tint('Ochre','d99b2a','Canvas')
    tint('Cord','ffe0b0','Canvas')
else:
    tint('Lining','d59d95','Mint')
    tint('Ink','342024','Canvas')
    tint('Ribbon','503131','Canvas')
    tint('Slate','405d75','Canvas')


def head(i,x,y,z):
    if story:
        if i >= 598:
            return point(.449*x,.46*y-5,274-(z-684)*.405)
        row = interp(z,[(553,340),(579,326),(594,316),(647,294),
                        (658,289),(719,260),(800,214),(856,161),(905,86)])
        w = interp(z,[(553,.217),(562,.335),(579,.398),(603,.465),(646,.49),
                      (701,.475),(765,.497),(840,.515),(905,.385)])
        dy = .477*y-5-max(0,583-z)*.37
        if z>803:
            dy += (z-803)*.52
        if y < 0:
            dy -= 6*exp(-((abs(x)-111)/46)**2-((z-630)/48)**2)
            dy += 5*exp(-((abs(x)-109)/18)**2-((z-625)/14)**2)
        return point(x*w,dy,row)
    if i >= 598:
        return point(x*(.73+.26*max(0,(-y-166)/37)),.61*y-13-max(0,-y-180)*.52,
                     323-(z-684)*1.46+max(0,-y-182)*.48)
    row = interp(z,[(553,406),(562,402),(579,394),(603,375),(646,347),
                    (685,324),(719,303),(800,242),(905,175)])
    w = interp(z,[(553,.42),(562,.536),(579,.855),(603,.777),(646,.629),
                  (695,.558),(765,.56),(905,.565)])
    dy = y*.541-16
    if 429 <= i < 597:
        row = 358-(z-620)*.041-15*(x/69)**2
        w = .854
        if i<453:
            row += (row-353)*.78
        if i<525:
            dy = .3*dy+.7*(-116+.0063*x*x)
    elif z < 625:
        dy -= min(14,(625-z)*.4)
    if i < 429 and y < 0 and z < 664:
        dy -= 18*exp(-((abs(x)-106)/42)**2-((z-606)/44)**2)
    return point(x*w,dy,row)


def eye(x,y,z):
    s = 1 if x >= 0 else -1
    if story:
        return point(s*(40+(abs(x)-83)*.49),.486*y-5,260-(z-719)*.474)
    return point(s*(47+(abs(x)-83)*.538),.539*y-19,303-(z-719)*.55)


# Shoulder, elbow and wrist on the common ground line of each sheet.
sx, shoulder, wx, wrist = (43,390,128,510) if story else (55,442,134,541)
dx, dt = wx-sx, wrist-shoulder
length = sqrt(dx*dx+dt*dt)
ux, ut = dx/length,dt/length


def body(i,x,y,z):
    s = 1 if x >= 0 else -1
    x = abs(x)
    if 70 <= i < 142 or 232 <= i < 304:
        k = (i-70 if i < 142 else i-232)//8
        cx,cz = [(97,491),(110,478),(122,464),(138,446),(148,435),
                 (157,425),(179,401),(197,381),(206,370)][k]
        f = [0,.10,.21,.37,.46,.56,.76,.9,1][k]
        r = .416 if story else .558
        return point(s*(sx+dx*f+(x-cx)*r),y*r,shoulder+dt*f-(z-cz)*r)
    if 344 <= i < 432 or 533 <= i < 621:
        r = .546 if story else .68
        return point(s*(wx+(x-206)*r),y*r,wrist-(z-370)*.7)
    if i >= 432:
        return point(s*((48 if story else 52)+(x-91)*(.607 if story else .676)
                        +max(0,-y-10)*.132),y*.672+3,ground-z*(.65 if story else .709))
    if 143 <= i <= 182 or 304 <= i < 344:
        row = interp(z,[(79,744),(107,694),(136,640),(163,598)] if story else
                       [(79,661),(107,633),(136,602),(163,565)])
        r = (.43 if story else .525)+max(0,z-82)*(.00175 if story else .0003)
        return point(s*((46 if story else 45)+(x-(91-.13*(z-79)))*r),y*r+3,row)
    if story:
        row = interp(z,[(180,596),(205,569),(308,490),(425,424),(477,389),
                        (522,367),(545,350),(568,332),(628,301)])
        scale = .39
    else:
        row = interp(z,[(180,609),(205,570),(308,506),(425,464),(477,437),
                        (522,419),(545,410),(568,390),(628,358)])
        scale = interp(z,[(180,.62),(308,.46),(425,.414),(568,.55),(628,.55)])
    return point(s*x*scale,y*scale*.85-(0 if story else max(0,505-row)*.12),row)


for o in group.objects:
    if o == rig:
        continue
    for v in o.data.vertices:
        x, y, z = v.co*1000
        if o.name == prefix+'Body':
            v.co = body(v.index,x,y,z)
        elif o.name.startswith((prefix+'Eye', prefix+'Lids')):
            v.co = eye(x,y,z)
        elif o.name == prefix+'Brows':
            v.co = point(x*.556, .48*y-11, 219-(z-800)*.38)
        elif o.name == prefix+'Tongue':
            v.co = point(.435*x,.474*y-4,311-(z-607)*.392)
        else:
            v.co = head(v.index,x,y,z)
    if o.data.shape_keys:
        for key in o.data.shape_keys.key_blocks:
            for v in key.data:
                v.co = eye(*(v.co*1000))
bpy.context.view_layer.objects.active = rig
rig.select_set(True)
bpy.ops.object.mode_set(mode='EDIT')
bones = rig.data.edit_bones
for b in list(bones):
    if b.name.startswith(('tie','ribbon','prop_','jam_','pocket')):
        bones.remove(b)


def joint(name, a, b, parent=None):
    bone = bones.get(name) or bones.new(name)
    if parent:
        bone.parent = bones[parent]
    bone.head, bone.tail = point(*a), point(*b)

hip,waist,chest,neck,chin,eyes = (552,495,427,366,321,260) if story else (551,510,469,420,386,303)
joint('hips',(0,0,hip),(0,0,waist))
joint('spine',(0,0,waist),(0,0,chest))
joint('chest',(0,0,chest),(0,0,neck))
joint('neck',(0,0,neck),(0,0,chin))
joint('head',(0,0,chin),(0,0,eyes-62))
joint('jaw',(0,-23,eyes+32),(0,-78,eyes+54))
joint('Gaze',(0,-350,eyes),(0,-350,eyes-40))
if story:
    joint('tongue',(0,-52,311),(0,-78,310))
    joint('bun',(0,38,172),(0,58,98),'head')
    joint('quill',(0,44,138),(120,3,78),'bun')
    joint('scarf',(0,-70,411),(0,-108,562),'chest')
    joint('book',(340,0,455),(340,0,375),'chest')
    joint('page',(340,0,442),(270,0,442),'book')
else:
    bones.remove(bones['tongue'])
    joint('beard',(0,-90,374),(0,-111,417),'jaw')
    joint('glass',(-320,0,490),(-320,0,390),'hand.R')
for s,side in sides:
    y = -29 if story else -42
    joint('socket'+side,(s*18,y,eyes),(s*18,y,eyes-16))
    for name in ('aim','pupil'):
        joint(name+side,(s*18,y,eyes),(s*16,y-48,eyes))
    joint('brow'+side,(s*22,-81,eyes-44),(s*65,-56,eyes-38))
    joint('smile'+side,(s*35,-67,eyes+35),(s*44,-81,eyes+33))
    joint('shoulder'+side,(s*16,0,shoulder-14),(s*sx,0,shoulder))
    joint('upper_arm'+side,(s*sx,0,shoulder),(s*(sx+dx*.56),0,shoulder+dt*.56))
    joint('forearm'+side,(s*(sx+dx*.56),0,shoulder+dt*.56),(s*wx,0,wrist))
    joint('hand'+side,(s*wx,0,wrist),(s*(wx+36),0,wrist+54))
    path = [(70,3,253),(119,36,267),(167,79,293),(201,110,310)] if story else [
           (85,12,321),(131,23,260),(135,29,203),(125,31,151)]
    for k in range(3):
        a,b = path[k:k+2]
        joint('ear_'+str(k+1)+side,(s*a[0],*a[1:]),(s*b[0],*b[1:]))
    if story:
        joint('curl'+side,(s*83,-22,230),(s*91,-33,317),'head')
    knee = 676 if story else 622
    joint('thigh'+side,(s*42,0,hip),(s*47,-5,knee))
    joint('shin'+side,(s*47,-5,knee),(s*47,0,ground-53))
    bones['foot'+side].use_connect = False
    joint('foot'+side,(s*47,0,ground-53),(s*58,-74,ground-16))
bpy.ops.object.mode_set(mode='OBJECT')

loft = partial(surface,rig,group,prefix,point,unit)


def angles(n):
    return [tau*i/n for i in range(n)]


def lathe(name, profile, mat, bone, n=20, **options):
    return loft(name,[[(x+rx*cos(a), y+ry*sin(a), t) for a in angles(n)]
                      for x,y,t,rx,ry in profile],mat,bone,**options)


def droplet(name, p, size, mat, bone):
    x,y,t = p
    w,d,h = size
    return lathe(name,[(x,y,t+h*sin(a),w*cos(a),d*cos(a))
                       for a in (-1.36,-.95,-.48,0,.48,.95,1.36)],mat,bone,12)


def blend(a,b,f):
    f = min(1,max(0,f))
    return {a:1-f,b:f}


# Set the small marks against the evaluated cheeks, including the nose bridge.
face = group.objects[prefix+'Head'].evaluated_get(bpy.context.evaluated_depsgraph_get())


def mark(x,t,w,h,material):
    hit, p, normal, _ = face.ray_cast(point(x,-180,t),Vector((0,1,0)))
    assert hit
    across = Vector((1,0,-.52))
    up = normal.cross(across).normalized()
    across = up.cross(normal)
    rings = []
    for d, r in [(-1,.7),(-.25,1.1),(.26,1),(.51,.68),(.57,.25)]:
        row = []
        for a in angles(12):
            q = p*unit + normal*d + across*(r*w*cos(a)) + up*(r*h*sin(a))
            row.append((q.x,q.y,ground-q.z))
        rings.append(row)
    loft(material,rings,material,'head')

# Sweep oval sections along each lock. The tip follows its own hair control.
def strand(path, normal, control, depth=.73, material='Locks', name='Lock'):
    pts = [Vector(v[:3]) for v in path]
    rings = []
    for i, p in enumerate(pts):
        tangent = (pts[min(i+1,len(pts)-1)]-pts[max(i-1,0)]).normalized()
        u = tangent.cross(normal).normalized()
        v = u.cross(tangent)
        rings.append([p+path[i][3]*(u*cos(a)+v*(depth*sin(a)+.045*sin(5*a)))
                      for a in angles(16)])
    return loft(name,rings,material,control)

def cord(name,path,radius,mat,bone):
    pts = [Vector(v) for v in path]
    rings = []
    for i,p in enumerate(pts):
        tangent = (pts[min(i+1,len(pts)-1)]-pts[max(i-1,0)]).normalized()
        u = tangent.cross(Vector((0,-1,.001))).normalized()
        v = tangent.cross(u)
        rings.append([p+radius*(u*cos(a)+v*sin(a)) for a in angles(10)])
    loft(name,rings,mat,bone)


front = Vector((0,-1,0))


def ears(s,side):
    section = [(0,.18),(.025,-.22),(.10,-.18),(.24,.18),(.44,.33),(.62,.10),
               (.63,-.81),(.78,-1),(.91,-.9),(1,-.54),(1,.05),(.86,.61),
               (.63,.93),(.36,1),(.16,.76),(.04,.44)]
    rings = []
    if story:
        for x,y,t,T,d in [(63,-4,292,234,26),(81,2,303,223,31),(104,15,320,228,33),
                          (130,41,320,239,33),(156,62,312,258,26),(179,85,310,277,19),
                          (198,105,317,296,14),(205,114,319,308,9),(206,116,315,312,4)]:
            rings.append([(s*x,y+d*v,t+(T-t)*u) for u,v in section])
    else:
        for x,X,y,t,d in [(70,98,15,354,12),(74,132,19,332,26),
                          (79,173,22,300,42),(80,180,22,254,45),
                          (90,165,23,209,38),(103,142,24,177,29),
                          (114,134,25,147,19),(122,128,26,138,7)]:
            rings.append([(s*(X+(x-X)*u),y+d*(v-.37*u),t) for u,v in section])

    def weights(p):
        a = abs(p.x)-66 if story else 337-(ground-p.z)
        if a < 55:
            return blend('head','ear_1'+side,a/42)
        if a < 102:
            return blend('ear_1'+side,'ear_2'+side,(a-55)/47)
        return blend('ear_2'+side,'ear_3'+side,(a-102)/36)

    ear = loft('Ear'+side,rings,'Mint',weights,sub=3)
    if not story:
        ear.data.materials.append(data.materials['Lining'])
        for p in ear.data.polygons[:16*(len(rings)-2)]:
            if 2 <= p.index%16 <= 5:
                p.material_index = 1


for s,side in sides:
    ears(s,side)
    for x,t in ([(50,286),(63,284)] if story else [(72,334),(86,331)]):
        mark(s*x,t,6.6,5.6,'Freckle')


def story_hair():
    # The bun wraps around the shaft. Both ends of the quill show from behind.
    droplet('Chignon',(0,57,126),(64,61,57),'Locks','bun')
    for a in angles(9):
        n = Vector((sin(a),cos(a),0))
        def loop(r,t,w,da):
            return (r*sin(a+da),57+r*cos(a+da),t,w)
        strand([loop(18,167,13,-.37),loop(48,154,23,-.27),loop(59,130,26,.1),
                loop(56,99,26,.48),loop(34,80,22,.86),loop(7,79,12,1.22)],n,'bun')
    droplet('Hair',(0,18,221),(89,90,90),'Locks','head')
    for k in range(-4,5):
        a = k*.385
        n = Vector((sin(a),cos(a),0))
        def curl(r,h,w,shift):
            return (r*sin(a+shift),13+r*cos(a+shift),h,w)
        strand([curl(64,321-33*abs(sin(a)),10,.04),curl(86,297,27,.10),
                curl(92,258,28,.16),curl(92,219,29,-.12),curl(90,180,31,-.23),
                curl(62,157,24,-.12),curl(38,151,18,.19)],n,'head')
    for s,side in sides:
        strand([(8*s,16,146,24),(36*s,-30,169,32),(74*s,-41,185,29),
                (87*s,-22,218,23),(82*s,-17,256,13)],front,'head')
        strand([(70*s,-26,194,14),(86*s,-37,222,21),(83*s,-46,260,15),
                (99*s,-49,283,15),(99*s,-50,307,12),(90*s,-55,323,8),
                (72*s,-62,328,1.6)],front,'curl'+side)
    strand([(2,25,156,17),(-21,-19,153,25),(-41,-57,179,30),
            (-39,-80,196,23),(-9,-87,202,6)],front,'head')
    strand([(-31,5,157,14),(-6,-45,162,28),(15,-72,177,30),(19,-84,192,15),
            (5,-87,208,2)],front,'head')
    strand([(0,-71,206,6),(21,-87,182,19),(55,-82,189,19),
            (72,-69,216,15),(79,-61,241,13),(93,-56,254,9),
            (106,-51,245,1.6)],front,'head')
    strand([(5,-78,206,4),(-11,-95,179,20),(-35,-100,193,23),(-54,-94,220,19),
            (-83,-73,230,13),(-104,-63,222,9),(-113,-53,206,2)],front,'head')
    lathe('Tie',[(0,15,t,w,w*.96) for t,w in [(157,31),(153,46),(136,48),
          (124,34),(127,21)]],'Locks','bun')
    a = Vector((-112,134,170))
    b = Vector((139,-40,69))
    cord('Shaft',[a,a.lerp(b,.04),a.lerp(b,.73),b],4.6,'Timber','quill')
    across = Vector((.45,0,.88))
    normal = (b-a).cross(across).normalized()
    rings = []
    for f,w,cut in [(.68,2,0),(.71,14,0),(.735,19,0),(.754,22,0),(.76,23,11),
                    (.773,24,0),(.827,23,0),(.836,22,-12),(.849,20,0),
                    (.918,15,0),(.98,6,0),(1,1,0)]:
        p = a.lerp(b,f)
        rings.append([p+across*(w*cos(u)-cut*max(0,cos(u)*(1 if cut>0 else -1)))+
                      normal*4*sin(u) for u in angles(16)])
    loft('Feather',rings,'Ivory','quill')
    for sign in (-1,1):
        cord('Quill rib',[a.lerp(b,f)+normal*3.6*sign for f in (.69,.78,.96)],1.35,'Cord','quill')


def inspector():
    for s,side in sides:
        # Rounded tufts on each ear and three overlapping white brow locks.
        for path in [[(120,156,9),(111,126,17),(131,107,14),(155,110,1.4)],
                     [(119,156,8),(136,127,17),(159,130,13),(176,150,1.6)],
                     [(120,153,7),(146,139,12),(157,155,8),(158,165,1.5)]]:
            strand([(s*x,17+(t-150)*.46,t,w) for x,t,w in path],front,'ear_3'+side)
        for k in range(3):
            strand([(s*x,y,t+k*6,w) for x,y,t,w in
                    [(11,-94,256-k*4,4),(22,-99,240+k,12),(41,-97,234+4*k,14),
                     (64,-86,237+6*k,12),(83,-74,251+9*k,9),(96,-57,261+9*k,1.3)]],
                   front,'brow'+side)
        droplet('Nostril'+side,(s*20,-114,326),(14,16,13),'Mint','head')
        strand([(s*12,-96,373,6),(s*16,-103,384,13),(s*14,-109,399,11),
                (s*5,-112,407,2)],front,'beard')
    strand([(0,-90,368,9),(0,-110,379,17),(0,-119,393,18),
            (0,-119,405,12),(0,-116,421,1.4)],front,'beard')
    lathe('Bowler',[(0,4,t,r,r*.984) for t,r in [(149,8),(151,28),(159,47),(175,60),
          (198,65),(224,66),(233,54)]],'Ink','head',32)
    lathe('Ribbon',[(0,4,t,r,r) for t,r in [(193,66),(194,69),(197,71),(221,79),
          (230,79)]],'Ribbon','head',32,closed=False,thickness=3)
    rings = []
    for r,t in [(61,201),(77,202),(93,205),(98,215),(98,229),
                (92,239),(78,241),(64,231),(58,222)]:
        rings.append([(r*cos(a),4+r*sin(a),t+12*sin(a)+7*sin(a)**2) for a in angles(36)])
    loft('Brim',rings,'Ink','head',closed=False,loop=True)


if story:
    for s,side in sides:
        mark(s*6,277,1.45,.95,'Nostril')
    lathe('Chip',[(12,-83,t,w,d) for t,w,d in [(287,7,5),(293,9,6),(298,8,6),
          (301,6,5),(302,2,2)]],'Ivory','head',12)
    story_hair()
else:
    inspector()
# Tile two columns of loops in UV space. Keep the fine yarn in the bump map.
def knit_tile():
    import numpy as np
    y,x = np.mgrid[0:128,0:128]/128
    u = (2*x)%1-.5
    thread = np.cos(tau*(y-1.42*abs(u)))
    height = .51+.30*np.cos(tau*x)+.080*np.cos(tau*2*x)+.11*thread
    pixels = np.ones((128,128,4),dtype='f')
    pixels[:,:,:3] = height[:,:,None]
    tile = data.images.new('Wool',128,128)
    tile.colorspace_settings.name = 'Non-Color'
    tile.pixels.foreach_set(pixels.ravel())
    tile.pack()
    return tile


wool = knit_tile()


def knit(name, code, repeats, rows):
    mat = tint(name,code,'Canvas')
    tree = mat.node_tree
    coord = tree.nodes.new('ShaderNodeTexCoord')
    scale = tree.nodes.new('ShaderNodeVectorMath')
    scale.operation = 'MULTIPLY'
    scale.inputs[1].default_value = (repeats,rows/.6,1)
    tex = tree.nodes.new('ShaderNodeTexImage')
    tex.image = wool
    bump = tree.nodes.new('ShaderNodeBump')
    bump.inputs['Strength'].default_value = .78
    bump.inputs['Distance'].default_value = .0045
    for i, node in enumerate((coord,scale,tex,bump)):
        node.location = (-1200+i*260,380)
    tree.links.new(coord.outputs['UV'],scale.inputs[0])
    tree.links.new(scale.outputs[0],tex.inputs[0])
    tree.links.new(tex.outputs['Color'],bump.inputs['Height'])
    normal = tree.nodes['Principled BSDF'].inputs['Normal']
    if normal.links:
        tree.links.new(normal.links[0].from_socket,bump.inputs['Normal'])
    tree.links.new(bump.outputs[0],normal)

def cloth(v):
    row = ground-v.z
    if row < waist:
        return blend('chest','spine',(row-chest)/(waist-chest))
    return blend('spine','hips',(row-waist)/(hip-waist))


def sleeves():
    for s,side in sides:
        def weights(p):
            l = (abs(p.x)-sx)*ux+(ground-shoulder-p.z)*ut
            if l > .3*length:
                return blend('upper_arm'+side,'forearm'+side,(l/length-.3)/(.5 if story else .32))
            return blend('chest','upper_arm'+side,(l+18)/(.3*length+18))

        profiles = [('Sleeve',[(-12,10),(-5,19),(20,21),(62,22),(93,23),
                              (104,26),(112,28),(115,28),(117,28)])] if story else [
            ('Sleeve',[(-15,13),(-9,24),(12,26),(38,27),(55,29),(69,29),(77,24)]),
            ('Cuff',[(51,25),(51,33),(58,34),(65,33),(66,36),(74,36),(82,35),
                     (84,31),(83,27),(79,26)])]
        for name,profile in profiles:
            rings = [[(s*(sx+ux*l+ut*r*cos(a)),r*sin(a),shoulder+ut*l-ux*r*cos(a))
                      for a in angles(24)] for l,r in profile]
            loft(name+side,rings,'Cream',weights,closed=False,thickness=5)
        if not story and s==1:
            for x,y,t,w,h in [(109,-35,494,8,7),(117,-32,490,11,7),(124,-29,488,6,6),
                              (110,-29,477,3,3),(105,-34,487,3,4)]:
                droplet('Jam',(x,y+3,t),(w,8,h),'Berry',weights)


def cape():
    knit('Knit','007e61',27,17)
    knit('Rib','007e61',5,46)
    tint('Yarn','007e61','Canvas')
    # Tunic, with a folded waist seam and a turned hem.
    rings = []
    for t,w,d in [(357,30,31),(383,44,41),(436,50,45),(479,58,50),(488,59,52),
                  (491,55,49),(497,57,51),(535,71,63),(594,91,77),(641,98,84),
                  (658,100,86),(664,100,86)]:
        rings.append([(w*sin(a),d*cos(a)-4,t-max(0,t-570)*.2*sin(a)**2)
                      for a in angles(48)])
    loft('Tunic',rings,'Cream',cloth,closed=False,thickness=5)

    # The long back panels stay under the arm openings.
    rings = []
    for t,w,d,gap in [(370,41,43,.32),(405,52,55,.31),(461,66,61,.38),
                      (513,86,76,.4),(559,103,87,.43),(592,115,95,.47),
                      (605,120,98,.51),(609,120,99,.63)]:
        row = []
        for i in range(-24,25):
            a = (pi-gap)*i/24
            sweep = max(0,(t-491)/118)*(16+22*cos(a))
            row.append((w*sin(a),d*cos(a)+6,t+sweep))
        rings.append(row)
    loft('Cape',rings,'Ochre',cloth,closed=False,thickness=5,wrap=False)

    def shoulder_fold(v):
        side = '.L' if v.x>0 else '.R'
        return blend('chest','upper_arm'+side,(abs(v.x)-42)/62)

    rings = []
    for w,d,t,dip in [(45,57,355,25),(67,75,371,28),(85,81,393,13),(104,83,426,12),
                      (108,80,438,10),(112,72,444,5),(114,69,448,0)]:
        row = []
        for i in range(-32,33):
            a = i*pi/32
            f = max(0,-cos(a))
            row.append((w*sin(a),d*cos(a)-9,t+dip*max(0,cos(a))-(t-399)*f**1.5))
        rings.append(row)
    loft('Mantle',rings,'Ochre',shoulder_fold,closed=False,wrap=False,thickness=5)
    rings = []
    for r,t,sag in [(55,357,0),(68,343,15),(78,348,24),(89,372,47),
                   (86,393,66),(79,406,38),(61,396,19)]:
        rings.append([(r*sin(a),r*cos(a)*1.1,t+sag*max(0,cos(a))**2+
                       (392-t)*max(0,-cos(a))**3) for a in angles(48)])
    loft('Hood',rings,'Ochre','chest',closed=False,thickness=6)

    # Stacked scarf folds and two ends of different lengths.
    rings = []
    for r,t in [(41,343),(47,331),(51,330),(54,338),(53,344),(49,347),
                (54,351),(57,359),(54,366),(50,370),(53,376),(47,388),(42,387)]:
        rings.append([(r*sin(a),r*cos(a)-5,t+11*max(0,-cos(a))**3+6*sin(2*a+t*.04))
                      for a in angles(44)])
    loft('Wrap',rings,'Knit','chest',closed=False,thickness=5)
    for s,side in sides:
        end = 570 if s>0 else 548
        rings = []
        for t,x,d,w in [(388,15,73,11),(404,23,85,14),(437,30,89,16),(481,35,93,19),
                        (515,37,96,21),(end-4,40,103,23),(end,40,103,23)]:
            rings.append([(s*(x+w*u),-d+5*u,t-2*u) for u in [i/8 for i in range(-8,9)]])
        loft('Scarf'+side,rings,'Rib','scarf',closed=False,wrap=False,thickness=7)
        for k in range(-2,3):
            x = s*(40+9*k)
            cord('Fringe',[(x,-102+2*k,end-4),(x,-103+2*k,end+7),
                  (x+k,-106+2*k,end+29),(x+k,-106+2*k,end+33)],5.4,'Yarn','scarf')
        droplet('Loop',(s*27,-92,395),(8,5,8),'Cord','chest')
    cord('Fastener',[(-28,-94,395),(-20,-100,395),(0,-102,399),
                     (21,-101,395),(28,-94,395)],3.7,'Cord','chest')
    cord('Toggle',[(-6,-106,413),(-5,-106,411),(4,-106,386),(6,-106,384)],
         7.5,'Timber','chest')

    # Set the fingerprint and its fine ridges against the actual curved panel.
    panel = group.objects[prefix+'Cape'].evaluated_get(bpy.context.evaluated_depsgraph_get())
    def stamp(x,t,depth):
        ok,p,n,_ = panel.ray_cast(point(x,-180,t),Vector((0,1,0)))
        assert ok
        return (x,p.y*unit-depth,t)
    rings = [[stamp(87+10*r*cos(a),577+13*r*sin(a)-4*r*cos(a),d)
              for a in angles(20)] for r,d in [(.8,-2),(1,0),(1,2),(.88,3),(.55,3.8),(.2,4)]]
    loft('Jam',rings,'Berry',cloth)
    path = []
    for i in range(124):
        a = i*.268
        r = (i+1)/153
        path.append(stamp(87+10*r*cos(a),577+13*r*sin(a)-4*r*cos(a),4.4-1.42*r*r))
    cord('Print',path,.57,'Candy',cloth)
    for x,t in [(83,562),(95,588),(76,578)]:
        droplet('Speck',stamp(x,t,1),(1.6,2,1.9),'Berry',cloth)


def waistcoat():
    profile = [(407,45,46),(423,55,49),(447,62,54),(472,69,60),(507,77,70),
               (544,85,78),(560,88,81),(578,97,84),(588,98,84)]
    lathe('Shirt',[(0,-9,t,w-6,d-5) for t,w,d in profile],'Cream',cloth,36,
          closed=False,thickness=4)
    lathe('Collar',[(0,-11,t,w,d) for t,w,d in [(411,40,40),(398,49,47),
          (398,53,51),(410,55,52),(425,54,53)]],'Cream','chest',32,closed=False,thickness=5)
    rings = []
    for t,w,d,gap in [(412,60,55,1.1),(418,64,56,.98),(440,69,59,.55),
                      (466,74,63,.18),(478,76,67,.023),(488,79,70,-.06),
                      (517,83,77,-.06),(552,89,84,-.06),(564,92,85,-.06),
                      (567,91,84,-.06)]:
        row = []
        for i in range(-32,33):
            a = (pi-gap)*i/32
            f = max(0,(t-523)/44)
            notch = max(0,1-abs(abs(i)-28)/4)
            row.append((w*sin(a),d*cos(a)-9-3*max(0,-cos(a))*i/32,
                        t+f*(30*notch+8*max(0,cos(a)))))
        rings.append(row)
    loft('Vest',rings,'Slate',cloth,closed=False,wrap=False,thickness=5)
    for t,d in [(495,86),(522,93),(549,99)]:
        droplet('Button',(2,-d,t),(9,6,9),'Timber',cloth)
    for s,side in sides:
        rings = []
        for x,w in [(6,6),(15,12),(32,20),(40,19),(42,11)]:
            rings.append([(s*x,-78+.12*x+w*.62*cos(a),439+w*sin(a)) for a in angles(12)])
        loft('Bow'+side,rings,'Ribbon','chest')
        rings = []
        for t in (526,528,541,543):
            row = []
            for x in range(34,75,4):
                d = 98-.006*x*x-.105*x+3*s
                row.append((s*x,-d,t-(x-34)*.24))
            rings.append(row)
        loft('Welt'+side,rings,'Slate',cloth,closed=False,wrap=False,thickness=7)
    droplet('Knot',(0,-72,439),(12,23,12),'Ink','chest')


sleeves()
if story:
    cape()
else:
    waistcoat()

skin = group.objects[prefix+'Body']
fit_digits(rig,skin)
pose = rig.pose.bones
mask_group = skin.vertex_groups.new(name='Under clothes')
for v in skin.data.vertices:
    x,y,z = v.co*unit
    t = ground-z
    if story:
        hidden = (70<=v.index<126 or 232<=v.index<288 or
                  (351<t<600 and abs(x)<75 and (abs(x)>21 or t>389 or y>0)))
    else:
        hidden = (70<=v.index<118 or 232<=v.index<280 or
                  (409<t<600 and abs(x)<99 and (abs(x)>25 or t>442 or y>0)))
    if hidden:
        mask_group.add([v.index],1,'REPLACE')
mask = skin.modifiers.new('Under clothes','MASK')
mask.vertex_group = mask_group.name
mask.invert_vertex_group = True
mask.threshold = .5

# Rounded boxes in local XYZ. The top and base have extra support loops.
def block(name, centre, size, radius, mat, bone, basis=Matrix.Identity(3)):
    w,d,h = Vector(size)/2
    b = min(radius,h*.86)
    rings = []
    for z,r in [(-h,radius*.37),(-h,radius*.68),(-h+b*.36,radius),(-h+b,radius),
                (h-b,radius),(h-b*.36,radius),(h,radius*.68),(h,radius*.37)]:
        row = []
        for i in range(4):
            x = (w-radius)*(1 if i in (0,3) else -1)
            y = (d-radius)*(1 if i<2 else -1)
            for k in range(3):
                a = (i+k/2)*pi/2
                off = basis @ Vector((x+r*cos(a),y+r*sin(a),z))
                row.append((centre[0]+off.x,centre[1]+off.y,centre[2]-off.z))
        rings.append(row)
    loft(name,rings,mat,bone)

def join_prop(name):
    bpy.ops.object.select_all(action='DESELECT')
    parts = [o for o in group.objects if o.type=='MESH' and name in o.vertex_groups]
    for o in parts:
        o.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join()
    parts[0].name = prefix+'Prop_'+name.title()


if story:
    tint('Cover','006753','Canvas')
    tint('Paper','ffebc9','Canvas')
    tint('Bookmark','ed6833','Canvas')
    for s,side in sides:
        x = 340+43*s
        block('Board',(x,0,464),(86,112,9),6,'Cover','book')
        block('Leaves',(x,0,452),(83,104,17),7,'Paper','book')
        for t in (449,454,458):
            block('Edge',(x,0,t),(83,105,1.5),4,'Cream','book')
    cord('Binding',[(340,y,461) for y in (-57,-55,55,57)],9,'Cover','book')
    block('Marker',(362,-61,461),(13,58,3),2,'Bookmark','book')
    rings = []
    for x,z in [(0,0),(6,0),(27,1),(54,1),(77,0),(81,0)]:
        rings.append([(340-x,y,442-z) for y in (-51,-49,-20,20,49,51)])
    loft('Prop_Page',rings,'Paper','page',closed=False,wrap=False,thickness=2)
    join_prop('book')
else:
    tint('Frame','40272a','Cocoa')
    lathe('Grip',[(-320,0,t,r,r) for t,r in [(393,9),(442,10),(449,10),(465,10),
          (494,10),(537,10),(545,10),(553,5)]],'Timber','glass')
    for t in (404,542):
        lathe('Ferrule',[(-320,0,t+d,r,r) for d,r in [(-7,12),(-6,18),(6,18),(7,12)]],
              'Frame','glass')
    rings = []
    for r,y in [(42,-6),(44,-11),(53,-11),(57,-6),(57,6),(53,11),(44,11),(42,6)]:
        rings.append([(-320+r*cos(a),y,347+r*sin(a)) for a in angles(48)])
    loft('Rim',rings,'Frame','glass',closed=False,loop=True)
    lens = tint('Lens','d3f7ff','Mint')
    tree = lens.node_tree
    clear = tree.nodes.new('ShaderNodeBsdfTransparent')
    clear.inputs[0].default_value = (.86,.96,.985,1)
    tree.links.new(clear.outputs[0],tree.nodes['Material Output'].inputs['Surface'])
    droplet('Lens',(-320,0,347),(48,6,48),'Lens','glass')
    cord('Glint',[(-320+35*cos(a),-5,347+35*sin(a)) for a in (3.4,3.54,3.9,4.1)],
         2.8,'Ivory','glass')
    join_prop('glass')

palm = {}
for s, side in sides:
    u = Vector((s*54,0,36)).normalized()
    v = Vector((s*36,0,-54)).normalized()
    n = Vector((0,-1,0))
    palm[side] = Matrix((u,v,n)).transposed()


def rot(axis, degrees):
    return Matrix.Rotation(radians(degrees),3,axis)


def turn(name, delta):
    bone = pose[name]
    basis = bone.bone.matrix_local.to_3x3()
    bone.rotation_mode = 'QUATERNION'
    bone.rotation_quaternion = (basis.inverted() @ delta @ basis).to_quaternion()
    bone.keyframe_insert('rotation_quaternion', frame=frame, group=name)


def move(name, delta):
    bone = pose[name]
    bone.location = bone.bone.matrix_local.to_3x3().inverted() @ Vector(delta)/unit
    bone.keyframe_insert('location', frame=frame, group=name)


def aim(name, direction):
    b = pose[name].bone
    return (b.tail_local-b.head_local).rotation_difference(Vector(direction)).to_matrix()


# Solve the two arm links from the wrist position and an elbow direction.
def reach(side, wrist, pole, hand):
    upper, lower = 'upper_arm'+side, 'forearm'+side
    shoulder = pose[upper].bone
    target = (point(*wrist)-shoulder.head_local)*unit
    l1 = unit*shoulder.length
    l2 = unit*pose[lower].bone.length
    mid = (target.length_squared+l1*l1-l2*l2)/(2*target.length)
    out = target.cross(Vector(pole)).cross(target).normalized()
    elbow = target.normalized()*mid+out*sqrt(l1*l1-mid*mid)
    a = aim(upper,elbow)
    b = aim(lower,target-elbow)
    # Share the twist between the forearm and wrist.
    axis = (pose[lower].bone.tail_local-pose[lower].bone.head_local).normalized()
    twist = (b.inverted() @ hand).to_quaternion()
    angle = 2*atan2(axis.dot(Vector(twist[1:])),twist.w)
    b = b @ Matrix.Rotation(angle*.72,3,axis)
    turn(upper,a)
    turn(lower,a.inverted() @ b)
    turn('hand'+side,b.inverted() @ hand)


def read_book(i):
    # The fingers catch the outside corner, then release the leaf over the spine.
    angle = [0,0,9,37,69,101,137,168,180,180,180,0][i]
    turn('page',rot('Y',angle))
    move('book',(-325,-182,-9))
    turn('book',rot('X',-6))
    hold = rot('Z',-25) @ rot('X',10) @ Matrix.Diagonal((-1,-1,-1))
    reach('.L',(83,-95,493),(1,0,-.8),hold @ palm['.L'].inverted())
    x,y,t,pitch = [(-121,-92,408,-22),(-117,-102,425,-22),(-115,-109,412,-22),
                   (-102,-112,378,-20),(-69,-123,356,-14),(-35,-127,355,-13),
                   (-17,-121,352,-14),(-16,-123,369,-15),(-32,-121,380,-13),
                   (-64,-113,375,-12),(-97,-102,368,-14),(-118,-94,378,-17)][i]
    hand = rot('Z',-123) @ rot('X',pitch)
    reach('.R',(x,y,t),(-1,0,-.8),hand @ palm['.R'].inverted())


def inspect(i):
    up = [0,.12,.32,.91,1,1,1,1,1,.92,.3,.11][i]
    nod = [0,0,0,0,0,.4,1,.48,.06,0,0,0][i]
    orient = Matrix(((0,0,-1),(0,-1,0),(-1,0,0)))
    hand = rot('Y',-27+(37+2.6*max(0,i-4))*up) @ rot('X',17*up) @ orient
    reach('.R',(-119+7*up,-78-22*up,499-97*up+19*nod),(-1,.52,-.65),
          hand @ palm['.R'].inverted())
    turn('glass',palm['.R'] @ orient.inverted())
    delta = pose['hand.R'].bone.head_local-pose['glass'].bone.head_local
    move('glass',delta*unit+palm['.R'] @ Vector((-7,35,-32)))
    return nod


scene.frame_start, scene.frame_end = 0,11
scene.render.fps, scene.render.fps_base = 12,1
prop = 'book' if story else 'glass'
for state in ('Working','Waiting','Done','Blink','Idle'):
    action = data.actions.new(prefix+state)
    action.use_fake_user = True
    rig.animation_data.action = action
    working, waiting, done = state == 'Working', state == 'Waiting', state == 'Done'
    for frame in range(13):
        i = frame%12
        t = tau*i/12
        lift, follow = -cos(t), -cos(t-.86)
        sway = sin(t) if waiting else 0
        hop = [-3,-11,-18,8,36,53,58,53,36,8,-13,0][i] if done else 0
        bounce = hop if done else 4*lift
        rise = max(0,hop)/58
        if done:
            lift = rise
            follow = rise-.8*sin(t) if hop>0 else 0
        move('hips',(10*sway,0,bounce))
        turn('spine',rot('Z',4*sin(t) if working else 0) @ rot('X',0 if done else -2*lift))
        turn('chest',rot('Y',-4*sway))
        pose[prop].scale = (1,1,1) if working else (0,0,0)
        pose[prop].keyframe_insert('scale',frame=frame,group=prop)
        nod = 0
        if working:
            if story:
                read_book(i)
            else:
                nod = inspect(i)
        for s, side in sides:
            move('thigh'+side,(-10*sway,0,hop-bounce))
            move('foot'+side,(0,0,-min(0,hop)))
            if waiting and s>0:
                wave = rot('Y',24+20*sin(2*t)) @ Matrix(((1,0,0),(0,0,1),(0,1,0)))
                reach(side,(sx+101+6*cos(t),-62,shoulder-18+7*lift),(1,0,-1),
                      wave @ palm[side].inverted())
            elif not working or (not story and s>0):
                across, along = palm[side].col[0], palm[side].col[1]
                upper = rot('Y',-s*(3*follow if not done else 70*rise)) @ rot('X',6 if not done else -32*rise)
                lower = (rot('Y',-s*31*rise) @ upper @ rot(across,-s*(14+5*lift if not done else 24*rise))
                         @ rot(along,-s*24*(rise if done else 1)))
                hand = rot('Y',s*(9 if not done else -18*rise)) @ lower @ rot(along,-s*19*(rise if done else 1))
                turn('upper_arm'+side,upper)
                turn('forearm'+side,upper.inverted() @ lower)
                turn('hand'+side,lower.inverted() @ hand)
            turn('ear_1'+side,rot('Y',s*(4*follow+2*lift)))
            turn('ear_2'+side,rot('X',6*follow))
            turn('ear_3'+side,rot('Y',s*6*follow))
            if story:
                turn('curl'+side,rot('Y',s*5*follow))
            eye_bone = pose['pupil'+side]
            eye_bone['Blink'] = 1.0 if state == 'Blink' and i == 7 else 0.0
            eye_bone.keyframe_insert('["Blink"]',frame=frame,group=eye_bone.name)
            move('brow'+side,(0,0,2*lift+3*rise))
            u = palm[side].col[0]
            for digit,bend,curl in [('index',52,80),('middle',46,74),('little',19,65),('thumb',126,-92)]:
                if done:
                    bend,curl = 55*rise,65*rise
                elif not working or s>0:
                    bend,curl = (0,0) if waiting or working else (8,6)
                elif story:
                    bend,curl = (0,0) if digit in ('thumb','index') else (-9,-12)
                turn(digit+side,rot(u,s*bend))
                turn(digit+'_tip'+side,rot(u,s*curl))
        if story:
            turn('bun',rot('Y',4*follow))
            turn('quill',rot('Z',4*follow))
            turn('scarf',rot('Y',3*follow) @ rot('X',-2*rise))
        else:
            move('thumb.R',palm['.R'] @ Vector((14,-11,-29))*(1 if working else 0))
            turn('beard',rot('X',4*follow))
        pitch = (14+3*lift if story else 10*nod) if working else -5*rise+lift
        turn('head',rot('X',pitch) @ rot('Z',-5*sin(t) if working else 2*follow) @ rot('Y',-3*lift))
        move('Gaze',(-34*cos(t) if working and story else -10*sway,0,-83 if working and story else 10))

scene.frame_set(0)


# Keep the sprite view and all clips in the editable file.
bpy.ops.object.select_all(action='DESELECT')
bpy.context.view_layer.objects.active = rig
rig.select_set(True)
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
scene.name = title
for area in bpy.context.screen.areas:
    if area.type == 'VIEW_3D':
        area.spaces.active.region_3d.view_perspective = 'CAMERA'
        area.spaces.active.overlay.show_overlays = False
        area.spaces.active.shading.color_type = 'MATERIAL'
bpy.context.preferences.filepaths.save_version = 0
bpy.context.preferences.filepaths.file_preview_type = 'NONE'
data.orphans_purge(do_recursive=True)
target = studio / (character+'.blend')
bpy.ops.wm.save_as_mainfile(filepath=str(target),compress=True)
sidecar(target,'jamgoblin','tools/art/make_studio.py',title+' with four loops and a blink',
        sources=[pec,ROOT/'tools/art/blender/digits.py',ROOT/'tools/art/blender/loft.py',
                 studio/'key.png',studio/'props.png',studio/'turnaround.png',Path(__file__)])
