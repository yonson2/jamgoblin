"""Build Audio from the approved sheet and Pec's editable cage. Run in Blender 5.3."""
from math import atan2, cos, exp, pi, radians, sin, sqrt, tau
from pathlib import Path
import sys

import bmesh
import bpy
from mathutils import Color, Matrix, Vector

sys.path.insert(0, str(Path(__file__).parent))
from common import ROOT, sidecar
from blender.digits import fit_digits

studio = ROOT / 'art-src/studio/audio'
pec = ROOT / 'art-src/brand/pec/3d/turnaround/pec.blend'
bpy.ops.wm.open_mainfile(filepath=str(pec))
scene = bpy.context.scene
data = bpy.data
group = data.collections['Pec']
group.name = 'Audio'
rig = group.objects['Pec_Rig']
rig.name = rig.data.name = 'Audio_Rig'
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
    if part.startswith(('Head', 'Body', 'Eye_', 'Lids.', 'Brows', 'Tongue')):
        obj.name = obj.data.name = 'Audio_' + part
        if obj.vertex_groups.get('no_outline'):
            obj.vertex_groups.remove(obj.vertex_groups['no_outline'])
    else:
        data.objects.remove(obj, do_unlink=True)

# Sheet pixels, relative to the centre line. Depth increases towards the back.
unit = 680


def point(x, depth, row):
    return Vector((x, depth, 717 - row)) / unit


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



tint('Mint', '09a87e')
tint('Brow', '004137')
tint('Freckle', 'ff747c')
tint('Locks', '005c47', 'Mint')
tint('Inside', '118668', 'Mint')
tint('Pine', '004735', 'Mint')
tint('Cream', 'ffdcad', 'Canvas')


def head(i, x, y, z):
    if i >= 598:
        tip = max(0,(-y-170)/33)
        return point(x*(.96+.48*tip),.58*y-5-6*tip**4,299-1.04*(z-685)-4*tip)
    row = interp(z,[(553,389),(562,385),(579,373),(594,355),(606,350),(647,328),
                    (658,318),(690,301),(719,280),(800,233),(905,161)])
    w = interp(z,[(553,.50),(579,.69),(603,.734),(625,.69),(646,.665),
                  (670,.649),(695,.614),(739,.586),(815,.599),(905,.63)])
    if 429 <= i < 597:
        w = .696
    depth = y*.563-4
    if y < 0:
        depth -= 13*exp(-((abs(x)-117)/55)**2-((z-634)/41)**2)
    if z < 590:
        depth -= (590-z)*.34
    return point(x*w,depth,row)


def eye(x, y, z):
    s = 1 if x >= 0 else -1
    return point(s*(47+(abs(x)-83)*.57), .578*y-4, 280-(z-719)*.56)


def body(i, x, y, z):
    s = 1 if x >= 0 else -1
    x = abs(x)
    if 70 <= i < 142 or 232 <= i < 304:
        k = (i-70 if i < 142 else i-232)//8
        cx, cz = [(97,491),(110,478),(122,464),(138,446),(148,435),
                  (157,425),(179,401),(197,381),(206,370)][k]
        l = [0,12,24,44,55,67,90,107,119][k]
        return point(s*(70+.68*l+(x-cx)*.44),y*.48,432+.733*l-(z-cz)*.44)
    if 344 <= i < 432 or 533 <= i < 621:
        return point(s*(151+(x-206)*.614),y*.68,519-(z-370)*.705)
    if i == 142:
        return point(0,-2,622)
    if i >= 432:
        return point(s*(60+(x-91)*.694+max(0,-y-10)*.10),y*.705+5,
                     717-z*.685+1.4*min(1,max(0,(-y-88)/22)))
    if 143 <= i <= 182 or 304 <= i < 344:
        row = interp(z,[(79,664),(107,646),(121,633),(136,617),(163,594)])
        return point(s*(54+(x-(91-.13*(z-79)))*.716),y*.746+4,row)
    row = interp(z,[(180,616),(205,599),(251,561),(308,521),(365,493),
                    (425,459),(477,432),(522,414),(545,400),(568,379),(628,346)])
    width = interp(z,[(180,.729),(251,.653),(425,.562),(522,.562),(628,.799)])
    return point(s*x*width,y*width*interp(row,[(375,.91),(414,.68),(432,.59),(464,.80),(495,.91)]),row)


