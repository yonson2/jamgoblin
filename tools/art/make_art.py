"""Build Art from the approved sheet and Pec's editable cage. Run in Blender 5.3."""
from math import cos, exp, pi, radians, sin, sqrt, tau
from pathlib import Path
import sys

import bmesh
import bpy
from mathutils import Color, Matrix, Vector

sys.path.insert(0, str(Path(__file__).parent))
from common import ROOT, sidecar
from blender.digits import fit_digits

art = ROOT / 'art-src/studio/art'
pec = ROOT / 'art-src/brand/pec/3d/turnaround/pec.blend'
bpy.ops.wm.open_mainfile(filepath=str(pec))
scene = bpy.context.scene
data = bpy.data
group = data.collections['Pec']
group.name = 'Art'
rig = group.objects['Pec_Rig']
rig.name = rig.data.name = 'Art_Rig'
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
    if part.startswith(('Head', 'Body', 'Eye_', 'Lids.', 'Brows', 'Tooth', 'Tongue')):
        obj.name = obj.data.name = 'Art_' + part
        if obj.vertex_groups.get('no_outline'):
            obj.vertex_groups.remove(obj.vertex_groups['no_outline'])
    else:
        data.objects.remove(obj, do_unlink=True)

# Sheet pixels, relative to the centre line. Depth increases towards the back.
unit = 680


def point(x, depth, row):
    return Vector((x, depth, 796 - row)) / unit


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


tint('Mint', '91e8c7')
tint('Brow', '237860')
tint('Freckle', 'ff9c7d')
tint('Canvas', 'f7dfc7')
tint('Twine', 'f28b40', 'Canvas')
tint('Band', 'd97434', 'Canvas')
tint('Locks', 'c1e6b9', 'Mint')
tint('Speck', '41ac85', 'Nostril')


def head(x, y, z):
    row = interp(z, [(553,316),(562,311),(579,299),(596,291),(646,265),
                     (660,259),(685,245),(719,223),(798,174),(905,111)])
    width = interp(z, [(553,.24),(562,.33),(579,.391),(603,.439),(646,.472),
                       (698,.513),(765,.534),(905,.55)])
    depth = .485*y - 5 - 4*exp(-((z-714)/52)**2)
    if y > 0:
        depth = .46*y - 5
    if z < 590:
        depth -= (590-z)*.42
    if z > 660 and y < -155:
        depth += min(1,(z-660)/12) * (-155-y)*.08
    if y < -178 and z > 663:
        tip = min(1,(-y-178)/25)
        depth -= 5*tip**3
        row -= 2*tip
        width *= 1-.22*tip
    return point(width*x, depth, row)


def eye(x, y, z):
    s = 1 if x >= 0 else -1
    return point(s*(44+(abs(x)-83)*.515), .49*y-8, 223-(z-719)*.507)


def body(i, x, y, z):
    s = 1 if x >= 0 else -1
    x = abs(x)
    # The arm rings separate from the torso at the shoulder.
    if 70 <= i < 142 or 232 <= i < 304:
        k = (i-70 if i < 142 else i-232)//8
        a, t = [(36,370),(44,382),(53,395),(68,414),(77,427),
                (86,440),(102,461),(117,481),(125,493)][k]
        cx, cz = [(97,491),(110,478),(122,464),(138,446),(148,435),
                  (157,425),(179,401),(197,381),(206,370)][k]
        radius = .363 if k in (3,4,5) else .43
        return point(s*(a+(x-cx)*radius),4+y*radius,t-(z-cz)*radius)
    if 344 <= i < 432 or 533 <= i < 621:
        return point(s*(125+(x-206)*.585), 4+y*.56, 493-(z-370)*.698)
    if i >= 432:
        return point(s*(52+(x-91)*.642+max(0,-y-10)*.116), y*.653-6, 796-z*.72)
    if 143 <= i <= 182 or 304 <= i < 344:
        row = interp(z, [(79,733),(105,688),(121,645),(136,611),(163,557)])
        return point(s*(44-(z-79)*.09+(x-(91-(z-79)*.13))*.351), (y+9)*.425-min(14,(z-79)*.28), row)
    row = interp(z, [(180,541),(205,522),(251,492),(308,457),(365,428),
                     (425,400),(477,377),(522,351),(545,339),(568,318),(628,280)])
    return point(s*x*.404, y*.39, row)


