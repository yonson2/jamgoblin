"""Fit and test the finger and toe joints on Pec's shared quad cage."""
from math import radians

import bpy
from mathutils import Matrix, Vector


# Each digit has four unique rings beyond the shared web. Pec's big toe has
# a non-contiguous first ring. The right limbs repeat 189 vertices later.
def digits():
    for side, offset in [('.L', 0), ('.R', 189)]:
        for name, start, web in [
            ('thumb', 416, (344,345,353,352)),
            ('index', 368, (360,367,362,361)),
            ('middle', 384, (367,366,363,362)),
            ('little', 400, (366,365,364,363)),
            ('toe_big', 485, (481,482,487,488)),
            ('toe_middle', 501, (482,483,486,487)),
            ('toe_outer', 517, (483,484,485,486)),
        ]:
            rings = [range(i, i+4) for i in range(start, start+16, 4)]
            if name == 'toe_big':
                rings[0] = (442,441,434,433)
            ids = [[i+offset for i in ring] for ring in [web, *rings]]
            parent = 'foot' if name.startswith('toe_') else 'hand'
            yield name+side, name+'_tip'+side, parent+side, ids


def fit_digits(rig, body):
    assert len(body.data.vertices) == 722
    bpy.context.view_layer.objects.active = rig
    rig.select_set(True)
    bpy.ops.object.mode_set(mode='EDIT')
    bones = rig.data.edit_bones
    for base, tip, parent, rings in digits():
        web, first, second, third, end = [
            sum((body.data.vertices[i].co for i in ring), Vector())/4 for ring in rings]
        pivot = web.lerp(first, .28)
        hinge = second.lerp(third, .1)
        curl = Vector((0,0,-1)) if parent.startswith('foot') else Vector((0,1,0))
        for name, joint, head, tail in [(base,parent,pivot,hinge), (tip,base,hinge,end)]:
            bone = bones.get(name) or bones.new(name)
            bone.parent = bones[joint]
            bone.head, bone.tail = head, tail
            bone.use_connect = name == tip
            bone.align_roll(curl)
    bpy.ops.object.mode_set(mode='OBJECT')

    groups = body.vertex_groups
    for base, tip, parent, rings in digits():
        for name in (base, tip):
            if name not in groups:
                groups.new(name=name)
        for ring, weights in zip(rings[1:], [(.18,.82,0), (0,.58,.42), (0,.08,.92), (0,0,1)]):
            for name, weight in zip((parent,base,tip), weights):
                if weight:
                    groups[name].add(ring, weight, 'REPLACE')
                else:
                    groups[name].remove(ring)


def check_digits(rig, body):
    """Pose each joint alone. Test all sibling tips on the evaluated cage."""
    modifiers = [m for m in body.modifiers if m.type != 'ARMATURE' and m.show_viewport]
    for mod in modifiers:
        mod.show_viewport = False

    def positions():
        graph = bpy.context.evaluated_depsgraph_get()
        vertices = body.evaluated_get(graph).data.vertices
        return {base: vertices[rings[-1][0]].co.copy() for base, _, _, rings in digits()}

    start = positions()
    for base, tip, parent, _ in digits():
        for name, joint in [(base,parent), (tip,base)]:
            bone = rig.pose.bones[name]
            assert bone.parent.name == joint and bone.bone.use_deform, name
            saved = bone.matrix_basis.copy()
            bone.matrix_basis = Matrix.Rotation(radians(20), 4, 'X')
            moved = {k for k, p in positions().items() if (p-start[k]).length > .0001}
            assert moved == {base}, (name, moved)
            bone.matrix_basis = saved
    for mod in modifiers:
        mod.show_viewport = True
    bpy.context.view_layer.update()
    print('All 28 finger and toe joints passed', flush=True)
