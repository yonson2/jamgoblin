"""The trips of the studio cast: visits to a neighbour, and the ways to and from the workstations."""

from math import atan2, cos, exp, radians, sin, tau

from mathutils import Vector

from blender.acts import spot
from blender.motion import FPS, SUB, blink, slerp, smooth
from blender.room_parts import PPM
from blender.travel import Trip, perform

MM = 1000 / PPM  # one room pixel

# Waypoints in room pixels, then the yaw at the greeting. They pass in front of the desks and the stools.
VISITS = {
    ("producer", "code"): ([(701, 659)], 95),
    ("producer", "story"): ([(398, 653)], -89),
    ("story", "producer"): ([(190, 684), (246, 697), (326, 691), (375, 669)], 115),
    ("code", "producer"): ([(834, 686), (712, 686), (654, 660)], -115),
    ("art", "qa"): ([(271, 408)], 110),
    ("qa", "art"): ([(455, 398), (290, 404)], -102),
    ("qa", "audio"): ([(661, 379)], 97),
    ("audio", "qa"): ([(710, 405), (547, 386)], -104),
}


def floor(point):
    """Room pixels to millimetres on the floor. The camera halves the depth."""
    return ((point[0] - 512) / PPM * 1000, -2 * point[1] / PPM * 1000)


def pixels(x, y):
    return [round(x / 1000 * PPM + 512, 2), round(-y / 1000 * PPM / 2, 2)]


def visit(actor, guest, host, anchor):
    """Goes over, waves, looks at the work, nods, and walks home."""
    points, yaw = VISITS[guest, host]
    points = [floor(p) for p in points]
    home = floor(anchor)
    trip = Trip(actor, home)
    trip.wait(0.15)
    # A long way needs a quick step.
    length = sum((Vector(b) - Vector(a)).length for a, b in zip([home, *points], points))
    speed = 1 + 0.55 * smooth((length / trip.k**0.5 - 900) / 1300)
    trip.walk(points, radians(yaw), speed)
    arrive = trip.seconds
    trip.wait(2.7)
    trip.walk([*points[-2::-1], home], 0.0, speed)
    trip.wait(0.55)
    # The hand on the viewer's side waves.
    side, s = (".R", -1) if yaw > 0 else (".L", 1)
    reach = (actor.head["hand.L"] - actor.head["upper_arm.L"]).length
    high = actor.head["upper_arm" + side] + Vector((s * 0.42, -0.80, 0.26)) * reach

    def wave(c):
        a = c("wave")
        return spot("chest", high + Vector((12 * a, 0, 0)), (s * 0.15 + 0.38 * a, -0.2, 1), (0, 1, 0.15), (s, 0.3, -1))

    def greet(track, trip):
        t = arrive
        track.key("up", (0, 0), (t - 0.1, 1), (t + 0.95, 0), f=2.2, z=0.8, r=-0.2)
        track.wave("wave", lambda x: smooth((x - t) / 0.2) * (1 - smooth((x - t - 0.8) / 0.3)) * sin(tau * 2.3 * (x - t)))
        track.key("curl" + side, (0, 0), (t, -0.16), (t + 1, 0), f=3)
        track.key("ear", (0, 0), (t - 0.1, 11), (t + 1.0, 0), f=2.4, z=0.35)
        track.key("brow", (0, 0), (t, 8), (t + 2.4, 0), f=4)
        # A look at the work, two nods, then home.
        track.key("spine_x", (0, 0), (t + 1.05, 7), (t + 2.3, 0), f=1.4, z=0.75)
        track.key("head_x", (0, 0), (t + 0.05, -6), (t + 1.05, 7), (t + 1.5, 15), (t + 1.68, 4), (t + 1.86, 13), (t + 2.06, 2), (t + 2.35, 0), f=3.0, z=0.7)
        track.key("gaze_z", (0, 0), (t + 1.0, -55), (t + 2.2, 0), f=5)
        blink(track, 0.3, t - 0.25, t + 0.98, t + 2.4, trip.seconds - 0.8)

    return perform(actor, trip, greet, gestures=[dict(side=side, weight="up", at=wave)])


