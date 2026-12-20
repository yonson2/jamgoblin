"""Build with blender -b --factory-startup --python-exit-code 1 -P art-src/studio/room/build.py."""
from math import cos, pi, radians, sin, tau
from pathlib import Path
import sys
import tomllib

import bpy
from mathutils import Color, Matrix, Vector

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[2] / 'tools/art'))
from common import ROOT, rel, sidecar
from blender.room_parts import ORIGIN, PPM, ball, box, cord, cutout, group, point, ring, rod, tint

pec = ROOT / 'art-src/brand/pec/3d/turnaround/pec.blend'
manifest = ROOT / 'crates/jg-app/assets/studio/manifest.toml'
cast = tomllib.loads(manifest.read_text())['character']
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
with bpy.data.libraries.load(str(pec)) as (src, dst):
    dst.objects = ['Silk', 'Bounce', 'Edge', 'Spark']
    dst.worlds = ['Studio fill']
    dst.materials = ['Wood', 'Cocoa', 'Ivory', 'Canvas', 'Yellow', 'Berry', 'Velvet']
scene.world = dst.worlds[0]
# Same directions and angular sizes as the sprites. Enlarge the stage and lights together.
factor = 12
for light in dst.objects:
    scene.collection.objects.link(light)
    bpy.context.view_layer.update()
    light.matrix_world = Matrix.Rotation(radians(-24), 4, 'Z') @ light.matrix_world
    light.location = light.location*factor + Vector((0, 1, .55*(1-factor)))
    light.data.size *= factor
    light.data.energy *= factor**2

cam = bpy.data.objects.new('Room camera', bpy.data.cameras.new('Studio 30'))
scene.collection.objects.link(cam)
scene.camera = cam
cam.data.type = 'ORTHO'
cam.data.ortho_scale = 1024 / PPM
cam.rotation_euler = (radians(60), 0, 0)
cam.location = cam.rotation_euler.to_matrix() @ Vector((0, (ORIGIN-384)/PPM, 15))
scene.render.engine = 'CYCLES'
scene.cycles.samples = 22
scene.cycles.diffuse_bounces = 0
scene.cycles.use_denoising = True
scene.render.resolution_x = 1024
scene.render.resolution_y = 768
scene.render.resolution_percentage = 100
scene.view_settings.view_transform = 'Standard'
scene.view_settings.look = 'None'
scene.render.image_settings.color_mode = 'RGB'
for actor in cast:
    x, y = actor['anchor']
    group('Room_Spot_'+actor['id'], x, y-19.2)

oak = tint('Chestnut', 'a55530', 'Wood')
honey = tint('Honey', 'bc6b39', 'Wood')
toast = tint('Toast', 'eab17a')
plum = tint('Plum', '652440', 'Velvet')
rose = tint('Rose', '9b2b50', 'Velvet')
melon = tint('Melon', 'e67969')
violet = tint('Heather', '885387')
slate = tint('Slate', '332e42', 'Velvet')
smoke = tint('Smoke', '625365', 'Velvet')
gold = tint('Marigold', 'ffb12d', 'Canvas')
straw = tint('Straw', 'ffd175')
milk = 'Ivory'
cream = 'Canvas'
ink = 'Cocoa'
teal = tint('Eucalyptus', '397d7c')
sky = tint('Sky', '94c9ef')
blue = tint('Dusk', '3866bd', 'Velvet')
grass = tint('Meadow', '72a866')
wall = tint('Plaster', 'ffebe2')
boards = tint('Maple', 'bf8151')
yarn = tint('Wool', 'e39b34', 'Canvas')


