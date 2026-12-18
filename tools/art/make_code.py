"""Build Code from the approved sheet and Pec's editable cage. Run in Blender 5.3."""
from math import atan2, cos, exp, pi, radians, sin, sqrt, tau
from pathlib import Path
import sys

import bmesh
import bpy
from mathutils import Color, Matrix, Vector

sys.path.insert(0, str(Path(__file__).parent))
from common import ROOT, sidecar
from blender.digits import fit_digits

studio = ROOT / 'art-src/studio/code'
pec = ROOT / 'art-src/brand/pec/3d/turnaround/pec.blend'
bpy.ops.wm.open_mainfile(filepath=str(pec))
scene = bpy.context.scene
data = bpy.data
group = data.collections['Pec']
group.name = 'Code'
rig = group.objects['Pec_Rig']
rig.name = rig.data.name = 'Code_Rig'
rig.animation_data.action = None
sides = [(1, '.L'), (-1, '.R')]
for p in rig.pose.bones:
    p.matrix_basis = Matrix.Identity(4)
    if 'Blink' in p:
        p['Blink'] = .36
for driver in rig.animation_data.drivers:
    driver.driver.expression = '-0.005*blink'
for obj in list(group.objects):
    if obj == rig:
        continue
    part = obj.name[4:]
    if part.startswith(('Head', 'Body', 'Eye_', 'Lids.', 'Brows', 'Tooth')):
        obj.name = obj.data.name = 'Code_' + part
        if obj.vertex_groups.get('no_outline'):
            obj.vertex_groups.remove(obj.vertex_groups['no_outline'])
    else:
        data.objects.remove(obj, do_unlink=True)

# Sheet pixels, relative to the centre line. Depth increases towards the back.
unit = 680


def point(x, depth, row):
    return Vector((x, depth, 801 - row)) / unit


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


tint('Mint', '51c7c7')
tint('Brow', '004444')
tint('Freckle', 'fa7294')
tint('Lining', 'eb94aa', 'Mint')
tint('Frames', '492e31', 'Mint')


def head(i, x, y, z):
    if i >= 598:
        return point(.434*x, .53*y+8, 259-(z-684)*.74)
    row = interp(z, [(553,325),(579,307),(603,296),(646,272),
                     (660,265),(685,260),(719,234),(798,181),(905,61)])
    if 429 <= i < 597:
        ring = (i-429)//24
        row = 287.8-(z-621)*.055-9*(x/70)**2
        if ring == 0:
            row += (row-285)*1.08
    width = interp(z, [(553,.29),(579,.38),(603,.416),(646,.454),
                       (698,.485),(765,.492),(905,.50)])
    depth = .456*y - 4
    if 429 <= i < 525:
        depth = .3*depth + .7*(-82+.012*x*x/2)
    if z > 798:
        f = (z-798)/107
        depth += 39*f
        width *= 1-.22*f
    if z < 610 and i < 429:
        depth -= min(8,(610-z)*.28)
    return point(width*x, depth, row)


def eye(x, y, z):
    s = 1 if x >= 0 else -1
    return point(s*(40+(abs(x)-83)*.54), .47*y-5, 234-(z-719)*.51)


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
        return point(s*(a+(x-cx)*radius),4+y*radius,t+9-(z-cz)*radius)
    if 344 <= i < 432 or 533 <= i < 621:
        return point(s*(125+(x-206)*.556), 4+y*.68, 502-(z-370)*.687)
    if i >= 432:
        return point(s*(42+(x-91)*.638+max(0,-y-10)*.20), y*.66-1, 801-z*.713)
    if 143 <= i <= 182 or 304 <= i < 344:
        row = interp(z, [(79,745),(105,698),(121,657),(136,621),(163,562)])
        return point(s*(41-(z-79)*.11+(x-(91-(z-79)*.13))*.316), (y+9)*.381-min(8,(z-79)*.21), row)
    row = interp(z, [(180,541),(205,522),(251,492),(308,457),(365,428),
                     (425,400),(477,377),(522,351),(545,339),(568,318),(628,280)])
    neck = interp(row,[(280,1),(318,1),(340,.698),(380,.72),(425,1)])
    return point(s*x*.367*neck, y*.357*neck, row)