for o in group.objects:
    if o == rig:
        continue
    for v in o.data.vertices:
        x, y, z = v.co*1000
        if o.name == 'Art_Body':
            v.co = body(v.index,x,y,z)
        elif o.name.startswith(('Art_Eye', 'Art_Lids')):
            v.co = eye(x,y,z)
        elif o.name == 'Art_Brows':
            v.co = point(x*.56, .49*y-8, 177-(z-800)*.395)
        elif o.name == 'Art_Tooth':
            v.co = point((x-36)*.51+8.5, .47*y-8, 267-(z-646)*.56)
        elif o.name == 'Art_Tongue':
            v.co = point(.40*x,.47*y-6,285-(z-607)*.44)
        else:
            v.co = head(x,y,z)
    if o.data.shape_keys:
        for key in o.data.shape_keys.key_blocks:
            for v in key.data:
                v.co = eye(*(v.co*1000))
tooth = group.objects['Art_Tooth'].copy()
tooth.data = tooth.data.copy()
tooth.name = 'Art_Tooth.R'
group.objects.link(tooth)
for v in tooth.data.vertices:
    v.co.x -= 17/unit
group.objects['Art_Tooth'].name = 'Art_Tooth.L'

bpy.context.view_layer.objects.active = rig
rig.select_set(True)
bpy.ops.object.mode_set(mode='EDIT')
bones = rig.data.edit_bones
for b in list(bones):
    if b.name.startswith(('tie','ribbon','prop_','jam_')):
        bones.remove(b)


def joint(name, a, b, parent=None):
    bone = bones.get(name) or bones.new(name)
    if parent:
        bone.parent = bones[parent]
    bone.head, bone.tail = point(*a), point(*b)


joint('hips',(0,0,518),(0,0,457))
joint('spine',(0,0,457),(0,0,400))
joint('chest',(0,0,400),(0,0,346))
joint('neck',(0,0,346),(0,0,305))
joint('head',(0,0,305),(0,4,162))
joint('jaw',(0,-20,259),(0,-70,286))
joint('tongue',(0,-46,284),(0,-75,281))
joint('pocket',(0,-65,510),(0,-60,454))
joint('Gaze',(0,-326,223),(0,-326,182))
joint('hair',(0,42,162),(0,67,274),'head')
joint('beret',(0,0,150),(-44,0,78),'head')
for s, side in sides:
    joint('socket'+side,(s*17,-30,223),(s*17,-30,208))
    for name in ('aim','pupil'):
        joint(name+side,(s*17,-30,223),(s*14.36,-76,223))
    joint('brow'+side,(s*25,-73,177),(s*60,-58,175))
    joint('smile'+side,(s*33,-64,263),(s*43,-81,263))
    joint('shoulder'+side,(s*13,0,359),(s*36,4,370))
    joint('upper_arm'+side,(s*36,4,370),(s*86,4,440))
    joint('forearm'+side,(s*86,4,440),(s*125,4,493))
    joint('hand'+side,(s*125,4,493),(s*161,4,547))
    joint('ear_1'+side,(s*74,0,201),(s*109,22,260))
    joint('ear_2'+side,(s*109,22,260),(s*126,44,321))
    joint('ear_3'+side,(s*126,44,321),(s*132,54,383))
    joint('thigh'+side,(s*34,0,520),(s*40,-12,645))
    joint('shin'+side,(s*40,-12,645),(s*44,0,733))
    joint('foot'+side,(s*44,0,733),(s*52,-82,778))
joint('brush',(-310,0,500),(-310,0,390),'hand.R')
joint('palette',(280,0,500),(346,0,500),'hand.L')
bpy.ops.object.mode_set(mode='OBJECT')