def finish(material, spots, edge=None):
    """Use world coordinates so the shadow also follows the braided surface of the rug."""
    mat = bpy.data.materials[material]
    tree = mat.node_tree
    bsdf = tree.nodes['Principled BSDF']
    base = bsdf.inputs['Base Color'].default_value[:]
    xyz = tree.nodes.new('ShaderNodeNewGeometry').outputs['Position']

    def node(kind, op, *args):
        n = tree.nodes.new('ShaderNode'+kind)
        if op:
            n.operation = op
        for socket, value in zip(n.inputs, args):
            if isinstance(value, bpy.types.NodeSocket):
                tree.links.new(value, socket)
            else:
                socket.default_value = value
        return n

    def math(op, *args):
        return node('Math', op, *args).outputs[0]

    def product(a, b):
        return math('MULTIPLY', a, b)

    def smooth(a, start, end):
        ramp = node('MapRange', None, a, start, end)
        ramp.interpolation_type = 'SMOOTHERSTEP'
        return ramp.outputs[0]

    shade = 1
    for actor in spots:
        x, y = actor['anchor']
        distance = node('VectorMath', 'DISTANCE', xyz, point(x, y-19.2)).outputs['Value']
        shade = product(shade, math('ADD', .46, product(.54, smooth(distance, .025, 49/PPM))))
    if edge:
        # Match the median colours of the key at both sides. Fade out all seams and shadows.
        coords = node('SeparateXYZ', None, xyz)
        x, y = [product(axis, PPM) for axis in coords.outputs[:2]]
        fade = smooth(math('ABSOLUTE', x), 464, 495)
        camera_ray = node('LightPath', None).outputs['Is Camera Ray']
        rgb = Color(tuple(v/255 for v in bytes.fromhex(edge))).from_srgb_to_scene_linear()
        flat = node('Emission', None, (*rgb, 1))
        mix = node('MixShader', None, product(camera_ray, fade), bsdf.outputs[0], flat.outputs[0])
        tree.links.new(mix.outputs[0], tree.nodes['Material Output'].inputs['Surface'])
    if material == boards:
        seam = math('ABSOLUTE', math('PINGPONG', math('ADD', x, 22), 23))
        shade = product(shade, math('ADD', .76, product(.24, smooth(seam, 0, .9))))
        # Four soft pools of light between the shadows of the window bars.
        u = math('ABSOLUTE', math('SUBTRACT', math('ADD', x, 96), product(y, .23)))
        v = math('ABSOLUTE', math('SUBTRACT', y, 335))

        def panes(d, width, blur):
            return product(smooth(d, 1, blur), smooth(d, width+blur, width-blur))
        sun = product(panes(u, 76, 11), panes(v, 82, 17))
        shade = math('ADD', shade, product(sun, .34))
    if spots:
        color = node('MixRGB', None, 1, base, shade)
        color.blend_type = 'MULTIPLY'
        tree.links.new(color.outputs[0], bsdf.inputs['Base Color'])
    # Arrange each node upstream of its consumer.
    rows = {}
    seen = set()

    def arrange(n, depth):
        if n in seen:
            return
        seen.add(n)
        n.location = (380-210*depth, -330*rows.get(depth, 0))
        rows[depth] = rows.get(depth, 0)+1
        for socket in n.inputs:
            for link in socket.links:
                arrange(link.from_node, depth+1)
    arrange(tree.nodes['Material Output'], 0)


finish(wall, [], 'fde8dd')
finish(boards, [c for c in cast if c['id'] != 'producer'], 'e8a879')
finish(yarn, [c for c in cast if c['id'] == 'producer'])
shell = group('Studio', 512, 260)
box(shell, 'Wall', wall, (0, 6, 175), (1200, 12, 350)).visible_glossy = False
box(shell, 'Floor', boards, (0, -550, -5), (1200, 1200, 10)).visible_glossy = False
box(shell, 'Skirting', honey, (0, -3, 10), (988, 6, 20), 2.8)
box(shell, 'Moulding', toast, (0, -3, 20), (988, 7, 4), 1.9)

rug = group('Round rug', 512, 606)
rod(rug, 'Rug backing', yarn, (0, 0, 0), (0, 0, 4), 152, 1.8, sides=160)
for strand in range(3):
    points = []
    for i in range(7201):
        angle = tau*14*i/7200
        r = 3+150*i/7200
        twist = r*angle/19 + tau*strand/3
        radius = r+2.6*cos(twist)
        points.append((radius*cos(angle), radius*sin(angle), 4.7+1.9*sin(twist)))
    cord(rug, 'Twisted wool', yarn, points, 3.2, False)
    cord(rug, 'Bound edge', yarn, [((154+2.7*cos(t))*cos(a), (154+2.7*cos(t))*sin(a),
                                    4.7+1.9*sin(t)) for i in range(960)
                                   for a in [tau*i/960] for t in [a*86+tau*strand/3]], 3.2, False, True)