for o in group.objects:
    if o == rig:
        continue
    for v in o.data.vertices:
        x, y, z = v.co*1000
        if o.name == 'Audio_Body':
            v.co = body(v.index,x,y,z)
        elif o.name.startswith(('Audio_Eye', 'Audio_Lids')):
            v.co = eye(x,y,z)
        elif o.name == 'Audio_Brows':
            v.co = point(x*.59, .58*y-8, 234-(z-800)*.51)
        elif o.name == 'Audio_Tongue':
            v.co = point(.495*x,.55*y-9,351-(z-607)*.628)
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


joint('hips',(0,0,578),(0,0,526))
joint('spine',(0,0,526),(0,0,473))
joint('chest',(0,0,473),(0,0,420))
joint('neck',(0,0,420),(0,0,367))
joint('head',(0,0,367),(0,4,198))
joint('jaw',(0,-20,316),(0,-93,352))
joint('tongue',(0,-62,353),(0,-90,348))
joint('Gaze',(0,-336,280),(0,-336,235))
joint('fringe',(0,-55,190),(0,-91,245),'head')
joint('crest',(0,0,180),(-12,1,122),'head')
joint('nape',(0,66,201),(0,97,320),'head')
joint('headband',(0,64,390),(0,63,420),'chest')
for s, side in sides:
    joint('cup'+side,(s*52,-81,425),(s*67,-115,425),'headband')
    joint('socket'+side,(s*19,-34,280),(s*19,-34,266))
    for name in ('aim','pupil'):
        joint(name+side,(s*19,-34,280),(s*16,-85,280))
    joint('brow'+side,(s*27,-84,232),(s*66,-60,233))
    joint('smile'+side,(s*45,-75,319),(s*54,-81,319))
    joint('shoulder'+side,(s*23,0,420),(s*70,0,432))
    joint('upper_arm'+side,(s*70,0,432),(s*116,0,481))
    joint('forearm'+side,(s*116,0,481),(s*151,0,519))
    joint('hand'+side,(s*151,0,519),(s*186,0,573))
    joint('ear_1'+side,(s*87,-23,239),(s*129,-6,263))
    joint('ear_2'+side,(s*129,-6,263),(s*153,5,306))
    joint('ear_3'+side,(s*153,5,306),(s*159,4,353))
    joint('thigh'+side,(s*54,0,584),(s*54,-6,634))
    joint('shin'+side,(s*54,-6,634),(s*56,0,664))
    bones['foot'+side].use_connect = False
    joint('foot'+side,(s*56,0,664),(s*65,-76,699))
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
    mesh = data.meshes.new('Audio_'+name)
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
face = group.objects['Audio_Head'].evaluated_get(bpy.context.evaluated_depsgraph_get())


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
            row.append((q.x,q.y,717-q.z))
        rings.append(row)
    loft(material,rings,material,'head')


for s, side in sides:
    mark(s*74,312,6.6,5.9,'Freckle')
    mark(s*88,308,7.4,6.1,'Freckle')

    section = [(0,.1),(.025,-.09),(.11,-.14),(.32,.08),(.54,-.22),(.64,-.81),
               (.78,-1),(.93,-.9),(1,-.57),(1,.02),(.9,.56),(.7,.88),
               (.44,1),(.24,.89),(.07,.6),(.01,.36)]
    rings = []
    for x,t,X,T,y,d in [(79,261,82,233,-22,14),(92,307,98,221,-16,28),
                         (110,322,125,236,-5,37),(127,334,152,255,4,40),
                         (139,348,177,291,10,41),(145,359,186,327,4,36),
                         (151,361,174,355,-3,20),(155,360,164,361,-9,9)]:
        rings.append([(s*(x+(X-x)*u),y+d*(v-.31*u),t+(T-t)*u) for u,v in section])

    def ear_weights(v):
        f = abs(v.x)+.55*(717-v.z-233)
        if f < 144:
            return blend('head','ear_1'+side,(f-85)/44)
        if f < 191:
            return blend('ear_1'+side,'ear_2'+side,(f-145)/46)
        return blend('ear_2'+side,'ear_3'+side,(f-191)/31)

    ear = loft('Ear'+side,rings,'Mint',ear_weights,sub=3)
    ear.data.materials.append(data.materials['Inside'])
    for p in ear.data.polygons[:16*(len(rings)-2)]:
        if 1 <= p.index%16 <= 4:
            p.material_index = 1


    lathe('Fang'+side,[(s*x,y,t,r,r*.91) for x,y,t,r in
          [(27,-78,350,5),(27,-82,346,8),(27,-84,341,8),
           (28,-84,334,5),(28,-84,330,2)]],'Ivory','jaw',12)