# Loft cross sections. Wrap U along each ring, V along the length.
def loft(name, rings, material, weights, *, closed=True, thickness=0, sub=2, wrap=True, loop=False):
    n, m = len(rings[0]), len(rings)
    verts = [point(*v) for ring in rings for v in ring]
    faces, uvs = [], []
    for j in range(m if loop else m-1):
        for i in range(n if wrap else n-1):
            a, b = j*n+i, j*n+(i+1)%n
            faces.append((a,b,(b+n)%(m*n),(a+n)%(m*n)))
            uvs.append([(u/n, .2+.6*v/(m if loop else m-1)) for u,v in
                        [(i,j),(i+1,j),(i+1,j+1),(i,j+1)]])
    if closed:
        for j in (0,m-1):
            centre = len(verts)
            verts.append(sum(verts[j*n:(j+1)*n],Vector())/n)
            for i in range(0,n,2):
                faces.append([centre]+[j*n+k%n for k in (i,i+1,i+2)])
                v = .1 if j == 0 else .9
                uvs.append([(.5,v)]+[(.5+.09*cos(tau*k/n),v+.09*sin(tau*k/n))
                                      for k in (i,i+1,i+2)])
    mesh = data.meshes.new('Art_'+name)
    mesh.from_pydata(verts,[],faces)
    uv = mesh.uv_layers.new()
    for poly, coords in zip(mesh.polygons,uvs):
        poly.use_smooth = True
        for k, pair in zip(poly.loop_indices,coords):
            uv.data[k].uv = pair
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
    bm.to_mesh(mesh)
    bm.free()
    obj = data.objects.new(mesh.name,mesh)
    group.objects.link(obj)
    obj.parent = rig
    mesh.materials.append(data.materials[material])
    for i, v in enumerate(verts):
        mix = {weights:1} if isinstance(weights,str) else weights(v*unit)
        for key, w in mix.items():
            if w > 0:
                vg = obj.vertex_groups.get(key) or obj.vertex_groups.new(name=key)
                vg.add([i],w,'REPLACE')
    obj.modifiers.new('Armature','ARMATURE').object = rig
    if thickness:
        mod = obj.modifiers.new('Thickness','SOLIDIFY')
        mod.thickness = thickness/unit
        mod.offset = 0
    mod = obj.modifiers.new('Subdiv','SUBSURF')
    mod.levels = 2
    mod.render_levels = sub
    return obj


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


# A rolled leading edge and a concave inner surface. Cut into the right rim.
for s, side in sides:
    rings = []
    section = [(-.98,-.10),(-.89,-.30),(-.59,-.34),(-.24,-.32),(.1,-.38),
               (.4,-.75),(.62,-.96),(.83,-1),(.98,-.84),(1.05,-.56),
               (1.01,-.14),(.89,.30),(.64,.74),(.27,.98),(-.2,1),
               (-.62,.76),(-.9,.47),(-1,.18)]
    for x,y,t,w,d in [(72,0,186,17,20),(81,4,207,24,29),(98,15,235,26,34),
                      (115,30,264,29,35),(124,43,299,28,34),(128,50,327,26,30),
                      (129,51,339,24,28),(130,52,342,23,27),(130,52,346,23,26),
                      (130,52,351,22,25),(130,52,354,21,24),(130,53,366,17,20),
                      (131,54,380,11,14),(132,54,385,6,7),(132,54,386,2,2)]:
        notch = {342:12,346:16,351:12}.get(t,0) if s == -1 else 0
        rings.append([(s*(x+w*u-notch*max(0,(u-.32)/.72)),y+d*v,t)
                      for u,v in section])
    def ears(v):
        t = 796-v.z
        if t < 230:
            return blend('head','ear_1'+side,(t-187)/43)
        if t < 295:
            return blend('ear_1'+side,'ear_2'+side,(t-234)/54)
        return blend('ear_2'+side,'ear_3'+side,(t-295)/55)
    loft('Ear'+side,rings,'Mint',ears,sub=3)


# Beret in tilted local coordinates. The crown falls over the right temple.
def hat(x,y,t):
    brim = 18*exp(-((x+14)/65)**2)*max(0,-y/90)
    crown = max(0, 1-abs(t+37)/43)
    return (x*.918+t*.397, y+7, 138-x*.387+t*.85+.14*y-brim+crown*(7-.09*y))


for name, mat, profile in [
    ('Band','Band',[(0,0,86,87),(0,8,92,93),(0,18,95,96),(0,23,94,96),(0,24,88,89)]),
    ('Beret','Twine',[(-26,-58,18,15),(-25,-58,61,52),(-25,-52,97,82),
                      (-24,-37,120,98),(-24,-17,134,113),(-24,4,132,116),
                      (-23,18,124,111),(-19,22,110,102),(-14,17,96,92),(0,9,83,82)]),
    ('Stem','Twine',[(-25,-47,8,8),(-25,-58,8,8),(-26,-79,10,10),
                     (-31,-89,15,14),(-32,-99,14,13),(-30,-104,8,8),(-29,-106,3,3)])]:
    loft(name, [[hat(cx+w*cos(a),d*sin(a),t+(sin(3*a+.5)*4+cos(5*a)*2)*w/120)
                 for a in angles(40)] for cx,t,w,d in profile],mat,'beret',
         closed=name!='Band', thickness=5 if name=='Band' else 0,sub=3)