# Back wall
window = group('Arched window', 512, 260)
arch = [(-56, 100), (-56, 122)] + [(56*cos(pi*i/48), 122+56*sin(pi*i/48)) for i in range(47, -1, -1)]
arch.append((56, 100))
cutout(window, 'Morning sky', sky, (0, -2, 0), arch, 4, 1)
cord(window, 'Arch', toast, [(x, -8, z) for x, z in arch], 7, False)
box(window, 'Crossbar', toast, (0, -6, 130), (114, 7, 9), 3)
box(window, 'Mullion', toast, (0, -6, 138), (9, 7, 77), 3)
box(window, 'Sill', toast, (0, -10, 100), (145, 22, 14), 6)


def cup(g, x, y, z, radius, height, handle=False):
    rod(g, 'Pot', cream, (x, y, z), (x, y, z+height), radius, 3)
    ring(g, 'Lip', milk, (x, y, z+height-1), radius-1.6, 2)
    rod(g, 'Inside', ink, (x, y, z+height), (x, y, z+height+.2), radius-3)
    if handle:
        cord(g, 'Handle', cream, [(x+radius-2, y, z+height*t) for t in (.8, .2)] +
             [(x+radius+7, y, z+height*.3), (x+radius+7, y, z+height*.74)], 2.5, closed=True)


shelf = group('Curios', 732, 260)
box(shelf, 'Floating shelf', oak, (0, -14, 109), (170, 28, 12), 5)
for x in (-57, 57):
    box(shelf, 'Bracket', ink, (x, -8, 95), (14, 16, 23), 6)
cup(shelf, -52, -14, 115, 18, 26)
cup(shelf, 57, -14, 115, 12, 25, True)
cord(shelf, 'Vine', teal, [(-52,-16,140), (-64,-19,160), (-78,-27,146), (-81,-32,102),
                           (-84,-28,91)], 3)
for x, y, z, a in [(-44,-16,154,.8), (-59,-18,160,-.9), (-55,-32,142,0),
                   (-87,-31,138,.6), (-91,-32,111,.8), (-77,-33,95,-.9), (-84,-30,87,.18)]:
    for side in (-1, 1):
        ball(shelf, 'Leaf', teal, (x+side*4*cos(a), y, z-side*4*sin(a)), (7,5,12), (0,a+side*.35,0))
ball(shelf, 'Mushroom stem', cream, (-13,-16,124), (11,10,12))
ball(shelf, 'Cap', rose, (-13,-16,135), (17,15,11))
for x, y, z, r in [(-20,-24,142,4), (-7,-29,139,3), (-5,-11,143,3)]:
    ball(shelf, 'Spot', milk, (x,y,z), (r,r,r))
for x in (-17,-10):
    ball(shelf, 'Dot', ink, (x,-25,125), (1.4,1.4,2.4))
star = [(r*sin(i*pi/5), r*cos(i*pi/5)) for i in range(10) for r in [17 if i%2 == 0 else 10]]
cutout(shelf, 'Lucky star', 'Yellow', (19,-15,129), star, 15, 4)


# The drawings sit on the face of the paper. Local +Z points up the page.
def drawing(g, x, y, z, kind, angle=0, tilt=0):
    page = box(g, 'Sketch', milk, (x,y,z), (61,2,63), .9, (tilt,angle,0))

    def line(points, smooth=False):
        cord(page, 'Pencil', honey, [(u,-1.1,v) for u,v in points], .85, smooth)

    if kind == 'tree':
        line([(-5,-19),(-3,-8),(-17,0),(-11,11),(0,18),(11,11),(17,0),(3,-8),(5,-19)], True)
        line([(-16,-21),(0,-18),(16,-21)], True)
    else:
        line([(-22,-10),(-13,-3),(1,0),(14,-2),(22,-10),(0,-14),(-22,-10)], True)
        line([(-7,0),(-7,14),(-4,14),(-4,11),(0,11),(4,22),(9,11),(9,-1)])
        line([(0,11),(9,11)])
        line([(-3,0),(0,5),(3,0)], True)
        line([(-4,-13),(3,-8),(-1,-4),(2,0)], True)
        for u, v in [(-18,10),(18,15),(19,4)]:
            line([(u-3,v),(u+3,v)])
            line([(u,v-4),(u,v+4)])
    ball(page, 'Pin', 'Yellow', (-17,-3,27), (4,4,4))


def notes(g, x, y, z, tilt=0):
    for i, mat in enumerate((rose, gold)):
        box(g, 'Memo', mat, (x-10*i,y-2*i,z+19*i), (20,2,21), .9, (tilt,.12*(-1)**i,0))