for o in group.objects:
    if o == rig:
        continue
    for v in o.data.vertices:
        x, y, z = v.co*1000
        if o.name == 'Code_Body':
            v.co = body(v.index,x,y,z)
        elif o.name.startswith(('Code_Eye', 'Code_Lids')):
            v.co = eye(x,y,z)
        elif o.name == 'Code_Brows':
            v.co = point(x*.505, .46*y-9, 184-(z-800)*.395)
        elif o.name == 'Code_Tooth':
            v.co = point((x-36)*.61+8, .47*y-14, 290-(z-646)*.55)
        else:
            v.co = head(v.index,x,y,z)
    if o.data.shape_keys:
        for key in o.data.shape_keys.key_blocks:
            for v in key.data:
                v.co = eye(*(v.co*1000))
tooth = group.objects['Code_Tooth'].copy()
tooth.data = tooth.data.copy()
tooth.name = 'Code_Tooth.R'
group.objects.link(tooth)
for v in tooth.data.vertices:
    v.co.x -= 16/unit
group.objects['Code_Tooth'].name = 'Code_Tooth.L'

bpy.context.view_layer.objects.active = rig
rig.select_set(True)
bpy.ops.object.mode_set(mode='EDIT')
bones = rig.data.edit_bones
for b in list(bones):
    if b.name.startswith(('tie','ribbon','prop_','jam_','tongue','pocket')):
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
joint('Gaze',(0,-326,234),(0,-326,182))
joint('pompom',(0,38,103),(0,46,59),'head')
for s, side in sides:
    joint('socket'+side,(s*17,-28,234),(s*17,-28,219))
    for name in ('aim','pupil'):
        joint(name+side,(s*17,-28,234),(s*17,-76,234))
    joint('brow'+side,(s*22,-73,184),(s*60,-58,181))
    joint('smile'+side,(s*31,-64,278),(s*43,-81,278))
    joint('shoulder'+side,(s*13,0,359),(s*36,4,379))
    joint('upper_arm'+side,(s*36,4,379),(s*86,4,449))
    joint('forearm'+side,(s*86,4,449),(s*125,4,502))
    joint('hand'+side,(s*125,4,502),(s*161,4,556))
    joint('ear_1'+side,(s*70,15,230),(s*117,36,247))
    joint('ear_2'+side,(s*117,36,247),(s*143,59,284))
    joint('ear_3'+side,(s*143,59,284),(s*151,64,335))
    joint('thigh'+side,(s*31,0,520),(s*37,-6,657))
    joint('shin'+side,(s*37,-6,657),(s*41,0,745))
    joint('foot'+side,(s*41,0,745),(s*56,-82,778))
joint('laptop',(325,0,450),(325,0,368),'chest')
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
    mesh = data.meshes.new('Code_'+name)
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
# Set the small marks against the evaluated cheeks, including the nose bridge.
face = group.objects['Code_Head'].evaluated_get(bpy.context.evaluated_depsgraph_get())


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
            row.append((q.x,q.y,801-q.z))
        rings.append(row)
    loft(material,rings,material,'head')