# Set the small marks against the evaluated cheeks, including the nose bridge.
face = group.objects['Art_Head'].evaluated_get(bpy.context.evaluated_depsgraph_get())


def mark(x,t,w,h,material):
    hit, p, normal, _ = face.ray_cast(point(x,-180,t),Vector((0,1,0)))
    assert hit
    across = Vector((1,0,.2))
    up = normal.cross(across).normalized()
    across = up.cross(normal)
    rings = []
    for d, r in [(-1,.7),(-.25,1.1),(.26,1),(.51,.68),(.57,.25)]:
        row = []
        for a in angles(12):
            q = p*unit + normal*d + across*(r*w*cos(a)) + up*(r*h*sin(a))
            row.append((q.x,q.y,796-q.z))
        rings.append(row)
    loft(material,rings,material,'head')


for s, side in sides:
    mark(s*53,256,5.9,5.1,'Freckle')
    mark(s*63,254,5.8,5.3,'Freckle')
    mark(s*6,248,1.5,.87,'Nostril')
for x,t,r in [(-12,236,1.2),(-7,226,1.55),(0,231,2.1),(6,223,1.34),
              (9,233,1.45),(3,238,.94),(-4,237,.85)]:
    mark(x,t,r,r,'Speck')


def lock(path, normal):
    centres = [Vector(v[:3]) for v in path]
    rings = []
    for i, (p, (_,_,_,w)) in enumerate(zip(centres,path)):
        axis = (centres[min(i+1,len(path)-1)] - centres[max(i-1,0)]).normalized()
        u = axis.cross(normal).normalized()
        v = u.cross(axis)
        rings.append([p+w*(u*cos(a)+v*(.69*sin(a)+.065*sin(7*a))) for a in angles(24)])
    loft('Lock',rings,'Locks',lambda p: blend('head','hair',(796-p.z-175)/105))


# Nape, then a second layer of shorter curls.
for i in range(-4,5):
    a = i*.349
    wave = 1 if i%2 else -1
    def strand(r,y,t,w,sweep):
        return (r*sin(a)+sweep*cos(a),y+r*cos(a)-sweep*sin(a),t,w)
    n = Vector((sin(a),cos(a),0))
    lock([strand(68,4,151-24*sin(a),15,0),strand(86,2,185-20*sin(a),29,2),
          strand(87,0,223,28,-10),strand(84,-1,261,25,1),
          strand(74,-2,283,20,wave*8),strand(63,-2,299,13,wave*10),
          strand(59,-1,312+9*cos(i*2),.4,-wave*3)],n)
    if i%2:
        lock([strand(73,0,157-20*sin(a),14,0),strand(90,0,192-14*sin(a),23,0),
              strand(94,2,226,26,6),strand(101,3,253,17,-4),
              strand(110,4,267,8,-17),strand(117,4,263,.4,-34)],n)

lock([(17,74,163,14),(27,91,201,23),(34,101,237,24),
      (14,109,263,18),(-7,110,272,10),(-27,113,266,.4)], Vector((0,1,0)))
front = Vector((0,-1,0))
for s, side in sides:
    normal = Vector((s,0,0))
    lock([(65*s,-33,153-18*s,14),(83*s,-19,178-13*s,23),(96*s,11,205,20),
          (99*s,53,221,13),(104*s,84,219,.4)],normal)
    lock([(60*s,2,245,14),(67*s,1,271,17),(54*s,-7,291,13),
          (51*s,-8,311,7),(61*s,-4,324,.4)],normal)
    lock([(67*s,-12,187,13),(76*s,-22,211,18),(78*s,-24,248,15),
          (90*s,-23,273,10),(78*s,-23,291,5),(70*s,-23,298,.4)],front)
    lock([(70*s,-33,216,10),(78*s,-35,252,11),(91*s,-42,282,5),
          (110*s,-57,277,.3)],front)
    lock([(54*s,-48,160-7*s,16),(79*s,-47,186,15),(84*s,-45,213,10),
          (76*s,-46,231,5),(69*s,-50,236,.4)],front)
lock([(-55,-44,172,18),(-87,-35,194,16),(-110,-21,203,7),(-124,-9,215,.3)],front)
lock([(39,-60,128,16),(61,-58,159,17),(91,-42,170,13),
      (113,-29,162,9),(120,-26,144,.3)],front)
lock([(63,-47,154,15),(80,-45,187,16),(98,-35,200,11),
      (130,-23,203,7),(136,-16,219,.4)],front)