# Sweep oval sections along each lock. The tip follows its own hair control.
def strand(path, normal, control, depth=.73):
    pts = [Vector(v[:3]) for v in path]
    rings = []
    for i, p in enumerate(pts):
        tangent = (pts[min(i+1,len(pts)-1)]-pts[max(i-1,0)]).normalized()
        u = tangent.cross(normal).normalized()
        v = u.cross(tangent)
        rings.append([p+path[i][3]*(u*cos(a)+v*(depth*sin(a)+.045*sin(5*a)))
                      for a in angles(16)])
    loft('Lock',rings,'Locks',control)


# Three tiers of curls fan out around the nape.
for k in range(-4,5):
    a = k*.343
    normal = Vector((sin(a),cos(a),0))

    def curl(radius,sweep,t,w):
        return (radius*sin(a)+sweep*cos(a),radius*.86*cos(a)-sweep*sin(a)+11,t,w)

    offset = 1 if k%2 else -1
    end = 369-22*sin(a)**2+5*cos(5*a)
    strand([curl(64,0,212,19),curl(87,0,246,33),curl(99,-7,287,36),
            curl(99,1,end-38,32),curl(89,9*offset,end-14,18),
            curl(77,14*offset,end,2)],normal,'nape')
    if k%2 == 0:
        strand([curl(65,0,171,24),curl(102,6,197,35),curl(122,19,239,38),
                curl(120,12,271,33),curl(115,-2,299,19),
                curl(113,0,325-9*sin(a)**2,1.8)],normal,'nape')

front = Vector((0,-1,0))
for s, side in sides:
    n = Vector((s,-.26,0))
    strand([(65*s,2,171,18),(92*s,-8,179,25),(112*s,-24,208,23),
            (119*s,5,220,17),(133*s,12,227,14),(152*s,23,213,2)],front,'crest')
    strand([(52*s,-8,170,14),(78*s,-18,172,26),(101*s,-36,195,26),
            (111*s,-41,216,21),(116*s,-45,241,2)],front,'crest')
    strand([(43*s,31,158,17),(76*s,55,167,29),(98*s,76,197,27),
            (107*s,91,225,17),(111*s,89,253,1.5)],n,'nape')
    strand([(8*s,21,152,24),(39*s,58,162,28),(69*s,99,195,33),
            (76*s,115,230,25),(69*s,123,254,15),(61*s,126,264,1.6)],
           Vector((s*.43,1,0)),'crest')

strand([(0,55,158,26),(-10,88,163,32),(-19,113,190,30),
        (-21,125,214,21),(-12,131,242,1.5)],front,'crest')
strand([(12,-13,181,30),(19,-16,155,33),(12,-29,137,28),(-6,-50,121,22),
        (-20,-63,114,14),(-32,-75,121,2)],front,'crest')
strand([(19,-7,180,17),(44,1,166,19),(57,11,151,14),(57,12,137,9),
        (48,13,130,1.5)],front,'crest')
strand([(-5,-19,171,27),(-36,-21,150,22),(-66,-22,168,24),
        (-90,-21,160,20),(-96,-12,136,2)],front,'crest')
strand([(31,-30,195,13),(58,-44,172,23),(87,-44,170,20),
        (106,-42,175,14),(118,-35,189,2)],front,'crest')
strand([(-72,0,184,16),(-94,-6,190,16),(-117,-11,185,17),
        (-130,-9,176,2)],front,'crest')