for s, side in sides:
    mark(s*52,274,5.7,7.8,'Freckle')
    mark(s*64,272,5.7,7.8,'Freckle')

    # Cross sections from the inner lip to the rolled outer edge, then around the back.
    section = [(0,.13),(.03,-.45),(.08,-.55),(.16,-.21),(.31,-.04),
               (.53,.04),(.67,-.1),(.71,-.8),(.76,-1),(.91,-.77),
               (1,-.38),(1,.09),(.91,.53),(.71,.91),(.4,1),(.13,.66)]
    rings = []
    for x,t,X,T,y,d in [(62,252,65,215,26,19),(76,280,83,199,31,32),
                         (87,289,112,199,34,41),(111,298,140,214,42,42),
                         (132,307,160,243,52,36),(142,320,170,278,56,30),
                         (144,332,166,315,52,18),(145,337,158,333,48,10),
                         (150,337,153,336,44,4)]:
        rings.append([(s*(x+(X-x)*u),y+d*v-min(31,1.3*d)*u+7+13*exp(-((t-314)/16)**2),t+(T-t)*u) for u,v in section])

    def ears(v):
        f = abs(v.x)+.62*(801-v.z-220)
        if f < 128:
            return blend('head','ear_1'+side,(f-68)/39)
        if f < 183:
            return blend('ear_1'+side,'ear_2'+side,(f-128)/50)
        return blend('ear_2'+side,'ear_3'+side,(f-183)/30)

    ear = loft('Ear'+side,rings,'Mint',ears,sub=3)
    ear.data.materials.append(data.materials['Lining'])
    for p in ear.data.polygons[:16*(len(rings)-2)]:
        if 2 <= p.index%16 <= 6:
            p.material_index = 1

    rings = []
    for a in angles(40):
        rings.append([(s*(40+(33+1.9*cos(b))*cos(a)),-88+1.9*sin(b),
                       232+(34+1.9*cos(b))*sin(a)) for b in angles(8)])
    loft('Rim'+side,rings,'Frames','head',closed=False,loop=True)
    loft('Temple'+side,[[(s*(x+r*cos(a)),y,t+r*sin(a)) for a in angles(8)]
                        for x,y,t,r in [(72,-88,232,2),(76,-86,232,4),(81,-82,232,4),
                                        (83,-72,232,3),(85,-60,232,2.5),(85,12,233,2.5),
                                        (78,15,222,3),(74,18,209,3)]],'Frames','head')
loft('Bridge',[[(x,-89+2.2*cos(a),226+.05*x*x+2.2*sin(a)) for a in angles(8)]
               for x in (-9,-6,-3,0,3,6,9)],'Frames','head')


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
    bump.inputs['Distance'].default_value = .0037
    for i, node in enumerate((coord,scale,tex,bump)):
        node.location = (-1200+i*260,380)
    tree.links.new(coord.outputs['UV'],scale.inputs[0])
    tree.links.new(scale.outputs[0],tex.inputs[0])
    tree.links.new(tex.outputs['Color'],bump.inputs['Height'])
    normal = tree.nodes['Principled BSDF'].inputs['Normal']
    if normal.links:
        tree.links.new(normal.links[0].from_socket,bump.inputs['Normal'])
    tree.links.new(bump.outputs[0],normal)


knit('Cap','00645a',39,42)
knit('Turnup','00645a',49,24)
tint('Cream','f6dabd','Canvas')
# A tilted crown and a rolled band that drops below the ears at the nape.
for name, profile in [
    ('Cap',[(.2,56),(11,56),(23,61),(45,77),(68,95),(83,128),(88,157),
            (93,186),(95,211),(93,230),(84,244),(66,250),(42,246)]),
    ('Turnup',[(90,202),(98,204),(106,199),(109,188),(109,175),
               (107,163),(101,155),(96,154),(90,157),(87,163)])]:
    rings = []
    for r,t in profile:
        rings.append([(r*cos(a),23+(r-3)*sin(a)+.18*(190-t)+max(0,t-188)*max(0,-sin(a)),
                       t+.44*r*sin(a)+10*max(0,-sin(a))**4
                       -max(0,t-189)*max(0,-sin(a))**.45) for a in angles(72)])
    loft(name,rings,name,'head',closed=False,thickness=5)

droplet('Pom',(0,46,62),(42,42,40),'Cream','pompom')
for k,n in enumerate([1,7,11,12,10,6,1]):
    for a in angles(n):
        el = k*pi/6
        axis = Vector((cos(a+k)*sin(el),sin(a+k)*sin(el),cos(el)))
        u = Vector((-sin(a+k),cos(a+k),0))
        v = axis.cross(u)
        centre = Vector((0,46,62))+axis*(35+1.6*sin(a*7+k))
        loft('Tuft',[[centre+axis*(15*sin(b))+(u*cos(f)+v*sin(f))*15*cos(b)
                      for f in angles(10)] for b in (-1.25,-.6,0,.6,1.25)],'Cream','pompom')


