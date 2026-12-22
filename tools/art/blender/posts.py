"""Work at the stations: typing, painting, music, writing, play tests, and Pec's jam.

A hand that works touches its target: a fingertip on a key, the wet bristles on the canvas, the nib on the paper.
`errors` collects how far each contact misses, and stage.py stops when a miss is visible.
"""

from math import atan2, cos, pi, radians, sin, tau

import bpy
from mathutils import Matrix, Vector

from blender.acts import SIDES, breathe, lean, pose
from blender.motion import FPS, SUB, Track, blink, rot, smooth
from blender.room_parts import PPM, point
from blender.stations import STATIONS

WORK = 6.0
MM = 1000 / PPM  # one room pixel
TARGETS = ("Canvas", "Keyboard", "Audio • keyboard", "Manuscript.003", "Fire")


def hits(times, places, seconds, lift, dwell=0.045):
    """A fingertip that visits keys. Returns (place, height): it rests on a key, then goes over to the next."""
    count = len(times)

    def at(t):
        t %= seconds
        i = max((k for k in range(count) if times[k] <= t), default=-1)
        start = times[i] if i >= 0 else times[-1] - seconds
        end = times[(i + 1) % count] + (seconds if i + 1 == count else 0)
        a, b = places[i], places[(i + 1) % count]
        f = (t - start - dwell) / max(0.01, end - start - 2 * dwell)
        f = min(1.0, max(0.0, f))
        high = lift * min(1.0, (end - start) / 0.22)
        return a + (b - a) * smooth(f), high * sin(pi * f) ** 1.3

    return at