# Forelocks frame the brows and leave both eyes clear for the blink.
for s, side in sides:
    strand([(4*s,-46,178,15),(40*s,-68,187,26),(64*s,-68,197,20),
            (73*s,-63,211,15),(78*s,-52,234,2)],front,'fringe')
    strand([(52*s,-51,188,12),(74*s,-58,191,21),(95*s,-53,216,17),
            (108*s,-48,242,1.8)],front,'fringe')
strand([(-4,-39,183,17),(-18,-69,163,23),(-52,-75,168,21),
        (-65,-74,177,12),(-72,-66,194,2)],front,'crest')
strand([(17,-51,181,13),(-4,-72,181,22),(-21,-85,197,19),
        (-23,-92,217,14),(-18,-98,235,2)],front,'fringe')
strand([(44,-56,189,13),(30,-85,181,26),(9,-99,195,26),
        (-1,-103,222,21),(6,-105,241,13),(20,-103,251,2)],front,'fringe')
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


for name,cols,rows in [('Fleece',52,48),('Rib',52,12),('Sleeves',17,23),('Cuffs',16,15),
                       ('Pouch',14,14),('Hood',44,28),('Trim',6,16)]:
    knit(name,'c3792e',cols,rows)


def cloth(v):
    row = 717-v.z
    if row < 509:
        return blend('chest','spine',(row-452)/57)
    return blend('spine','hips',(row-509)/73)


# The pouch and embroidery follow the same cross sections as the belly.
profile = [(397,51,43),(407,63,51),(423,70,58),(447,78,65),(465,84,70),
           (485,94,77),(503,103,84),(523,111,92),(544,118,98),(559,115,98),
           (570,109,91),(582,100,86)]
rings = []
for t,w,d in profile:
    rings.append([(w*sin(a),d*cos(a)-6,t+max(0,437-t)*max(0,-cos(a))**9)
                   for a in angles(64)])
loft('Hoodie',rings,'Fleece',cloth,closed=False,thickness=5)
lathe('Hem',[(0,-5,t,r,d) for t,r,d in [(574,98,84),(570,105,87),(570,112,92),
      (578,116,94),(594,115,93),(602,110,91),(605,102,87),(602,99,83)]],
      'Rib',cloth,52,closed=False,thickness=5)

# The upper roll frames the neck. The outer fold hangs over the back.
rings = []
for r,h,drop in [(65,414,16),(62,398,9),(72,391,6),(90,398,14),
                 (101,407,20),(111,414,31),(117,428,52),(109,441,52),
                 (98,447,42),(79,441,21),(68,432,13)]:
    row = []
    for a in angles(56):
        back = max(0,cos(a))
        dip = max(0,-cos(a))
        row.append((r*sin(a),r*cos(a)*(.79-.21*dip),h+back**3*drop+dip**4*(437-h)*.75))
    rings.append(row)
loft('Hood',rings,'Hood','chest',closed=False,thickness=6)

for s, side in sides:
    def sleeve(v):
        along = (abs(v.x)-70)*.68+(285-v.z)*.733
        if along > 36:
            return blend('upper_arm'+side,'forearm'+side,(along-36)/59)
        return blend('chest','upper_arm'+side,(along+19)/46)

    for name,radii,mat,weights in [
        ('Sleeve',[(-12,10),(-5,18),(7,25),(20,30),(38,29),(60,30),
                   (75,33),(87,31),(93,28),(100,25)],'Sleeves',sleeve),
        ('Cuff',[(78,28),(74,32),(78,36),(84,37),(87,33),(92,35),(102,35),
                 (105,33),(106,29),(104,27),(99,26)],'Cuffs','forearm'+side)]:
        rings = [[(s*(70+.68*l+.733*r*cos(a)),r*sin(a),432+.733*l-.68*r*cos(a))
                  for a in angles(32)] for l,r in radii]
        loft(name+side,rings,mat,weights,closed=False,thickness=5)


def belly(x,t):
    w = interp(t,[(t,w) for t,w,d in profile])
    d = interp(t,[(t,d) for t,w,d in profile])
    return -6-d*sqrt(1-(x/w)**2)