for name, cols, rows in [('Cardigan',37,56), ('Sleeves',15,38), ('Cuffs',16,13),
                         ('Rib',41,11), ('Shawl',9,32), ('Pocket',5,17), ('Edge',10,40)]:
    knit(name,'513039',cols,rows)


def cloth(v):
    t = 801-v.z
    if t < 433:
        return blend('chest','spine',(t-377)/56)
    return blend('spine','hips',(t-514)/63)


rings = []
for t,w,d,dip in [(332,24,32,63),(345,34,36,55),(357,43,41,46),
                  (382,46,46,30),(410,49,51,14),(437,52,55,0),(461,57,59,0),
                  (489,63,65,0),(512,69,69,0),(536,76,75,0),(548,77,76,0),
                  (556,74,73,0),(562,69,69,0),(571,70,68,0)]:
    rings.append([(w*sin(a),d*cos(a),t+dip*exp(-abs(a-pi)*3.9))
                  for a in angles(64)])
loft('Cardigan',rings,'Cardigan',cloth,closed=False,thickness=5)
lathe('Hem',[(0,0,t,r,r-2) for t,r in [(565,67),(561,68),(560,72),(564,74),
      (580,74),(586,73),(587,68),(582,67)]],'Rib',cloth,48,closed=False,thickness=4)

for s, side in sides:
    def sleeve(v):
        along = (abs(v.x)-36)*.581+(422-v.z)*.814
        if along > 52:
            return blend('upper_arm'+side,'forearm'+side,(along-52)/68)
        return blend('chest','upper_arm'+side,(along+19)/49)

    for name,profile,mat,weights in [
        ('Sleeve',[(-19,9),(-14,18),(-4,21),(11,22),(35,22),(55,23),
                   (75,25),(94,30),(110,32),(118,30),(126,25),(131,23)],'Sleeves',sleeve),
        ('Cuff',[(118,22),(114,26),(115,30),(121,32),(136,32),
                 (143,31),(143,27),(139,26),(135,25)],'Cuffs','forearm'+side)]:
        rings = [[(s*(36+.581*l+.814*r*cos(a)),4+r*sin(a),
                  379+.814*l-.581*r*cos(a)) for a in angles(28)] for l,r in profile]
        loft(name+side,rings,mat,weights,closed=False,thickness=4)


    pocket = []
    for t,w,d in [(506,23,7),(499,23,7),(498,23,11),(504,24,14),(510,24,13),
                  (512,24,10),(522,24,11),(540,22,10),(549,17,8),(550,6,6)]:
        row = []
        for i in range(-10,11):
            a = .658+i*.035*w/23
            r = 65+.202*(t-489)+d*(1-(i/10)**8)
            row.append((s*r*sin(a),-r*cos(a),t-2*(i/10)**2))
        pocket.append(row)
    loft('Pocket'+side,pocket,'Pocket',cloth,closed=False,wrap=False,thickness=5)

# The rolled collar crosses over the button band.
rings = []
path = [(-4,-50,406),(-15,-43,391),(-25,-35,374),(-33,-23,357),
        (-33,-6,350),(-28,14,344),(-19,25,342),(0,31,340),
        (19,25,342),(28,14,344),(33,-6,350),(33,-23,357),
        (25,-35,374),(15,-47,391),(2,-55,410),(-6,-56,420)]
for i,p in enumerate(path):
    tangent = (Vector(path[min(i+1,len(path)-1)])-Vector(path[max(0,i-1)])).normalized()
    normal = Vector((p[0],p[1],0))
    u = tangent.cross(normal).normalized()
    v = tangent.cross(u)
    rings.append([Vector(p)+u*(17*cos(a))+v*(10*sin(a)) for a in angles(16)])
loft('Collar',rings,'Shawl','chest',closed=False,thickness=5)

lathe('Band',[(0,-d,t,17,8) for t,d in [(402,47),(410,52),(425,54),
      (450,58),(475,63),(500,68),(530,76),(555,78),(580,76),(588,72)]],
      'Edge',cloth,closed=False,thickness=4)