class Handover:
    """Between the walk and the work: the hands go to their place, and the tools come out or go away."""

    def __init__(self, post, frames, back):
        self.post, self.frames, self.back = post, frames, back
        self.start, self.seconds, self.end = 0.0, 0.55, 0.0

    def weight(self, t):
        f = smooth((t - self.start) / self.seconds)
        return 1 - f if self.back else f

    def scale(self, t):
        """A tool pops into the hand, and shrinks away before the hand is down."""
        if self.back:
            return max(0.001, 1 - smooth((t - self.start - 0.12) / 0.2))
        x = t - self.start - 0.12
        return 0.001 if x <= 0 else max(0.001, 1 - exp(-9 * x) * cos(15 * x))

    def pose(self, step, foot, local, move, arms):
        w = self.weight(step / (FPS * SUB))
        if w <= 0:
            return
        goal, shift, hands, _ = self.post.frame(0, foot)
        for n, m in goal.items():
            local[n] = slerp(local.get(n, self.post.actor.base[n]), m, w)
        for n, v in shift.items():
            move[n] = move[n].lerp(v, w) if n in move else v
        for side, reach in hands.items():
            hang = arms[side]

            def solve(D, H, hang=hang, reach=reach):
                return [slerp(a, b, min(1.0, w * lead)) for a, b, lead in zip(hang(D, H), reach(D, H), (1.0, 1.0, 1.0))]

            arms[side] = solve

    def loose(self, frames):
        """The ears and the hair meet the work loop, so the cut is not visible."""
        count = 22
        for i in range(count):
            at = i if self.back else len(frames) - 1 - i
            for n in self.post.actor.loose:
                frames[at][0][n] = slerp(frames[at][0][n], self.frames[0][0][n], 1 - smooth(i / count))


def commute(actor, post, frames, anchor, station, back):
    """From the idle spot to the work and into its first pose, or the other way round. Pec stays on the spot."""
    home, place, yaw, high = floor(anchor), floor(station), radians(post.yaw), post.height * MM
    hand = Handover(post, frames, back)
    away = Vector((home[0] - place[0], home[1] - place[1]))
    # Beside the footstool, on the way home.
    beside = tuple(Vector(place) + away.normalized() * 225)
    heading = atan2(away.x, -away.y)
    trip = Trip(actor, place if back else home, yaw if back else 0.0, high if back else 0.0)
    if back:
        hand.start = 0.04
        trip.wait(0.42)
        if high:
            trip.wait(1.27, heading)
            trip.hop(beside, 0.0, heading, arc=34)
            trip.wait(0.16)
        if away.length > 1:
            trip.walk([home], 0.0)
        trip.wait(0.5)
    else:
        trip.wait(0.1)
        if high:
            trip.walk([beside])
            trip.wait(0.18)
            trip.hop(place, high, yaw, arc=46)
        elif away.length > 1:
            trip.walk([place], yaw)
        hand.start = max(0.08, trip.seconds - (0.0 if high else 0.3))
        trip.wait(0.72 if away.length > 1 or high else 0.85)

    def cues(track, trip):
        # The eyes go to the work first.
        side = 1 if yaw > 0 else -1
        if back:
            track.key("gaze_x", (0, 0), (0.05, side * -70), (0.7, 0), f=5)
            blink(track, 0.12, trip.seconds - 0.45)
        else:
            track.key("gaze_x", (0, 0), (0.01, side * 70 if away.length > 1 else 0), (0.5, 0), f=6)
            blink(track, 0.06, hand.start + 0.1)

    result = perform(actor, trip, cues, handover=hand)
    hand.loose(result[0])
    return *result, [hand.scale(i / FPS) for i in range(len(result[0]))]