rings = []
for t,w,b in [(516,45,2),(519,46,6),(531,50,8),(546,62,11),(555,78,12),
              (562,81,12),(573,79,10),(577,74,7),(578,71,1)]:
    row = []
    for k in range(-12,13):
        x = w*k/12
        row.append((x,belly(x,t)-b,t))
    rings.append(row)
loft('Pocket',rings,'Pouch',cloth,closed=False,wrap=False,thickness=4)


def cord(name,path,radius,mat,bone):
    pts = [Vector(v) for v in path]
    rings = []
    for i,p in enumerate(pts):
        tangent = (pts[min(i+1,len(pts)-1)]-pts[max(i-1,0)]).normalized()
        u = tangent.cross(front).normalized()
        v = tangent.cross(u)
        rings.append([p+radius*(u*cos(a)+v*sin(a)) for a in angles(10)])
    loft(name,rings,mat,bone)


cord('Seam',[(x,belly(x,520)-6,519) for x in range(-45,46,9)],5,'Trim',cloth)
for s, side in sides:
    cord('Welting'+side,[(s*x,belly(x,t)-d,t) for x,t,d in
         [(44,517,5),(46,523,6),(51,535,9),(60,546,11),(75,555,12),
          (79,559,12),(78,566,11),(74,575,8)]],7,'Trim',cloth)
    cord('Drawstring'+side,[(s*x,y,t) for x,y,t in [(41,-69,427),(46,-71,446),
         (50,-76,456),(54,-78,472),(58,-81,488)]],5,'Cream',cloth)
    droplet('Knot',(s*58,-81,489),(11,9,7.5),'Cream',cloth)
    for k in range(-2,3):
        cord('Tassel',[(s*58+k*2,-81,492),(s*58+k*4,-83,501),
             (s*58+k*4.5,-85,511-abs(k))],3.7,'Cream',cloth)

wave = [(-51,484),(-36,484),(-30,474),(-26,474),(-21,490),(-18,488),
        (-13,465),(-10,465),(-5,498),(-2,500),(4,457),(7,456),(12,493),
        (16,491),(21,471),(25,477),(29,485),(34,475),(40,483),(51,483)]
cord('Wave',[(x,belly(x,t)-4.5,t) for x,t in wave],2.65,'Cream',cloth)


# The headphones stay on the costume in all three actions.
rings = []
for k in range(-24,25):
    a = k*2.52/24
    rings.append([((100+dr)*sin(a),(75+dr)*cos(a),386+29*(k/24)**4+dt)
                  for dr,dt in [(-6,-13),(-4,-16),(4,-16),(6,-13),
                                (6,13),(4,16),(-4,16),(-6,13)]])
loft('Band',rings,'Pine','headband')
for s, side in sides:
    for name,profile_cup,mat in [
        ('Pad',[(-19,18),(-19,29),(-15,36),(-8,41),(5,41),(12,37),
                (15,32),(15,19)],'Cream'),
        ('Cup',[(7,23),(9,33),(15,35),(30,35),(36,32),(37,27),(37,19)],'Pine')]:
        rings = [[(s*(53+.506*d+.862*r*cos(a)),-88-.862*d+.506*r*cos(a),
                  425+r*sin(a)) for a in angles(24)] for d,r in profile_cup]
        loft(name+side,rings,mat,'cup'+side)

skin = group.objects['Audio_Body']
fit_digits(rig, skin)
pose = rig.pose.bones
# Leave Pec's continuous body editable under the costume.
covered = skin.vertex_groups.new(name='Under hoodie')
for v in skin.data.vertices:
    x,y,z = v.co*unit
    t = 717-z
    if (70 <= v.index < 126 or 232 <= v.index < 288 or
            (397 <= t < 570 and abs(x)<92 and (abs(x)>31 or t>446 or y>0))):
        covered.add([v.index],1,'REPLACE')
mask = skin.modifiers.new('Under hoodie','MASK')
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


def tap_cup(lift):
    # The palm faces the outside of the right earcup. Lift the fingers on the offbeat.
    wrist = (-140-14*lift,-87+22*lift,451+16*lift)
    normal = Vector((-.506,-.862,0)).normalized()
    along = Vector((.862,-.506,.43)).normalized()
    across = along.cross(normal)
    hand = Matrix((across,along,normal)).transposed()
    reach('.R',wrist,(-1,.05,-.9),rot('Z',-17-35*lift) @ hand @ palm['.R'].inverted())


