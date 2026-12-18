"""Render Pec against Round D and verify the exported rig in background Blender."""

import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parents[4] / 'tools/art'))
from blender.digits import check_digits, digits
from common import rel, sidecar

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
    rig.data.pose_position = 'REST'
    bpy.context.view_layer.update()
    bpy.ops.object.select_all(action='DESELECT')
    rig.select_set(True)
    detailed = {'Body', 'Head', 'Ear.L', 'Ear.R', 'Locks', 'Pocket', 'Brows', 'Tooth', 'Tongue'}
    for obj in meshes:
        obj.select_set(True)
        part = obj.name.removeprefix('Pec_')
        sub = obj.modifiers.get('Subdiv')
        if sub:
            sub.levels = 2 if part in detailed else 1
            if part in ('Hem', 'SkirtThread', 'PocketThread'):
                sub.show_viewport = False
        # Applying modifiers in the exporter would discard the eyelid shape keys.
        bpy.context.view_layer.objects.active = obj
        for mod in list(obj.modifiers):
            if mod.type != 'ARMATURE' and mod.show_viewport:
                bpy.ops.object.modifier_apply(modifier=mod.name)
    rig.data.pose_position = 'POSE'
    bpy.context.view_layer.objects.active = rig
    scene.frame_set(scene.frame_start)
    for key in ('Canvas', 'Thread', 'Mint'):
        nodes = bpy.data.materials[key].node_tree.nodes
        for node in list(nodes):
            if node.type == 'BUMP':
                nodes.remove(node)
    path = str(HERE / 'pec.glb')
    scene.name = rig.animation_data.action.name
    bpy.ops.export_scene.gltf(filepath=path, export_format='GLB', use_selection=True,
                              export_apply=False, export_skins=True, export_animations=True,
                              export_animation_mode='SCENE', export_anim_scene_split_object=False,
                              export_frame_range=True, export_anim_slide_to_zero=True,
                              export_force_sampling=True, export_morph=True)

    expected = {obj.name for obj in meshes}
    bones = set(rig.data.bones.keys())
    for obj in meshes + [rig]:
        bpy.data.objects.remove(obj, do_unlink=True)
    bpy.data.orphans_purge(do_recursive=True)
    bpy.ops.import_scene.gltf(filepath=path)
    imported = scene.objects['Pec_Rig']
    # Blender adds empty parents for animated meshes with shape keys.
    loaded = [obj for obj in scene.objects if obj.type == 'MESH' and obj.find_armature() == imported]
    assert {obj.name.removesuffix('.001') for obj in loaded} == expected
    assert set(imported.data.bones.keys()) == bones
    assert all(obj.data.uv_layers for obj in loaded)
    body = scene.objects['Pec_Body']
    weighted = {g.group for v in body.data.vertices for g in v.groups if g.weight > .5}
    for base, tip, parent, _ in digits():
        for name, joint in [(base, parent), (tip, base)]:
            assert imported.data.bones[name].parent.name == joint, name
            assert body.vertex_groups[name].index in weighted, name
    lids = [obj.data.shape_keys for obj in loaded if obj.name.startswith('Pec_Lids.')]
    assert len(lids) == 2 and imported.animation_data.action.name == scene.name
    scene.frame_set(0)
    mouth = [imported.pose.bones[name] for name in ('jaw', 'tongue', 'smile.L', 'smile.R')]
    start = {bone.name: bone.matrix_basis.copy() for bone in mouth}
    blink = False
    for frame in range(1, scene.frame_end - scene.frame_start):
        scene.frame_set(frame)
        blink |= all(keys.key_blocks['Closed'].value > .99 for keys in lids)
        for bone in mouth:
            if bone.name in start and bone.matrix_basis != start[bone.name]:
                del start[bone.name]
    assert blink, 'The exported eyelids never fully close together'
    assert not start, f'No motion on {list(start)}'
    scene.frame_set(0)
    assert all(keys.key_blocks['Closed'].value == 0 for keys in lids)
    imported.data.pose_position = 'REST'
    print('Export verified', len(loaded), 'meshes', sum(len(o.data.polygons) for o in loaded), 'triangles')
    sidecar(Path(path), 'jamgoblin', rel(Path(__file__)), 'Pec, rigged GLB with the idle loop',
            sources=[HERE / 'pec.blend'])
    shoot('glb', 32)


for obj in meshes:
    assert obj.find_armature() == rig and obj.data.uv_layers, obj.name
    assert all(len(face.vertices) == 4 for face in obj.data.polygons), obj.name
    weighted = {g.index for g in obj.vertex_groups if g.name in rig.data.bones}
    for v in obj.data.vertices:
        assert abs(sum(g.weight for g in v.groups if g.group in weighted) - 1) < .001, obj.name

check_digits(rig, collection.objects['Pec_Body'])

# Keep the original turnaround in the rest pose while exporting the full idle.
idle = rig.animation_data.action
rig.animation_data.action = None
for side in ('L', 'R'):
    rig.pose.bones['pupil.' + side]['Blink'] = 0.0
rig.update_tag()
lineup()
scene.render.resolution_x = scene.render.resolution_y = 1280
for name, yaw in [('quarter', 32), ('front', 0), ('left', 90), ('back', 180), ('right', -90)]:
    side_pose(name in ('left', 'right'))
    shoot(name, yaw)

side_pose(False)
rig.animation_data.action = idle
export()