lock([(5,-63,135,13),(34,-70,127,13),(52,-70,144,11),(51,-74,159,7),
      (39,-78,169,.4)],front)
lock([(-16,-65,141,11),(7,-77,134,20),(26,-85,146,21),
      (21,-91,171,17),(4,-96,188,10),(-13,-99,190,.4)],front)


# Flare the lower smock and let the hem fall into broad folds.
def cloth(v):
    t = 796-v.z
    if t < 433:
        return blend('chest','spine',(t-377)/56)
    return blend('spine','hips',(t-519)/68)


def neckline(a):
    return exp(-abs(a-pi)*3.9)


rings = []
for t,w,d,dip in [(332,30,38,54),(340,34,39,49),(358,42,41,38),
                  (389,48,47,19),(419,54,51,0),(449,63,57,0),
                  (481,73,65,0),(520,87,76,0),(560,101,87,0),
                  (577,105,91,0),(581,105,91,0),(582,107,93,0),(591,107,94,0),(593,106,93,0)]:
    row = []
    for a in angles(64):
        f = max(0,(t-450)/143)**2
        fold = f*(6*cos(6*a)+3*cos(4*a)) + 1.5*sin(5*a)
        row.append(((w+fold)*sin(a),(d+fold)*cos(a)-19*max(0,cos(a))*min(1,(t-332)/92),
                    t+dip*neckline(a)+f*(5*cos(6*a)-4*sin(a)**2)))
    rings.append(row)
rings_smock = rings
smock = loft('Smock',rings,'Canvas',cloth,closed=False,thickness=5)

rings = []
for t,w,d,dip in [(341,29,39,44),(326,30,40,58),(326,34,43,58),
                  (336,40,42,48),(353,47,48,31),(361,49,49,23)]:
    row = []
    for a in angles(64):
        front = max(0,-cos(a))
        rise = (t-326)/35*9*front*sin(4*a)**2
        row.append((w*sin(a),d*cos(a)-3*front+3*neckline(a),t+dip*neckline(a)-rise-6*sin(a)**2))
    rings.append(row)
loft('Collar',rings,'Canvas','chest',closed=False,thickness=6,sub=3)

for s, side in sides:
    def sleeve(v):
        along = (abs(v.x)-36)*.581+(426-v.z)*.814
        if along > 60:
            return blend('upper_arm'+side,'forearm'+side,(along-60)/76)
        return blend('chest','upper_arm'+side,(along+17)/43)
    rings = []
    for l,r in [(-18,10),(-13,19),(0,21),(26,24),(49,28),(55,28),
                (57,34),(63,36),(72,35),(75,30),(77,36),(84,39),
                (93,38),(99,32),(97,29),(93,27),(89,27)]:
        l *= .92
        rings.append([(s*(36+.581*l+.814*r*cos(a)),4+r*sin(a),
                       370+.814*l-.581*r*cos(a)) for a in angles(28)])
    loft('Sleeve'+side,rings,'Canvas',sleeve,closed=False,thickness=4,sub=3)

# Rounded patch pocket. The top edge doubles back inside the opening.
pocket = []
for t,w,d,bulge in [(462,39,59,11),(454,40,59,15),(454,41,59,20),
                    (465,41,61,20),(467,41,62,16),(469,41,62,16),(494,41,69,18),
                    (511,37,73,16),(519,27,76,12),(523,18,77,9),(524,9,77,8),(524,2,77,5)]:
    pocket.append([(w*u,-d+16*u*u-bulge*(1-u**8),t-3*u*u)
                   for u in [i/12 for i in range(-12,13)]])
loft('Pocket',pocket,'Canvas','pocket',closed=False,wrap=False,thickness=5,sub=3)


lathe('Jam',[(30,-66,448,3,3),(30,-67,449,9,7),(30,-69,455,10,10),
             (30,-73,462,7,7),(30,-77,467,4,4),(30,-78,473,4,4),
             (30,-79,480,6.6,6),(30,-79,486,4,4),(30,-79,487,1,1)],'Berry','pocket')
droplet('Spill',(23,-69,455),(14,7,4.5),'Berry','pocket')