tint('Button','c68753','Mint')
tint('Hole','39211e','Nostril')
for t,y in [(427,-64),(476,-73),(529,-85)]:
    loft('Button',[[(12*r*cos(a),y+d,t+12*r*sin(a)) for a in angles(16)]
                   for r,d in [(.6,3),(.95,3),(1,0),(1,-4),(.85,-6),(.6,-6),(.5,-5)]],
         'Button',cloth)
    for x in (-2.9,2.9):
        for h in (-2.9,2.9):
            droplet('Hole',(x,y-5.3,t+h),(1.7,.64,1.7),'Hole',cloth)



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


def heart(centre, spacing, bone, basis, material):
    for j,line in enumerate(['0100010','1111111','1111111','0111110','0011100','0001000']):
        for i,cell in enumerate(line):
            if cell == '1':
                p = basis @ Vector((i-3,2-j,0))*spacing
                block('Jam',(centre[0]+p.x,centre[1]+p.y,centre[2]-p.z),
                      (spacing*1.08,spacing*1.08,spacing),spacing*.28,material,bone,basis)


heart((32,-50,415),3.7,cloth,Matrix.Rotation(.54,3,'Z') @ Matrix.Rotation(pi/2,3,'X'),'Berry')

skin = group.objects['Code_Body']
fit_digits(rig, skin)
pose = rig.pose.bones
# Leave Pec's continuous body editable under the costume.
covered = skin.vertex_groups.new(name='Under cardigan')
for v in skin.data.vertices:
    x,y,z = v.co*unit
    t = 801-z
    if (70 <= v.index < 126 or 232 <= v.index < 288 or
            (340 <= t < 560 and abs(x)<92 and (abs(x)>14 or t>391 or y>0))):
        covered.add([v.index],1,'REPLACE')
mask = skin.modifiers.new('Under cardigan','MASK')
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
def join_prop(name):
    bpy.ops.object.select_all(action='DESELECT')
    parts = [o for o in group.objects if o.type=='MESH' and name in o.vertex_groups]
    for o in parts:
        o.select_set(True)
    bpy.context.view_layer.objects.active = parts[0]
    bpy.ops.object.join()
    parts[0].name = 'Code_Prop_'+name.title()


tint('Case','633e47','Mint')
tint('Key','ffdfb2','Ivory')
display = tint('Display','008c81','Mint')
screen = display.node_tree.nodes['Principled BSDF']
screen.inputs['Emission Color'].default_value = colour('00e2cd')
screen.inputs['Emission Strength'].default_value = .46
block('Base',(325,0,450),(132,89,18),13,'Case','laptop')
block('Catch',(325,45,450),(28,6,9),3,'Case','laptop')
for x in (-42,42):
    block('Hinge',(325+x,-40,441),(19,13,13),5,'Case','laptop')
for y in (-21,1,23):
    for x in (-44,-22,0,22,44):
        if y == 23 and abs(x) == 22:
            continue
        w = 64 if y == 23 and x == 0 else 20
        block('Key',(325+x,y,439),(w,19,7),5,'Key','laptop')
lid = rot('X',100)
block('Lid',(325,-48,401),(135,91,16),15,'Case','laptop',lid)
block('Display',(325,-40,402.5),(110,69,4),9,'Display','laptop',lid)
tint('Sticker','9f325a','Mint')
heart((364,-61,385),4.4,'laptop',lid,'Sticker')
join_prop('laptop')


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


def typing(t):
    across = cos(t)
    lift = sin(2*t)**2
    # Character left, palm up under the deck.
    support = rot('Z',-12) @ rot('X',-18) @ Matrix.Diagonal((-1,-1,-1))
    reach('.L',(71,-94,478),(.82,0,-1),support @ palm['.L'].inverted())
    # Character right, palm down. Alternate the index and middle fingers.
    wrist = (-24+10*across,-132+4*across,389.5+3*cos(2*t)-23*lift+max(0,-across))
    down = rot('Z',-109) @ rot('X',-5+11*lift)
    reach('.R',wrist,(-1,0,-.45),down @ palm['.R'].inverted())
    for name,bend in [('index',30+13*cos(2*t)),('middle',22-10*cos(2*t)),
                      ('little',-9),('thumb',-9)]:
        turn(name+'.R',rot(palm['.R'].col[0],-bend))
        turn(name+'_tip.R',rot(palm['.R'].col[0],-bend*.65))