drawing(shell, -353,-2,118,'castle',.04)
drawing(shell, -301,-4,99,'tree',-.09)
notes(shell, -264,-6,98)

easel = group('Art • easel', 76, 338, .25)
for s in (-1, 1):
    rod(easel, 'A-frame', oak, (s*42,-21,1), (s*10,3,140), 9, 3)
rod(easel, 'Back leg', ink, (0,42,1), (0,0,131), 9, 3)
box(easel, 'Cross tie', oak, (0,-11,32), (75,13,13), 4)
box(easel, 'Mast', honey, (0,2,95), (18,14,132), 5, (-.14,0,0))
box(easel, 'Clamp', oak, (0,-4,136), (28,19,17), 5)
ball(easel, 'Knob', ink, (0,-14,136), (6,4,6))
box(easel, 'Paint ledge', honey, (0,-22,54), (96,26,13), 5)
canvas = box(easel, 'Canvas', milk, (0,-18,94), (74,10,71), 4, (-.16,0,0))
ball(canvas, 'Sun', 'Yellow', (13,-5,13), (11,3,11))
for x, z, r in [(-22,12,4),(-16,15,6),(-10,12,3)]:
    ball(canvas, 'Cloud', cream, (x,-5,z), (r+1,2.4,r))
for x, z, mat, layer in [(22,-3,plum,0),(-8,1,rose,1),(-25,-8,violet,2)]:
    left, right = max(-35,x-32), min(35,x+32)
    cutout(canvas, 'Hills', mat, (0,-6-layer*2,0),
           [(left,-33),(left,z-(x-left)*.8),(x-4,z-1),(x,z),(x+4,z-1),
            (right,z-(right-x)*.8),(right,-33)], 3, 1.4)
ball(canvas, 'Dune', toast, (9,-11,-30), (26,2,6))
box(easel, 'Cleaning rag', cream, (-23,-37,47), (21,5,32), 2.4, (0,-.08,0))
box(easel, 'Fold', cream, (-24,-32,61), (21,14,5), 2.4)
ball(easel, 'Paint', rose, (-22,-39,56), (6,2,8))
ball(easel, 'Paint', rose, (-18,-39,44), (3,2,4))


def stool(name, x, y, top, radius):
    g = group(name, x, y)
    for a in (0, tau/3, -tau/3):
        dx, dy = radius*sin(a), -radius*cos(a)
        rod(g, 'Foot', oak, (dx*.8,dy*.8,1), (dx*.55,dy*.55,top-9), 8, 3, 7)
    rod(g, 'Seat', honey, (0,0,top-12), (0,0,top), radius, 4, sides=64)
    return g


paint = stool('Art • paints', 267, 341, 41, 39)
cup(paint, -10, 9, 41, 15, 23)
for i, mat in enumerate((milk, plum, gold)):
    x = i-1
    rod(paint, 'Brush', oak, (-10+x*5,9,59), (-10+x*13,9,87), 3, 1)
    rod(paint, 'Ferrule', toast, (-10+x*12,9,82), (-10+x*14,9,88), 4, 1)
    ball(paint, 'Bristles', mat, (-10+x*15,9,92), (6,5,9), (0,x*.28,0))
ball(paint, 'Palette', toast, (11,-15,43), (23,17,4))
for x, y, mat in [(0,-16,gold),(10,-7,melon),(22,-13,plum),(14,-23,rose)]:
    ball(paint, 'Gouache', mat, (x,y,46), (6,5,2.7))


def desk(name, x, y, yaw, width, depth, h=62):
    g = group(name, x, y, yaw)
    for sx in (-1, 1):
        for sy in (-1, 1):
            u, v = sx*(width/2-16), sy*(depth/2-13)
            rod(g, 'Desk leg', oak, (u+sx*4,v+sy*4,1), (u,v,h-10), 9, 3.5, 10)
    box(g, 'Apron', ink, (0,0,h-16), (width-26,depth-22,17), 5)
    box(g, 'Desktop', honey, (0,0,h-7), (width,depth,14), 6)
    return g


# Second Opinion
cab = group('QA • arcade', 352, 304, .30)
profile = [(-33,0),(31,0),(31,156),(-22,156),(-32,142),(-32,130),
           (-23,124),(-29,86),(-41,75),(-41,61),(-33,54)]