# Paint in the smock's UV space so the dry edges deform with the folds.
def smudges():
    import numpy as np
    rng = np.random.default_rng(42)
    size = 1024
    a = tau*np.arange(size)/size
    row = np.interp(np.arange(size)/size,np.linspace(.2,.8,len(rings_smock)),
                    [r[0][2] for r in rings_smock])[:,None]
    x = np.interp(row,[370,420,480,520,590],[45,54,73,87,107])*np.sin(a)
    pixels = np.zeros((size,size,4),dtype='f')
    pixels[:,:,3] = 1
    for cx,t,w,h,back,code in [(-31,402,8,15,False,'ff922f'),(29,395,14,19,False,'6bd7a7'),
                              (-60,546,18,24,False,'6bd7a7'),(52,547,20,23,False,'ff922f'),
                              (55,549,19,22,True,'6bd7a7'),(-58,550,16,20,True,'ff922f')]:
        u = (x-cx)/w
        v = (row-t)/h
        if back:
            u = -u
        brush = np.zeros_like(u)
        for k in range(32):
            off = rng.uniform(-.72,.72)
            length = rng.uniform(.72,1.15)*(1-.55*abs(off))
            distance = ((u+v*.78-off+rng.uniform(-.25,.25)*v)/rng.uniform(.045,.15))**2
            distance += ((v-off*.5+rng.uniform(-.2,.2))/length)**6
            brush = np.maximum(brush,np.clip(1.7-distance,0,1)*rng.uniform(.42,.95))
        mask = (np.cos(a)>0)==back
        brush *= mask*rng.uniform(.65,1.12,brush.shape).clip(0,1)
        pixels[:,:,:3] += brush[:,:,None]*np.array(colour(code)[:3])
        pixels[:,:,3] -= brush
    pixels[:,:,:3] += pixels[:,:,3:]*np.array(data.materials['Canvas'].diffuse_color[:3])
    pixels[:,:,3] = 1
    image = data.images.new('Dry brush',size,size)
    image.colorspace_settings.name = 'Non-Color'
    image.pixels.foreach_set(pixels.ravel())
    image.pack()
    m = data.materials['Canvas'].copy()
    m.name = 'Painted canvas'
    smock.data.materials[0] = m
    tree = m.node_tree
    tex = tree.nodes.new('ShaderNodeTexImage')
    tex.image = image
    tex.location = (-400,400)
    tree.links.new(tex.outputs['Color'],tree.nodes['Principled BSDF'].inputs['Base Color'])


smudges()


# Props park to either side in the rest pose. Each grip uses a single rigid bone.
for name, code in [('Orange','ff790c'),('Peppermint','6adfa7'),('Vanilla','ffe1ae')]:
    tint(name,code,'Berry')
for name, code, dark in [('Pear','e9a160','ba6b36'),('Walnut','c57840','984420')]:
    wood = tint(name,code,'Wood')
    tree = wood.node_tree
    coord = tree.nodes.new('ShaderNodeTexCoord')
    scale = tree.nodes.new('ShaderNodeVectorMath')
    scale.operation = 'MULTIPLY'
    scale.inputs[1].default_value = (2,1,16) if name=='Pear' else (7,7,1)
    noise = tree.nodes.new('ShaderNodeTexNoise')
    noise.inputs['Scale'].default_value = 1.8
    noise.inputs['Detail'].default_value = 1
    ramp = tree.nodes.new('ShaderNodeValToRGB')
    for el, val, pos in zip(ramp.color_ramp.elements,[dark,code],[.28,.6]):
        el.color, el.position = colour(val),pos
    for i, node in enumerate((coord,scale,noise,ramp)):
        node.location = (-1050+i*240,300)
    tree.links.new(coord.outputs['Generated'],scale.inputs[0])
    tree.links.new(scale.outputs[0],noise.inputs['Vector'])
    tree.links.new(noise.outputs[0],ramp.inputs[0])
    tree.links.new(ramp.outputs[0],tree.nodes['Principled BSDF'].inputs['Base Color'])


def join_prop(name):
    bpy.ops.object.select_all(action='DESELECT')
    parts = [o for o in group.objects if o.type=='MESH' and name in o.vertex_groups]
    for o in parts:
        o.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join()
    parts[0].name = 'Art_Prop_'+name.title()


lathe('Handle',[(-310,0,t,r,r) for t,r in [(550,4),(547,12),(540,17),(521,17),
      (484,13),(469,12),(466,10)]],'Walnut','brush')
lathe('Ferrule',[(-310,0,t,r,r) for t,r in [(474,12),(473,19),(466,20),
      (457,20),(455,17),(455,12)]],'Ivory','brush')
