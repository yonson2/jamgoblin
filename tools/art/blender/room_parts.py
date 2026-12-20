"""Solid clay parts for the room. One local unit is 1/192 of a 1.4 metre sprite."""
from math import cos, sin, tau

import bmesh
import bpy
from mathutils import Color, Vector

PPM = 192 / 1.4
ORIGIN = 580.8


def point(x, y, z=0):
    """From a floor pixel and height above the floor to world metres."""
    return Vector((x-512, 2*(ORIGIN-y), z)) / PPM


def tint(name, code, base='Ivory'):
    mat = bpy.data.materials[base].copy()
    mat.name = name
    color = Color(tuple(v/255 for v in bytes.fromhex(code))).from_srgb_to_scene_linear()
    mat.diffuse_color = (*color, 1)
    mat.node_tree.nodes['Principled BSDF'].inputs['Base Color'].default_value = (*color, 1)
    return name


def group(name, x, y, yaw=0):
    obj = bpy.data.objects.new(name, None)
    bpy.context.scene.collection.objects.link(obj)
    obj.location = point(x, y)
    obj.rotation_euler.z = yaw
    obj.scale = (1/PPM,)*3
    obj.empty_display_size = 6
    return obj


def attach(parent, name, data, mat, pos, rot):
    data.materials.append(bpy.data.materials[mat])
    obj = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(obj)
    obj.parent = parent
    obj.location = pos
    obj.rotation_euler = rot
    return obj


def solid(parent, name, bm, mat, pos, bevel=0, rot=(0, 0, 0), smooth=True):
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    mesh.update()
    mesh.polygons.foreach_set('use_smooth', [smooth]*len(mesh.polygons))
    obj = attach(parent, name, mesh, mat, pos, rot)
    if bevel:
        edge = obj.modifiers.new('Round edges', 'BEVEL')
        edge.width = bevel
        edge.segments = 5
        edge.harden_normals = True
        obj.modifiers.new('Face normals', 'WEIGHTED_NORMAL')
    return obj


def box(parent, name, mat, pos, size, bevel=0, rot=(0, 0, 0)):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1)
    bmesh.ops.scale(bm, vec=size, verts=bm.verts[:])
    return solid(parent, name, bm, mat, pos, bevel, rot, smooth=bool(bevel))


def ball(parent, name, mat, pos, radii, rot=(0, 0, 0)):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=32, v_segments=20, radius=1)
    bmesh.ops.scale(bm, vec=radii, verts=bm.verts[:])
    return solid(parent, name, bm, mat, pos, rot=rot)


def rod(parent, name, mat, start, end, radius, bevel=0, tip=None, sides=32):
    a, b = Vector(start), Vector(end)
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, segments=sides, radius1=radius, radius2=tip or radius,
                          depth=(a-b).length, cap_ends=True)
    return solid(parent, name, bm, mat, (a+b)/2, bevel, (b-a).to_track_quat('Z', 'Y').to_euler())


def cutout(parent, name, mat, pos, outline, depth, bevel, rot=(0, 0, 0)):
    """Extrude a silhouette in the local XZ plane."""
    bm = bmesh.new()
    rings = [[bm.verts.new((x, y, z)) for x, z in outline] for y in (-depth/2, depth/2)]
    a, b = rings
    bm.faces.new(a)
    bm.faces.new(b[::-1])
    for i in range(len(a)):
        bm.faces.new([a[i-1], a[i], b[i], b[i-1]])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces[:])
    return solid(parent, name, bm, mat, pos, bevel, rot)


def cord(parent, name, mat, points, radius, smooth=True, closed=False):
    data = bpy.data.curves.new(name, 'CURVE')
    data.dimensions = '3D'
    data.bevel_depth = radius
    data.bevel_resolution = 3
    data.use_fill_caps = True
    path = data.splines.new('BEZIER' if smooth else 'POLY')
    path.use_cyclic_u = closed
    if smooth:
        path.bezier_points.add(len(points)-1)
        for p, co in zip(path.bezier_points, points):
            p.co = co
            p.handle_left_type = p.handle_right_type = 'AUTO'
    else:
        path.points.add(len(points)-1)
        for p, co in zip(path.points, points):
            p.co = (*co, 1)
    return attach(parent, name, data, mat, (0, 0, 0), (0, 0, 0))


def ring(parent, name, mat, pos, radius, thickness):
    x, y, z = pos
    return cord(parent, name, mat, [(x+radius*cos(i*tau/12), y+radius*sin(i*tau/12), z)
                                    for i in range(12)], thickness, closed=True)