cutout(cab, 'Cabinet', plum, (0,0,0), profile, 69, 5, (0,0,pi/2))
for side in (-1, 1):
    cutout(cab, 'Binding', toast, (33*side,0,0), profile, 9, 4, (0,0,pi/2))
    cutout(cab, 'Side panel', rose, (38*side,0,0), [(y*.89,78+(z-78)*.93) for y,z in profile],
           3, 1.4, (0,0,pi/2))
box(cab, 'Kick plate', rose, (0,-32,29), (59,6,56), 2.8)
box(cab, 'Marquee', toast, (0,-27,143), (62,18,23), 8)
box(cab, 'Header', rose, (0,-2,152), (63,45,11), 5)
box(cab, 'Screen', slate, (0,-26,107), (55,14,43), 6, (-.15,0,0))
box(cab, 'Control panel', rose, (0,-34,73), (61,31,16), 6)
rod(cab, 'Joystick', ink, (-15,-37,80), (-15,-37,94), 3, 1)
ball(cab, 'Ball top', 'Yellow', (-15,-37,95), (8,8,8))
for i in (0,1):
    rod(cab, 'Fire', milk, (8+i*12,-40+5*i,80), (8+i*12,-40+5*i,85), 5, 2)

qa = desk('QA • test bench', 623, 286, 0, 136, 49, 52)
pad = box(qa, 'Handheld', cream, (-19,0,67), (69,39,13), 6, (.52,0,-.09))
box(pad, 'Display', slate, (0,0,6), (33,28,4), 1.9)
for length, width in [(12,5),(5,12)]:
    box(pad, 'D-pad', plum, (-24,0,7), (length,width,4), 1.9)
for x, y in [(22,-3),(27,4)]:
    rod(pad, 'Button', 'Yellow', (x,y,6), (x,y,11), 3.6, 1.6)
for i in range(2):
    cart = box(qa, 'Cartridge', (plum,rose)[i], (39,0,57+i*10), (32,29,10), 3, (0,0,-.15*i))
    box(cart, 'Label', gold, (0,0,5), (21,16,1), .4)
    box(cart, 'Contacts', smoke, (0,-14,0), (22,2,4), .9)


# Audio
for x, yaw in [(730,.12), (981,-.24)]:
    speaker = group('Audio • monitor', x, 342, yaw)
    rod(speaker, 'Base', oak, (0,0,0), (0,0,10), 20, 3)
    rod(speaker, 'Post', oak, (0,0,6), (0,0,61), 7, 2)
    box(speaker, 'Enclosure', cream, (0,0,84), (39,35,60), 8)
    for z, r in [(73,12),(98,8)]:
        rod(speaker, 'Cone', slate, (0,-15,z), (0,-20,z), r, 2)
        ball(speaker, 'Dust cap', smoke, (0,-20,z), (r*.52,3,r*.52))

keys = group('Audio • keyboard', 909, 327, -.18)
for s in (-1, 1):
    rod(keys, 'Foot', plum, (s*25,-20,6), (s*25,20,6), 6, 2)
    rod(keys, 'Cross stand', plum, (s*25,s*6,7), (-s*29,s*6,60), 5, 1)
    rod(keys, 'Knob', 'Yellow', (26+s*12,12,70), (26+s*12,12,78), 5, 2)
box(keys, 'Synth', plum, (0,0,64), (97,48,15), 6)
rod(keys, 'Knob', gold, (26,12,70), (26,12,78), 5, 2)
for i in range(10):
    x = i*8.4-37.8
    box(keys, 'Natural', milk, (x,-10,72), (8.2,26,6), 1.5)
    if i in (0,1,3,4,5,7,8):
        box(keys, 'Sharp', slate, (x+4.2,-4,76), (5,15,5), 1.9)
for i in range(4):
    box(keys, 'Slider', smoke, (-33+i*7,12,72), (4,8,2), .9)

box(shell, 'Guitar hook', oak, (409,-6,135), (43,12,13), 5)
guitar = cutout(shell, 'Audio • guitar', toast, (396,-15,74),
                [(-28,-12),(-20,6),(-20,28),(-15,36),(-10,36),(-6,27),(8,23),
                 (16,26),(21,33),(25,32),(25,21),(18,9),(20,-1),(27,-14),(26,-28),
                 (17,-38),(3,-41),(-15,-38),(-26,-29)], 15, 5, (0,.26,0))