lathe('Bristles',[(-310,0,t,r,r*.79) for t,r in [(460,12),(455,20),(439,28),
      (419,26),(410,17),(406,10),(405,4)]],'Ivory','brush')
rings = []
for t,r,f,x in [(427,20,1,0),(434,26,1,0),(431,31,1,0),(411,30,.4,0),
                (404,23,0,1),(397,15,0,5),(390,8,0,8),(384,5,0,7),(382,2,0,3)]:
    rings.append([(-310+x+r*cos(a),.8*r*sin(a),t+f*(7*sin(5*a)+2*cos(3*a)))
                  for a in angles(40)])
loft('Dip',rings,'Orange','brush')
join_prop('brush')

# Continuous toroidal cage, from the thumb hole out around the edge and back.
outline = [(103,0),(103,30),(80,51),(57,55),(36,55),(17,53),(0,49),
           (-23,42),(-34,28),(-39,12),(-37,-6),(-25,-20),(-14,-24),
           (-13,-31),(-21,-47),(-14,-65),(6,-77),(32,-79),(56,-72),
           (79,-62),(93,-44),(100,-23)]
rings = []
for f,y in [(0,4),(0,-4),(.02,-8),(.09,-9),(.86,-9),(.98,-8),
            (1,-5),(1,5),(.98,8),(.86,9),(.09,9),(.02,8)]:
    row = []
    for x,t in outline:
        r = sqrt(x*x+t*t)
        k = f+(1-f)*15/r
        row.append((280+x*k,y,500+t*k))
    rings.append(row)
loft('Board',rings,'Pear','palette',closed=False,loop=True)
for x,t,r,mat in [(12,-46,17,'Vanilla'),(57,-47,19,'Peppermint'),
                  (74,-11,18,'Orange'),(51,19,18,'Berry')]:
    rings = []
    for d,w in [(6,.82),(10,1),(15,.88),(19,.52),(20,.18)]:
        row = []
        for a in angles(24):
            k = w*r*(1+.19*sin(3*a+x)+.06*cos(4*a))
            row.append((280+x+k*cos(a),-d,500+t+k*.91*sin(a)))
        rings.append(row)
    loft('Paint',rings,mat,'palette')
droplet('Paint',(309,-10,532),(4.5,4,4.5),'Berry','palette')
join_prop('palette')


skin = group.objects['Art_Body']
fit_digits(rig, skin)
pose = rig.pose.bones
# Leave Pec's continuous body editable under the costume.
covered = skin.vertex_groups.new(name='Under smock')
for v in skin.data.vertices:
    x,y,z = v.co*unit
    t = 796-z
    if 327 <= t < 512 and abs(x)<70 and (abs(x)>19 or t>392 or (y>0 and t>340)):
        covered.add([v.index],1,'REPLACE')
mask = skin.modifiers.new('Under smock','MASK')
mask.vertex_group = covered.name
mask.invert_vertex_group = True
mask.threshold = .5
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


def arms(s, side, working, sweep, lift):
    upper, lower, hand = [part+side for part in ('upper_arm','forearm','hand')]
    prop = 'palette' if s==1 else 'brush'
    if s == 1:
        offset = (-30,31,26)
        orient = Matrix(((1,0,0),(0,0,-1),(0,-1,0)))
    else:
        offset = (-7,35,-24)
        orient = Matrix(((0,0,-1),(0,-1,0),(-1,0,0)))
    if not working:
        a = rot('Y',-s*3*lift)
        b = a @ rot('X',-3*lift)
        c = b
    elif s == 1:
        a = aim(upper,(48,-46,-55))
        b = aim(lower,(39,-56,7+6*lift))
        c = rot('X',-32+3*lift) @ orient @ palm[side].inverted()
    else:
        a = aim(upper,(-47+28*sweep,-68,-29+22*lift))
        b = aim(lower,(49*sweep,-66,10+43*lift))
        c = rot('Y',-5+39*sweep) @ rot('X',5) @ rot('Z',2-6*sweep) @ orient @ palm[side].inverted()
        # Share pronation along the arm so the wrist cannot twist shut.
        a = a @ rot(pose[upper].bone.tail_local-pose[upper].bone.head_local,32)
        b = b @ rot(pose[lower].bone.tail_local-pose[lower].bone.head_local,75-30*sweep)
    turn(upper,a)
    turn(lower,a.inverted() @ b)
    turn(hand,b.inverted() @ c)
    # Close the right fingers towards the body. The thumb opposes the index.
    u = palm[side].col[0]
    grip = 1 if working else 0
    if s == -1:
        for digit, bend, curl in [('index',39,57), ('middle',34,58), ('little',14,54)]:
            turn(digit+side, rot(u,-bend*grip))
            turn(digit+'_tip'+side, rot(u,-curl*grip))
        move('thumb.R', palm[side] @ Vector((14,-1,-21))*grip)
        turn('thumb.R', rot(u,-126*grip))
        turn('thumb_tip.R', rot(u,92*grip))
    else:
        turn('thumb.L', rot(u,-72*grip))
        turn('thumb_tip.L', rot(u,-10*grip))
    # A constant offset in the hand's rest space keeps the tool in its grasp.
    turn(prop,palm[side] @ orient.inverted())
    delta = pose[hand].bone.head_local-pose[prop].bone.head_local
    move(prop,delta*unit+palm[side] @ Vector(offset))
    pose[prop].scale = (1,1,1) if working else (0,0,0)
    pose[prop].keyframe_insert('scale',frame=frame,group=prop)