class Post:
    """One character at its station: the track, and the hook that puts its hands to work."""

    def __init__(self, actor, name, objects):
        self.actor, self.name, self.errors = actor, name, []
        self.tool = None
        self.track = Track(WORK)
        x, y, self.yaw, self.height = STATIONS.get(name, (0, 0, 0, 0))
        if name in STATIONS:
            basis = rot("Z", self.yaw).transposed()
            origin = point(x, y - 19.2, self.height)
            self.at = lambda obj, xyz: basis @ (objects[obj] @ Vector(xyz) - origin) * 1000
        getattr(self, name)()

    def hook(self, track, step, local, move, arms, feet):
        self.time = step / (FPS * SUB) % WORK
        self.work(step / (FPS * SUB), step, local, move, arms)

    def frame(self, step, foot):
        local, move, arms, feet = pose(self.track, step, self.actor, foot)
        self.hook(self.track, step, local, move, arms, feet)
        return local, move, arms, feet

    # Hands

    def press(self, local, arms, s, target, tilt=0.0, wrist=-10.0):
        """The index fingertip on a point, palm down, thumbs inside."""
        side = ".L" if s == 1 else ".R"
        across = Vector((s * 54, 0, 36)).normalized()
        for digit, angle in (("index", 32 - tilt), ("middle", 20), ("little", 13), ("thumb", 5)):
            for part, factor in (("", 1), ("_tip", 0.65)):
                local[digit + part + side] = Matrix.Rotation(radians(s * angle * factor), 3, across)
        actor = self.actor
        forward = rot("Z", s * 11) @ rot("X", wrist + tilt) @ Vector((0, -1, 0))
        back = rot("Z", s * 11) @ rot("X", wrist + tilt) @ Vector((0, 0, 1))
        hand = actor.hand(side, forward, back)

        def solve(D, H):
            goal = target - actor.fingertip(side, hand, local)
            result = actor.reach(side, goal, hand, (s, 0.18, -0.85), D, H)
            self.miss(side, result, goal, D, H)
            return result

        arms[side] = solve

    def miss(self, side, result, goal, D, H):
        a = self.actor
        upper, lower = "upper_arm" + side, "forearm" + side
        p = a.parent[upper]
        start = H[p] + D[p] @ (a.head[upper] - a.head[p])
        end = start + result[0] @ (a.head[lower] - a.head[upper]) + result[1] @ (a.head["hand" + side] - a.head[lower])
        self.errors.append(((end - goal).length, self.time))

    # Characters

    def code(self):
        """Types in bursts, stops to read the screen, finds the answer, and hits the last key with joy."""
        t = self.track
        breathe(t, self.actor, period=3.0, depth=0.7)
        lean(t, self.actor, (0, 0.4), (2.0, -1.0), (3.1, 0.7), (4.75, -0.6), (5.5, 0.4), amount=20)
        # A tune in the head: the body, the pompom and one heel keep the beat while the hands type.
        typing = lambda x: smooth(x / 0.3) * (1 - smooth((x - 1.6) / 0.3)) + smooth((x - 3.0) / 0.3) * (1 - smooth((x - 4.1) / 0.3))
        t.wave("head_x", lambda x: 4.5 * typing(x) * sin(tau * 2 * x))
        t.wave("pz", lambda x: -4 * typing(x) * sin(pi * 2 * x) ** 2)
        t.wave("heel.R", lambda x: 15 * typing(x) * sin(pi * 2 * x) ** 2)
        # Close to the screen to read, back on the heels when the answer comes.
        t.key("spine_x", (0, 3), (1.95, -7), (2.4, 14), (3.0, 7), (4.4, 10), (4.75, -7), (5.4, 3), f=1.7, z=0.65)
        t.key("spine_z", (0, 0), (0.8, 5), (1.6, -4), (3.4, 5), (4.3, -4), (4.75, 6), (5.5, 0), f=1.6)
        t.key("head_x", (0, 8), (1.95, -8), (2.5, 2), (3.0, 10), (4.4, 12), (4.8, -12), (5.4, 8), f=2.4, z=0.6)
        t.key("head_z", (0, -24), (1.0, -32), (1.9, -16), (2.5, -34), (3.1, -25), (4.8, -8), (5.45, -24), f=1.8, z=0.7)
        t.key("head_y", (0, 0), (2.0, 14), (2.6, -9), (3.05, 0), (4.8, 8), (5.4, 0), f=1.8, z=0.65)
        t.key("gaze_x", (0, 50), (1.9, 20), (2.25, 75), (2.6, 30), (3.0, 50), f=6)
        t.key("gaze_z", (0, -60), (1.9, 25), (3.0, -60), (4.9, 20), (5.5, -60), f=6)
        t.key("ear", (0, 0), (1.95, 12), (3.1, 0), (4.4, -10), (4.75, 24), (5.5, 0), f=2.4, z=0.35)
        t.key("shrug", (0, 0), (4.4, 12), (4.75, 0), f=3, z=0.6)
        t.key("pz", (0, 0), (4.45, -10), (4.72, 9), (5.0, 0), f=3.2, z=0.55)
        blink(t, 1.95, 2.8, 5.35)
        key = lambda s, dx, dy: self.at("Keyboard", (-9.9 * s - 13.2 + dx, -7 + dy, 7))
        # Two hands with their own rhythm. Both rest on the keys while Code reads.
        left = [0, .19, .33, .56, .71, .94, 1.14, 1.29, 1.55, 1.74, 3.06, 3.24, 3.45, 3.6, 3.84, 4.02, 4.2, 5.5, 5.74]
        right = [.1, .26, .45, .62, .83, 1.03, 1.2, 1.44, 1.64, 1.85, 3.15, 3.34, 3.52, 3.72, 3.93, 4.12, 4.3, 4.85, 5.6, 5.86]
        spread = [0, 2.6, -2.2, 1.1, 3.1, -3.0, .4, 2.0, -1.6, -2.8, 1.5, -.5, 2.9, -2.4, .9, 3.0, -1.0, 0, 1.8, -1.2]
        depth = [0, 1.2, -.8, .5, -1.3, 1.0, -.2, .8, -1.0, .3, -.6, 1.3, -1.1, .2, .9, -.7, .4, 0, -.9, .6]
        places = lambda s, n, o: [key(s, 0.5 * spread[(i + o) % 20], 0.6 * depth[(i + 2 * o) % 20]) for i in range(n)]
        a, b = hits(left, places(1, len(left), 0), WORK, 20), hits(right, places(-1, len(right), 7), WORK, 20)

        def work(time, step, local, move, arms):
            for s, hand in ((1, a), (-1, b)):
                place, lift = hand(time)
                # The last key: a high wind-up of one hand.
                if s == -1:
                    lift += 62 * smooth((time - 4.42) / 0.26) * (1 - smooth((time - 4.7) / 0.13))
                self.press(local, arms, s, place + Vector((0, 0, lift + 1)), tilt=lift * 0.35)

        self.work = work

    def audio(self):
        """Plays a phrase of eight bars and feels every beat. The free hand conducts."""
        t = self.track
        beat = WORK / 12
        t.wave("pz", lambda x: -9 * (1 - abs(sin(pi * x / beat))) ** 1.4)
        t.wave("head_x", lambda x: 13 + 8 * (1 - abs(sin(pi * (x - 0.05) / beat))) ** 1.4)
        t.wave("spine_y", lambda x: 3.5 * sin(pi * x / beat / 2))
        t.wave("px", lambda x: 11 * sin(pi * x / beat / 2))
        t.wave("head_y", lambda x: -5 * sin(pi * x / beat / 2 - 0.7))
        t.key("spine_x", (0, 4), (4.4, 0), (5.4, 4), f=1.2)
        t.key("head_z", (0, -39), (1.4, -30), (2.9, -44), (4.4, -22), (5.4, -39), f=1.4, z=0.75)
        t.key("gaze_x", (0, 78), (4.4, 30), (5.4, 78), f=5)
        t.key("gaze_z", (0, -60), (4.4, 0), (5.4, -60), f=5)
        t.wave("swing.L", lambda x: 24 + 15 * sin(pi * x / beat - 0.4))
        t.wave("bend.L", lambda x: 46 + 16 * sin(pi * x / beat - 1.0))
        t.key("out.L", (0, 8), (4.4, 26), (5.4, 8), f=1.6)
        t.key("ear", (0, 0), (4.4, 10), (5.4, 0), f=2.4, z=0.35)
        # Closes the eyes in the best part.
        t.key("blink", (0, 0), (4.5, 1), (5.15, 0), f=6, z=1)
        blink(t, 1.45, 3.0)
        times = [0, .5, .75, 1.0, 1.5, 1.75, 2.0, 2.5, 3.0, 3.25, 3.5, 4.0, 4.25, 4.5, 4.75, 5.0, 5.5, 5.75]
        notes = [0, 2, 4, 5, 4, 2, 3, 0, 1, 3, 5, 6, 5, 4, 3, 2, 1, -1]
        places = [self.at("Audio • keyboard", (-35.5 + 1.15 * n, -20, 75)) for n in notes]
        hand = hits(times, places, WORK, 42, dwell=0.04)

        def work(time, step, local, move, arms):
            place, lift = hand(time)
            self.press(local, arms, -1, place + Vector((0, 0, lift + 1)), tilt=lift * 0.3)

        self.work = work

    def qa(self):
        """Plays to win: leans into the turns, taps fast at the end, and allows one small fist."""
        t = self.track
        t.key("spine_x", (0, 6), (2.2, 9), (3.3, 13), (4.45, -2), (5.4, 6), f=1.8, z=0.65)
        t.key("spine_y", (0, 0), (0.5, 7), (1.2, -7), (1.9, 5), (2.6, -4), (3.2, 0), f=1.8, z=0.6)
        t.key("px", (0, 0), (0.5, 12), (1.2, -12), (1.9, 9), (2.6, -6), (3.2, 0), f=1.8, z=0.6)
        t.key("head_y", (0, 0), (0.45, 8), (1.15, -8), (1.85, 6), (2.55, -5), (3.2, 0), f=2.2, z=0.65)
        t.key("head_z", (0, 32), (4.45, 22), (5.4, 32), f=1.8)
        t.key("head_x", (0, 5), (3.2, 9), (4.4, -8), (5.3, 5), f=2.4, z=0.65)
        t.key("gaze_x", (0, -70), (0.5, -45), (1.2, -90), (1.9, -50), (2.7, -70), f=7)
        t.key("gaze_z", (0, 15), (4.4, 45), (5.3, 15), f=5)
        t.key("ear", (0, 0), (3.1, -14), (4.4, 24), (5.3, 0), f=2.6, z=0.35)
        t.key("pz", (0, 0), (3.1, -6), (4.4, 7), (4.8, 0), f=3, z=0.55)
        t.key("swing.R", (0, 16), (3.2, 24), (4.4, 74), (4.75, 52), (5.35, 16), f=2.6, z=0.65)
        t.key("bend.R", (0, 34), (4.4, 78), (4.7, 98), (5.35, 34), f=3, z=0.65)
        t.key("curl.R", (0, 0.1), (4.3, 0.75), (5.4, 0.1), f=4)
        t.key("brow", (0, 0), (3.1, -6), (4.4, 10), (5.4, 0), f=4)
        blink(t, 0.02, 3.05, 5.2)
        times = [0, .42, .66, 1.05, 1.36, 1.6, 1.98, 2.3, 2.52, 2.8, 3.0, 3.13, 3.26, 3.39, 3.52, 3.65, 3.78, 3.91, 4.08, 5.45, 5.72]
        button = self.at("Fire", (1, -3.7, 2.1))
        hand = hits(times, [button] * len(times), WORK, 26, dwell=0.035)

        def work(time, step, local, move, arms):
            place, lift = hand(time)
            self.press(local, arms, 1, place + Vector((0, 0, lift + 1)), tilt=lift * 0.35, wrist=-2)

        self.work = work

    def story(self):
        """Writes three lines, stops, looks for the word in the air, finds it and writes on."""
        t = self.track
        breathe(t, self.actor, period=3.0, depth=0.7)
        lean(t, self.actor, (0, -0.4), (3.4, 1.0), (4.5, -0.4), amount=20)
        # The body goes along each line and swings back for the next one.
        t.key("px", (0, 0), (0.45, -9), (1.08, 7), (1.6, -9), (2.28, 7), (2.75, -9), (3.35, 0), (5.3, -8), (5.8, 0), f=1.6)
        t.key("heel.L", (0, 0), (3.5, 13), (3.8, 0), (4.1, 13), (4.4, 0), f=3, z=0.8)
        t.key("spine_x", (0, 5), (3.4, -4), (4.4, 6), (5.0, 5), f=1.5, z=0.7)
        t.key("spine_z", (0, 2), (0.45, -4), (1.08, 5), (1.6, -4), (2.28, 5), (2.75, -4), (3.4, 6), (4.45, 2), (5.3, -4), (5.8, 2), f=2)
        t.key("head_x", (0, 16), (3.45, -11), (4.1, -7), (4.45, -13), (4.85, 16), f=2.0, z=0.65)
        t.key("head_z", (0, -49), (0.45, -57), (1.08, -42), (1.6, -57), (2.28, -42), (2.75, -57), (3.4, -12), (4.1, -30), (4.8, -49), (5.3, -57), (5.8, -49), f=1.8, z=0.7)
        t.key("head_y", (0, 0), (0.45, 4), (1.08, -3), (1.6, 4), (2.28, -3), (3.4, 14), (4.1, -9), (4.7, 0), f=1.5, z=0.65)
        # The strokes of the pen shake the head a little, and the quill with it.
        t.wave("head_x", lambda x: 1.3 * sin(tau * 2.5 * x) * smooth(x / 0.2) * (1 - smooth((x - 3.0) / 0.3)))
        t.key("gaze_x", (0, 98), (3.4, 40), (4.1, 85), (4.8, 98), f=6)
        t.key("gaze_z", (0, -60), (3.4, 55), (4.8, -60), f=6)
        t.key("ear", (0, 0), (3.4, -9), (4.4, 24), (5.1, 0), f=2.8, z=0.3)
        t.key("brow", (0, 0), (4.4, 9), (5.2, 0), f=4)
        # The free hand goes to the chin, then up with the idea.
        t.key("swing.L", (0, 6), (3.25, 38), (4.38, 82), (4.8, 6), f=2.4, z=0.7)
        t.key("bend.L", (0, 0), (3.25, 108), (4.38, 70), (4.8, 0), f=2.4, z=0.7)
        t.key("out.L", (0, 0), (3.25, 16), (4.38, 34), (4.8, 0), f=2.4, z=0.7)
        t.key("pz", (0, 0), (4.25, -9), (4.45, 8), (4.7, 0), f=3.4, z=0.55)
        blink(t, 1.18, 3.35, 4.75)
        lines = [(0.0, 1.05), (1.25, 2.25), (2.45, 3.3), (5.0, 5.76), (6.0, 7.05)]
        rows = [-16.0, -17.6, -19.2, -14.6, -16.0]

        def nib(time):
            for (a, b), row in zip(lines, rows):
                if a <= time <= b:
                    f = (time - a) / (b - a)
                    x = -9 + 8.2 * f
                    return Vector((x + 0.45 * sin(tau * 5.2 * time), row + 0.55 * sin(tau * 5.2 * time + 1.3), 2.5)), 0.0
            i = next(k for k, (a, _) in enumerate(lines) if a > time)
            (_, b), (a, _) = lines[i - 1], lines[i]
            f = (time - b) / (a - b)
            start, end = Vector((-0.8, rows[i - 1], 2.5)), Vector((-9, rows[i], 2.5))
            think = a - b > 1
            lift = (13 if think else 3.2) * (smooth(f * (4 if think else 2.4)) * (1 - smooth((f - (0.78 if think else 0.6)) / (0.22 if think else 0.4))))
            return start.lerp(end, smooth(f)), lift

        self.nib, self.tool = [], True

        def work(time, step, local, move, arms):
            time = time % WORK
            place, lift = nib(time)
            tip = self.at("Manuscript.003", place) + Vector((0, 0.55 * max(0, lift - 3.2), lift)) * MM
            wobble = 5 * sin(tau * 5.2 * time) * (lift < 0.1)
            angle = rot("Y", -16 + wobble + lift * 0.9) @ rot("X", -39 - lift * 0.8)
            across = Vector((-54, 0, 36)).normalized()
            for digit, bend in (("index", 56), ("middle", 55), ("little", 45), ("thumb", 48)):
                local[digit + ".R"] = Matrix.Rotation(radians(-bend), 3, across)
                local[digit + "_tip.R"] = Matrix.Rotation(radians(-58), 3, across)
            down = rot("Z", -177) @ rot("X", -18)
            hand = down @ self.actor.palm[".R"].inverted()
            goal = tip + (angle @ Vector((0, 0, 10)) - down @ Vector((1, 11, -2))) * MM
            if step % SUB == 0:
                self.nib.append((step // SUB, tip, angle))

            def solve(D, H):
                result = self.actor.reach(".R", goal, hand, (-1, 0.18, -0.85), D, H)
                self.miss(".R", result, goal, D, H)
                return result

            arms[".R"] = solve

        self.work = work

    def art(self):
        """Three strokes and two dabs, then a step back with the head on one side: is it good? Almost."""
        t = self.track
        breathe(t, self.actor, period=3.0, depth=0.7)
        lean(t, self.actor, (0, 0.3), (1.2, -0.4), (2.5, 0.5), (3.4, -1), (4.4, 0.3), amount=18)
        t.key("spine_x", (0, 4), (0.8, 7), (1.6, 4), (2.6, 7), (3.45, -7), (4.45, 4), f=1.7, z=0.75)
        t.key("spine_z", (0, 0), (0.5, 4), (1.3, -3), (2.2, 3), (3.4, 0), f=1.6)
        t.key("head_x", (0, 5), (3.4, -4), (4.3, 2), (5.0, 5), f=1.9)
        t.key("head_y", (0, 0), (0.9, 5), (1.8, -4), (3.5, 13), (4.3, -12), (5.0, 0), f=1.7, z=0.7)
        t.key("head_z", (0, 0), (0.6, 5), (1.5, -4), (2.6, 4), (3.5, -6), (4.3, 6), (5.1, 0), f=1.6)
        t.key("gaze_x", (0, 0), (0.5, 24), (1.4, -24), (3.4, -30), (4.2, 34), (5.0, 0), f=6)
        t.key("gaze_z", (0, -40), (3.4, 20), (5.0, -40), f=6)
        t.key("ear", (0, 0), (3.5, 8), (5.0, 0), f=2.2, z=0.35)
        t.key("py", (0, 0), (3.4, 16), (4.45, 0), f=1.8)
        blink(t, 1.55, 3.3, 4.2, 5.2)
        actor = self.actor
        brush = bpy.context.scene.objects["Art_Prop_Brush"].evaluated_get(bpy.context.evaluated_depsgraph_get())
        D, H, _ = actor.solve({}, {}, {}, {}, None, 1)
        start = D["hand.R"]
        axis = D["brush"] @ (actor.tail["brush"] - actor.head["brush"]).normalized()
        self.grip = [start.inverted() @ (brush.matrix_world @ v.co * 1000 - H["hand.R"]) for v in brush.data.vertices]
        axis = start.inverted() @ axis
        tip = max(self.grip, key=axis.dot)
        normal = (self.at("Canvas", (0, -1, 0)) - self.at("Canvas", (0, 0, 0))).normalized()
        digits = [*actor.digits[".L"], *actor.digits[".R"]]
        # (time, x, z, distance to the canvas), in canvas pixels
        marks = [(0, 24.5, -12, 0), (0.62, 30, -20, 0), (0.86, 27, -12, 7), (1.08, 26.2, -11.5, 0), (1.62, 31.5, -18, 0),
                 (1.84, 29, -14, 7), (2.04, 25, -15.5, 0), (2.5, 29.5, -21, 0), (2.62, 29, -18, 5), (2.74, 28.5, -17, 0),
                 (2.86, 28, -17, 5), (2.98, 27, -16, 0), (3.45, 24, -14, 17), (4.5, 26, -15, 16), (5.2, 25.5, -12, 0),
                 (5.72, 29.5, -19, 0), (5.86, 27, -15, 6), (6.0, 24.5, -12, 0)]

        def stroke(time):
            i = max(k for k in range(len(marks) - 1) if marks[k][0] <= time)
            a, b = marks[i], marks[i + 1]
            f = smooth((time - a[0]) / (b[0] - a[0]))
            return [p + (q - p) * f for p, q in zip(a[1:], b[1:])]

        def work(time, step, local, move, arms):
            local.update({n: actor.base[n] for n in digits})
            move.update({n: actor.shift[n] for n in digits})
            x, z, away = stroke(time % WORK)
            wet = self.at("Canvas", (x, -7.5, z)) + normal * away * MM

            def paint(D, H):
                p = actor.parent["upper_arm.R"]
                shoulder = H[p] + D[p] @ (actor.head["upper_arm.R"] - actor.head[p])
                direction = wet - shoulder
                hand = (start @ tip).rotation_difference(direction).to_matrix() @ start
                along = direction.normalized()
                out = along.cross(hand @ axis)
                into = along.cross(-normal)
                hand = Matrix.Rotation(atan2(along.dot(out.cross(into)), out.dot(into)), 3, along) @ hand
                goal = wet - hand @ tip
                result = actor.reach(".R", goal, hand, (-1, 0.18, -0.85), D, H)
                if away < 0.5:  # in the air a short arm is not visible
                    self.miss(".R", result, goal, D, H)
                return result

            def palette(D, H):
                chest = D["chest"] @ actor.base["shoulder.L"]
                a = chest @ rot("X", 2.5 * sin(tau * time / 3)) @ actor.base["upper_arm.L"]
                b = a @ actor.base["forearm.L"]
                return a, b, b @ actor.base["hand.L"]

            arms[".R"], arms[".L"] = paint, palette

        t.wave("keep_shoulders", lambda x: 1.0)
        self.work = work

    def producer(self):
        """Stirs the jam, smells it, smiles, and goes on: slow circles, then a few fast ones."""
        t = self.track
        breathe(t, self.actor, period=3.0, depth=0.9)
        lean(t, self.actor, (0, 0.5), (1.6, -0.5), (3.3, 0.6), (4.8, 0.5), amount=16)
        t.key("head_x", (0, 10), (3.0, 15), (3.9, -7), (4.9, 10), f=1.7, z=0.7)
        t.key("head_y", (0, 0), (0.8, 4), (2.0, -4), (3.9, 7), (4.9, 0), f=1.4)
        t.key("head_z", (0, 0), (1.0, 5), (2.2, -3), (3.9, 9), (4.9, 0), f=1.5)
        t.key("gaze_x", (0, 60), (3.9, 20), (4.9, 60), f=5)
        t.key("gaze_z", (0, -195), (3.85, 12), (4.85, -195), f=5)
        t.key("spine_x", (0, 1), (2.9, 7), (3.8, -3), (4.9, 1), f=1.6, z=0.7)
        t.key("ear", (0, 0), (3.0, 7), (3.9, 13), (4.9, 0), f=2.4, z=0.35)
        t.key("brow", (0, 0), (3.8, 8), (4.9, 0), f=4)
        # Eyes closed for the smell.
        t.key("blink", (0, 0), (3.0, 1), (3.62, 0), f=6, z=1)
        blink(t, 1.3, 4.8)
        # The angle of the spoon: 5 turns, slower while Pec smells the jam.
        turns = lambda x: x / WORK * 5 + 0.55 * sin(tau * x / WORK) / tau * 2
        t.wave("px", lambda x: 5 * sin(tau * turns(x) + 1.2))
        t.wave("chest_z", lambda x: 4 * sin(tau * turns(x)))
        actor = self.actor
        jar_rest = actor.head["jar"]

        def work(time, step, local, move, arms):
            a = tau * turns(time % WORK)
            jar = Vector((43, -272, 386))
            move["jar"] = jar - jar_rest
            local["jar"] = rot("Y", 1.5 * sin(a))
            bowl = jar + Vector((12 + 16 * cos(a), -5 + 9 * sin(a), 13))
            angle = rot("Y", -34 - 6 * cos(a)) @ rot("X", -18 + 2 * sin(a))
            centre = bowl + angle @ Vector((0, 0, 160))
            wrist_angle = angle @ rot("Z", 21)
            wrist = centre - wrist_angle @ Vector((45, -51, 10))
            local["spoon"] = angle
            move["spoon"] = centre - actor.head["spoon"]
            grips = {".L": rot("Z", -21) @ rot("X", 32) @ Matrix(((0, 0, 1), (0, -1, 0), (-1, 0, 0))),
                     ".R": wrist_angle @ Matrix(((0, 0, -1), (0, -1, 0), (-1, 0, 0)))}
            goals = {".L": Vector((148, -173, 441)), ".R": wrist}
            # The jar and the spoon hang on the chest bone, so the hands work in the space of the chest.
            for s, side in SIDES:
                local["shoulder" + side] = rot("Z", -s * 40)
                move["shoulder" + side] = Vector((s * (22 if s > 0 else 47), -16, 0))
                for n in actor.digits[side]:
                    local[n], move[n] = actor.base[n], actor.shift[n]

                def solve(D, H, s=s, side=side):
                    chest = lambda p: H["chest"] + D["chest"] @ (p - actor.head["chest"])
                    hand = D["chest"] @ grips[side] @ actor.palm[side].inverted()
                    goal = chest(goals[side])
                    result = actor.reach(side, goal, hand, D["chest"] @ Vector((s, 0.25, -0.1)), D, H)
                    self.miss(side, result, goal, D, H)
                    return result

                arms[side] = solve

        self.work = work