cutout(guitar, 'Pickguard', rose, (0,-8,0),
       [(-6,21),(9,18),(20,26),(13,8),(20,-16),(16,-30),(2,-34),(-6,-29)], 4, 1.9)
box(guitar, 'Neck', ink, (0,-10,49), (12,6,89), 2)
box(guitar, 'Headstock', honey, (1,-9,91), (16,10,26), 4, (0,.21,0))
for i in range(9):
    box(guitar, 'Fret', honey, (0,-13,15+i*7), (12,1,1), .4)
for i in range(3):
    ball(guitar, 'Tuner', gold, (-8,-9,84+i*7), (4,3,3))
for z, mat in [(3,straw),(-10,toast),(-21,slate)]:
    box(guitar, 'Pickup', mat, (0,-13,z), (17,5,6), 2)
for i in range(2):
    ball(guitar, 'Volume', gold, (13,-11,-13-i*10), (3.5,3,3.5))

# Producer
jam = stool('Producer • preserves', 636, 558, 48, 37)
rod(jam, 'Jam', 'Berry', (0,0,48), (0,0,81), 19, 5)
rod(jam, 'Lid', cream, (0,0,80), (0,0,90), 17, 3)
for i in range(14):
    a = tau*i/14
    ball(jam, 'Cloth frill', cream, (16*sin(a),16*cos(a),79), (6,6,4))
ring(jam, 'Twine', honey, (0,0,84), 17, 1.4)
for s in (-1, 1):
    cord(jam, 'Bow', honey, [(0,-19,84),(s*9,-19,87),(s*8,-20,83),(0,-19,84),(s*6,-22,78)], 1.4)
cutout(jam, 'Heart label', milk, (0,-19,63),
       [(0,-9),(-8,-1),(-9,4),(-6,8),(-3,8),(0,5),(3,8),(6,8),(9,4),(8,-1)], 3, 1.4)

pouf = group('Tufted cushion', 348, 453)
for i in range(9):
    a = tau*i/9
    ball(pouf, 'Panel', gold, (18*cos(a),18*sin(a),18), (23,14,18), (0,0,a))
ball(pouf, 'Button', honey, (0,0,24), (6,6,5))
scrap = group('Discarded draft', 691, 443)
ball(scrap, 'Paper', cream, (0,0,11), (15,14,12))
for i in range(6):
    a = tau*i/6
    box(scrap, 'Crease', milk, (9*cos(a),9*sin(a),12), (15,13,18), 3, (a,.6,a))


# Story
case = group('Story • library', 76, 623, .23)
box(case, 'Back', ink, (0,20,78), (88,8,145), 4)
for x in (-41,41):
    box(case, 'Side', oak, (x,0,76), (12,50,152), 5.8)
box(case, 'Crown', oak, (0,0,149), (94,50,16), 7.8)
for row, colors in enumerate([(plum,rose), (cream,plum,cream,gold), (rose,gold,plum,cream)]):
    z = 5+46*row
    box(case, 'Shelf', honey, (0,0,z), (73,48,10), 4)
    if row == 0:
        for i, mat in enumerate((oak,gold,cream)):
            box(case, 'Volume', mat, (-17,-3,15+i*11), (34,36,11), 2)
    for i, mat in enumerate(colors):
        x = 25.5-17*i
        h = 33-(i+row)%3*2
        book = box(case, 'Book', mat, (x,-3,z+5+h/2), (16,34,h), 3)
        if i%2 == row%2:
            for t in (6,9):
                box(book, 'Gilt', toast, (0,-17,h/2-t), (13,1,1.4), .45)

story = desk('Story • writing desk', 238, 618, .05, 186, 78)
box(story, 'Drawing board', oak, (17,30,99), (112,6,74), 2.8)
drawing(story,5,25,100,'castle',.07)
notes(story,53,24,97)
rod(story, 'Saucer', ink, (2,-12,62), (2,-12,69), 19, 3)
rod(story, 'Candle', cream, (2,-12,68), (2,-12,92), 11, 3)
ring(story, 'Wax', milk, (2,-12,91), 9, 2.5)
for i in range(3):
    ball(story, 'Drip', milk, (-4+i*6,-21,89), (2,2,4+i))
ball(story, 'Flame', 'Yellow', (2,-12,100), (5,4,9), (0,.18,0))
for i in range(4):
    page = box(story, 'Manuscript', (cream,milk)[i%2], (43,-13,65+i*5),
               (41,41,5), 1.6, (0,0,.1-i*.09))