scene.frame_start, scene.frame_end = 0,11
scene.render.fps, scene.render.fps_base = 12,1
for working, name in [(True,'Art_Working'),(False,'Art_Idle')]:
    action = data.actions.new(name)
    action.use_fake_user = True
    rig.animation_data.action = action
    for frame in range(13):
        t = tau*(frame%12)/12
        sweep = -cos(t) if working else 0
        lift = sin(t) if working else -cos(t)
        follow = sin(t-.84) if working else -cos(t-.84)
        turn('spine',rot('Z',8*sweep) @ rot('X',-4 if working else 2*lift))
        turn('chest',rot('Y',5*sweep) @ rot('X',2*lift))
        move('hips',(5*sweep,0,6*lift))
        for s, side in sides:
            move('thigh'+side,(-5*sweep,0,-6*lift))
            arms(s,side,working,sweep,lift)
            turn('ear_1'+side,rot('Y',s*(4*follow+2*lift)))
            turn('ear_2'+side,rot('X',6*follow))
            turn('ear_3'+side,rot('Y',s*6*follow))
            eye_bone = pose['pupil'+side]
            eye_bone['Blink'] = 0.0 if working else {6:.23,7:1.0,8:.34}.get(frame,0.0)
            eye_bone.keyframe_insert('["Blink"]',frame=frame,group=eye_bone.name)
            move('brow'+side,(0,0,1.8*lift))
        turn('head',rot('Z',-9+3*sweep if working else 2*follow) @ rot('Y',-4*lift))
        move('Gaze',(32*sweep,0,10*lift))
        turn('hair',rot('Y',4*follow) @ rot('X',2*follow))
        turn('beret',rot('Y',1.8*follow))
scene.frame_set(0)


# Keep the sprite view and both clips in the editable file.
bpy.ops.object.select_all(action='DESELECT')
bpy.context.view_layer.objects.active = rig
rig.select_set(True)
camera = scene.camera
unturn = Matrix.Rotation(-camera.rotation_euler.z,4,'Z')
for light in scene.objects:
    if light.type == 'LIGHT':
        light.matrix_world = unturn @ light.matrix_world
camera.rotation_euler = (radians(75),0,0)
# Both clips framed together by tools/art/blender/render.py.
camera.data.ortho_scale = 1.269878
camera.location = (-.013194, -9.525825, 3.086170)
scene.render.resolution_x = scene.render.resolution_y = 384
scene.render.resolution_percentage = 100
scene.render.use_stamp_filename = False
scene.render.filepath = '//renders/'
scene.render.image_settings.color_mode = 'RGBA'
scene.name = 'Art'
for area in bpy.context.screen.areas:
    if area.type == 'VIEW_3D':
        area.spaces.active.region_3d.view_perspective = 'CAMERA'
        area.spaces.active.overlay.show_overlays = False
        area.spaces.active.shading.color_type = 'MATERIAL'
bpy.context.preferences.filepaths.save_version = 0
bpy.context.preferences.filepaths.file_preview_type = 'NONE'
data.orphans_purge(do_recursive=True)
target = art / 'art.blend'
bpy.ops.wm.save_as_mainfile(filepath=str(target),compress=True)
sidecar(target,'jamgoblin','tools/art/make_art.py','Art, rigged painter with idle and working actions',
        sources=[pec,ROOT/'tools/art/blender/digits.py',art/'key.png',art/'turnaround.png',art/'props.png',Path(__file__)])