scene.frame_start, scene.frame_end = 0,11
scene.render.fps, scene.render.fps_base = 12,1
for working, name in [(True,'Code_Working'),(False,'Code_Blink'),(False,'Code_Idle')]:
    action = data.actions.new(name)
    action.use_fake_user = True
    rig.animation_data.action = action
    for frame in range(13):
        t = tau*(frame%12)/12
        lift = -cos(t)
        follow = -cos(t-.84)
        turn('spine',rot('Z',4*sin(t) if working else 0) @ rot('X',3 if working else 2*lift))
        turn('chest',rot('X',2*lift))
        move('hips',(0,0,6*lift))
        for s, side in sides:
            move('thigh'+side,(0,0,-6*lift))
            if not working:
                sway = -cos(t-.8+.2*s)
                across, along = palm[side].col[0], palm[side].col[1]
                upper = rot('Y',s*(7-2*sway)) @ rot('X',9)
                lower = upper @ rot(across,-s*(22+4*sway)) @ rot(along,-s*28)
                hand = rot('Y',s*(13+2*follow)) @ lower @ rot(along,-s*23)
                turn('upper_arm'+side,upper)
                turn('forearm'+side,upper.inverted() @ lower)
                turn('hand'+side,lower.inverted() @ hand)
            turn('ear_1'+side,rot('Y',s*(4*follow+2*lift)))
            turn('ear_2'+side,rot('X',6*follow))
            turn('ear_3'+side,rot('Y',s*6*follow))
            eye_bone = pose['pupil'+side]
            eye_bone['Blink'] = 1.0 if name == 'Code_Blink' and frame == 7 else .36
            eye_bone.keyframe_insert('["Blink"]',frame=frame,group=eye_bone.name)
            move('brow'+side,(0,0,1.8*lift))
        if working:
            typing(t)
        else:
            for bone in ('thumb','middle','index','little'):
                for suffix in ('.R','_tip.R'):
                    turn(bone+suffix,rot(palm['.R'].col[0],-10))
        turn('laptop',rot('Z',59))
        move('laptop',(-275,-157,18))
        pose['laptop'].scale = (1,1,1) if working else (0,0,0)
        pose['laptop'].keyframe_insert('scale',frame=frame,group='laptop')
        turn('head',rot('Z',19+3*lift if working else 2*follow) @
             rot('X',11+3*sin(2*t) if working else 0) @ rot('Y',-3*lift))
        move('Gaze',(12+13*sin(t),0,-66) if working else (0,0,10*lift))
        turn('pompom',rot('Y',9*follow) @ rot('X',5*follow))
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
# Shared sprite scale and ground line in tools/art/blender/render.py.
camera.data.ortho_scale = 1.4
camera.location = camera.rotation_euler.to_matrix() @ Vector((0,.56,10))
scene.render.resolution_x = scene.render.resolution_y = 384
scene.render.resolution_percentage = 100
scene.render.use_stamp_filename = False
scene.render.filepath = '//renders/'
scene.render.image_settings.color_mode = 'RGBA'
scene.name = 'Code'
for area in bpy.context.screen.areas:
    if area.type == 'VIEW_3D':
        area.spaces.active.region_3d.view_perspective = 'CAMERA'
        area.spaces.active.overlay.show_overlays = False
        area.spaces.active.shading.color_type = 'MATERIAL'
bpy.context.preferences.filepaths.save_version = 0
bpy.context.preferences.filepaths.file_preview_type = 'NONE'
data.orphans_purge(do_recursive=True)
target = studio / 'code.blend'
bpy.ops.wm.save_as_mainfile(filepath=str(target),compress=True)
sidecar(target,'jamgoblin','tools/art/make_code.py','Code, rigged programmer with idle, blink and working actions',
        sources=[pec,ROOT/'tools/art/blender/digits.py',studio/'key.png',studio/'turnaround.png',studio/'props.png',Path(__file__)])
