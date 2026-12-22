"""The workstations in the studio room: where a character stands to work, and the furniture that comes with it."""

import bpy

from common import ROOT
from blender.room_parts import PPM, ball, box, rod, tint

ROOM = ROOT / 'art-src/studio/room/room.blend'
# Centre of the sprite's bottom edge, yaw, and height of the step in room pixels.
STATIONS = {
    'art': (156, 375, -86, 0),
    'code': (853, 671, 131, 0),
    'audio': (846, 361, 126, 21),
    'story': (250, 668, 147, 15),
    'qa': (399, 352, -151, 30),
}


def props(actor):
    if STATIONS[actor][3]:
        h = STATIONS[actor][3]
        step = bpy.data.objects.new('Footstool', None)
        bpy.context.scene.collection.objects.link(step)
        step.scale = (1/PPM,)*3
        wood = tint('Beech', 'cc844c')
        for s in (-1, 1):
            box(step, 'Foot', wood, (s*15, 0, (h-6)/2), (7, 27, h-6), 2)
        box(step, 'Step', tint('Lacquer', '954356'), (0, 0, h-4), (47, 31, 8), 3)
    if actor == 'story':
        base = bpy.data.objects.new('Pen grip', None)
        bpy.context.scene.collection.objects.link(base)
        base.scale = (1/PPM,)*3
        ink = tint('Nib', '403046')
        rod(base, 'Nib', ink, (0, 0, 0), (0, 0, 6), .4, .25, 2)
        rod(base, 'Pen', tint('Barrel', 'bd5633'), (0, 0, 5), (0, 0, 28), 2, .8)
        rod(base, 'Ring', tint('Brass', 'ffb747'), (0, 0, 22), (0, 0, 26), 2.3, .6)
        ball(base, 'End', ink, (0, 0, 28), (2, 2, 3))
        return base
