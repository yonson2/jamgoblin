"""Quad surfaces for the studio models and props."""
from math import cos, sin, tau

import bmesh
import bpy
from mathutils import Vector


# Loft cross sections. Wrap U along each ring, V along the length.
def loft(rig, group, prefix, point, unit, name, rings, material, weights, *,
         closed=True, thickness=0, sub=2, wrap=True, loop=False):
    data = bpy.data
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
    mesh = data.meshes.new(prefix+name)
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