def tap_foot(lift):
    turn_by = rot('X',-19*lift)
    heel = Vector((59,32,0))
    pivot = pose['foot.L'].bone.head_local*unit
    offset = turn_by @ (pivot-heel)-(pivot-heel)
    # The rounded heel rolls to a new contact point as the toes rise.
    offset.z += 2.75*lift**2
    move('foot.L',offset)
    turn('foot.L',turn_by)


scene.frame_start, scene.frame_end = 0,11
scene.render.fps, scene.render.fps_base = 12,1
for working, name in [(True,'Audio_Working'),(False,'Audio_Blink'),(False,'Audio_Idle')]:
    action = data.actions.new(name)
    action.use_fake_user = True
    rig.animation_data.action = action
    for frame in range(13):
        t = tau*(frame%12)/12
        pulse = 2*t if working else t
        lift = -cos(pulse)
        follow = -cos(pulse-.84)
        bounce = lift*(7 if working else 4)
        turn('spine',rot('Z',8*sin(t) if working else 0) @ rot('X',-2*lift))
        turn('chest',rot('Y',4*cos(t) if working else 0))
        move('hips',(0,0,bounce))
        for s, side in sides:
            move('thigh'+side,(0,0,-bounce))
            if not working or s == 1:
                sway = -cos(pulse-.8+.2*s)
                across, along = palm[side].col[0], palm[side].col[1]
                upper = rot('Y',s*(2-3*sway)) @ rot('X',9)
                lower = upper @ rot(across,-s*(18+6*sway)) @ rot(along,-s*28)
                hand = rot('Y',s*(11+3*follow)) @ lower @ rot(along,-s*23)
                turn('upper_arm'+side,upper)
                turn('forearm'+side,upper.inverted() @ lower)
                turn('hand'+side,lower.inverted() @ hand)
            turn('ear_1'+side,rot('Y',s*(4*follow+2*lift)))
            turn('ear_2'+side,rot('X',6*follow))
            turn('ear_3'+side,rot('Y',s*6*follow))
            eye_bone = pose['pupil'+side]
            eye_bone['Blink'] = 1.0 if name == 'Audio_Blink' and frame == 7 else 0.0
            eye_bone.keyframe_insert('["Blink"]',frame=frame,group=eye_bone.name)
            move('brow'+side,(0,0,1.8*lift))
        offbeat = (1+lift)/2 if working else 0
        if working:
            tap_cup(offbeat)
        tap_foot(offbeat)
        for digit in ('thumb','index','middle','little'):
            for suffix in ('.R','_tip.R'):
                bend = -9 if not working else -5*offbeat
                if working and digit in ('index','middle') and suffix == '.R':
                    bend -= 22*(1-offbeat)
                turn(digit+suffix,rot(palm['.R'].col[0],bend))
        turn('head',rot('X',-4-10*lift if working else lift) @
             rot('Z',-6*sin(t) if working else 2*follow) @ rot('Y',-3*lift))
        move('Gaze',(20*sin(t) if working else 0,0,6*lift))
        turn('crest',rot('Y',5*follow) @ rot('X',5*follow))
        turn('fringe',rot('X',3*follow))
        turn('nape',rot('X',-3*follow))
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
scene.name = 'Audio'
for area in bpy.context.screen.areas:
    if area.type == 'VIEW_3D':
        area.spaces.active.region_3d.view_perspective = 'CAMERA'
        area.spaces.active.overlay.show_overlays = False
        area.spaces.active.shading.color_type = 'MATERIAL'
bpy.context.preferences.filepaths.save_version = 0
bpy.context.preferences.filepaths.file_preview_type = 'NONE'
data.orphans_purge(do_recursive=True)
target = studio / 'audio.blend'
bpy.ops.wm.save_as_mainfile(filepath=str(target),compress=True)
sidecar(target,'jamgoblin','tools/art/make_audio.py','Audio, rigged sound designer with idle, blink and working actions',
        sources=[pec,ROOT/'tools/art/blender/digits.py',studio/'key.png',studio/'turnaround.png',Path(__file__)])
