"""Render Pec against Round D and verify the exported rig in background Blender."""

import math
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
bpy.ops.wm.open_mainfile(filepath=str(HERE / 'pec.blend'))
scene = bpy.context.scene
scene.render.use_stamp_filename = False
collection = bpy.data.collections['Pec']
rig = collection.objects['Pec_Rig']
meshes = [obj for obj in collection.objects if obj.type == 'MESH']
camera = scene.camera
out = HERE / 'renders'
out.mkdir(exist_ok=True)
centre = Vector((0, 0, .5))
undo_yaw = Matrix.Rotation(-camera.rotation_euler.z, 3, 'Z')
lights = [(obj, undo_yaw @ (obj.location - centre)) for obj in scene.objects if obj.type == 'LIGHT']


def angle(yaw):
    rotation = Matrix.Rotation(math.radians(yaw), 3, 'Z')
    for light, offset in lights:
        light.location = centre + rotation @ offset
        light.rotation_euler = (centre - light.location).to_track_quat('-Z', 'Y').to_euler()
    camera.location = centre + rotation @ Vector((0, -4, 0))
    camera.rotation_euler = (math.pi / 2, 0, math.radians(yaw))


def shoot(name, yaw):
    angle(yaw)
    scene.render.filepath = str(out / (name + '.png'))
    bpy.ops.render.render(write_still=True)


def side_pose(enabled):
    for bone in rig.pose.bones:
        bone.matrix_basis = Matrix.Identity(4)
    if enabled:
        for sign, suffix in [(1, '.L'), (-1, '.R')]:
            upper = rig.pose.bones['upper_arm' + suffix]
            axis = upper.bone.matrix_local.to_3x3().inverted() @ Vector((0, 1, 0))
            upper.rotation_quaternion = Matrix.Rotation(math.radians(15 * sign), 3, axis).to_quaternion()
            for name, roll in [('forearm', -38), ('hand', -56)]:
                bone = rig.pose.bones[name + suffix]
                bone.rotation_quaternion = Matrix.Rotation(math.radians(roll * sign), 3, 'Y').to_quaternion()
    bpy.context.view_layer.update()


def lineup():
    # The reference is 1536 by 864 pixels. Pec is 640 pixels tall and stands at y = 730.
    staged = []
    for profile, views in [(False, [(249, 0), (956, 180)]), (True, [(602, 90), (1310, -90)])]:
        side_pose(profile)
        graph = bpy.context.evaluated_depsgraph_get()
        for obj in meshes:
            mesh = bpy.data.meshes.new_from_object(obj.evaluated_get(graph))
            for x, yaw in views:
                copy = bpy.data.objects.new('View', mesh)
                scene.collection.objects.link(copy)
                copy.location.x = (x - 768) / 640
                copy.rotation_euler.z = math.radians(-yaw)
                staged.append(copy)
    collection.hide_render = True
    scene.render.film_transparent = False
    scene.render.resolution_x = 3072
    scene.render.resolution_y = 1728
    camera.data.ortho_scale = 1536 / 640
    angle(0)
    camera.location.z = (730 - 432) / 640

    # Show the grey sheet to the camera without changing the light on the character.
    world = scene.world.node_tree
    background = world.nodes['Background']
    ray = world.nodes.new('ShaderNodeLightPath')
    mix = world.nodes.new('ShaderNodeMixRGB')
    mix.inputs[1].default_value = background.inputs[0].default_value
    mix.inputs[2].default_value = (.61721, .63076, .65837, 1)
    world.links.new(ray.outputs['Is Camera Ray'], mix.inputs[0])
    world.links.new(mix.outputs[0], background.inputs[0])
    for light, offset in lights:
        light.location = centre + offset * 2.7
        light.data.energy *= 2.7 ** 2
        light.data.size *= 2.7
    scene.render.filepath = str(HERE / 'turnaround.png')
    bpy.ops.render.render(write_still=True)
    for obj in staged:
        bpy.data.objects.remove(obj, do_unlink=True)
    for light, _ in lights:
        light.data.energy /= 2.7 ** 2
        light.data.size /= 2.7
    world.nodes.remove(mix)
    world.nodes.remove(ray)
    collection.hide_render = False
    scene.render.film_transparent = True
    camera.data.ortho_scale = 720 / 640


def export():
    bpy.ops.object.select_all(action='DESELECT')
    rig.select_set(True)
    detailed = {'Body', 'Head', 'Ear.L', 'Ear.R', 'Locks', 'Pocket', 'Brows'}
    for obj in meshes:
        obj.select_set(True)
        part = obj.name.removeprefix('Pec_')
        sub = obj.modifiers.get('Subdiv')
        if sub:
            sub.levels = 2 if part in detailed else 1
            if part in ('Hem', 'SkirtThread', 'PocketThread'):
                sub.show_viewport = False
    for key in ('Canvas', 'Thread', 'Mint'):
        nodes = bpy.data.materials[key].node_tree.nodes
        for node in list(nodes):
            if node.type == 'BUMP':
                nodes.remove(node)
    path = str(HERE / 'pec.glb')
    bpy.ops.export_scene.gltf(filepath=path, export_format='GLB', use_selection=True,
                              export_apply=True, export_skins=True, export_animations=False)

    expected = {obj.name for obj in meshes}
    bones = set(rig.data.bones.keys())
    for obj in meshes + [rig]:
        bpy.data.objects.remove(obj, do_unlink=True)
    bpy.data.orphans_purge(do_recursive=True)
    bpy.ops.import_scene.gltf(filepath=path)
    loaded = [scene.objects[name] for name in expected]
    imported = scene.objects['Pec_Rig']
    assert set(imported.data.bones.keys()) == bones
    assert all(obj.find_armature() == imported and obj.data.uv_layers for obj in loaded)
    print('Export verified', len(loaded), 'meshes', sum(len(o.data.polygons) for o in loaded), 'triangles')
    shoot('glb', 32)


for obj in meshes:
    assert obj.find_armature() == rig and obj.data.uv_layers, obj.name
    assert all(len(face.vertices) == 4 for face in obj.data.polygons), obj.name
    weighted = {g.index for g in obj.vertex_groups if g.name in rig.data.bones}
    for v in obj.data.vertices:
        assert abs(sum(g.weight for g in v.groups if g.group in weighted) - 1) < .001, obj.name

lineup()
scene.render.resolution_x = scene.render.resolution_y = 1280
for name, yaw in [('quarter', 32), ('front', 0), ('left', 90), ('back', 180), ('right', -90)]:
    side_pose(name in ('left', 'right'))
    shoot(name, yaw)

side_pose(False)
export()