for i in range(4):
    box(page, 'Script', honey, (-i,10-i*5,2.5), (24-2*i,1,.4), .15)
ball(story, 'Ink well', plum, (74,7,71), (14,14,11))
ring(story, 'Rim', slate, (74,7,80), 6, 2)
cord(story, 'Shaft', toast, [(74,7,80),(79,7,97),(88,7,115),(97,7,124)], 2)
for i in range(5):
    ball(story, 'Quill', milk, (79+3.5*i,7,98+5*i), (6,4,14), (0,.16*i,0))
    ball(story, 'Vane', cream, (82+3.5*i,7,94+5*i), (5,4,11), (0,1.32-.09*i,0))

# Code
station = desk('Code • workstation', 874, 621, -.13, 216, 96)
cup(station,-86,5,62,13,24,True)
code = group('Code • computer', 887, 622, -.13)
crt = box(code, 'Terminal', cream, (4,13,101), (93,57,78), 13)
box(crt, 'Bezel', toast, (0,-25,0), (80,14,64), 6.9)
box(crt, 'Screen', blue, (0,-31,1), (70,8,53), 3.9)
for i in range(6):
    box(crt, 'Vent', toast, (-25+5*i,6,39), (2,19,1), .45)
# A little platform game in relief on the CRT.
pixels = [
    '  ..         r  ',
    ' ....       rr  ',
    '           rrrr ',
    '           .r.  ',
    '          .w.w. ',
    '          ..... ',
    '          ..o.. ',
    '  g      ggggggg',
    'ggggg     hhhhh ',
    'hhhh       hhh  ',
    ' hh             ',
]
palette = {'.':milk, 'r':melon, 'o':ink, 'g':grass, 'h':gold, 'w':rose}
for row, line in enumerate(pixels):
    for col, c in enumerate(line):
        if c != ' ':
            box(crt, 'Pixel', palette[c], (4*col-30,-35,21-4*row), (4.02,1.2,4.02), .2)
board = box(code, 'Keyboard', cream, (2,-31,66), (67,27,8), 3.9, (.1,0,0))
for j in range(3):
    for i in range(9):
        if j != 0 or i not in (2,3,5,6):
            w = 31 if j == 0 and i == 4 else 6
            box(board, 'Key', milk, (6.6*i-26.4,j*7-7,5), (w,6,4), 1.3)
box(code, 'Mouse', cream, (53,-30,68), (17,24,12), 5.9)
cord(code, 'Mouse lead', toast, [(53,-20,66),(62,-7,63),(55,6,63),(49,5,64)], 1.4)

rod(code, 'Lamp base', plum, (72,19,62), (72,19,74), 18, 4)
hinges = [(72,19,73),(81,19,134),(64,19,157)]
for a, b in zip(hinges, hinges[1:]):
    rod(code, 'Arm', plum, a,b,6,2)
for p in hinges:
    ball(code, 'Hinge', cream, p, (9,8,9))
ball(code, 'Cap', plum, (62,19,160), (11,11,11))
rod(code, 'Shade', gold, (48,12,140), (61,18,157), 24, 4, 12)
ball(code, 'Bulb', milk, (46,8,136), (11,11,11))
cable = group('Code • lead', 950, 620)
cord(cable, 'Power cable', cream, [(0,45,64),(1,50,55),(2,40,9),(3,21,3),(5,-23,3),
                                  (13,-52,3),(39,-62,3),(43,-82,3),(32,-98,3)], 3.4)
box(cable, 'Plug', cream, (26,-103,5), (15,14,10), 4, (0,0,.62))
for offset in (-4,4):
    rod(cable, 'Pin', smoke, (22-.58*offset,-106+.81*offset,5), (14-.58*offset,-112+.81*offset,5), 1.4, .6)


target = HERE / 'room.blend'
bpy.context.preferences.filepaths.save_version = 0
bpy.context.preferences.filepaths.file_preview_type = 'NONE'
bpy.ops.wm.save_as_mainfile(filepath=str(target), compress=True)
sidecar(target, 'jamgoblin', rel(Path(__file__)), 'Build the approved toy studio for six separate sprites at 30 degrees.',
        sources=[HERE / 'key.png', pec, manifest, Path(__file__), ROOT / 'tools/art/blender/room_parts.py'])

