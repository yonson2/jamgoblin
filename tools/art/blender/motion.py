"""The motion system of the studio cast: one solver for the six rigs (see tools/art/README.md, "Motion").

An act gives the solver body poses as cues over time. `follow` turns a cue into motion with weight: it starts
late, overshoots and settles. The solver then places the feet, bends the knees, moves the arms and simulates
the loose parts (ears, hair, hats, cloth) from the acceleration of the body. Every length is in millimetres,
in the space of the rig: the character faces -Y and its left side is +X.
"""

from math import atan2, exp, pi, radians, sqrt, tau

import bpy
from mathutils import Matrix, Vector

FPS = 60
SUB = 2  # solver steps in one frame
I3 = Matrix.Identity(3)
SIDES = ((1, ".L"), (-1, ".R"))
DIGITS = ("thumb", "index", "middle", "little")


def rot(axis, degrees):
    return Matrix.Rotation(radians(degrees), 3, axis)


def smooth(x):
    x = min(1.0, max(0.0, x))
    return x * x * x * (x * (6 * x - 15) + 10)


def mix(a, b, f):
    return a + (b - a) * f


def slerp(a, b, f):
    """Between two rotation matrices, the left hand's mirrored ones included."""
    if f <= 0:
        return a
    if f >= 1:
        return b
    return a.to_quaternion().slerp(b.to_quaternion(), f).to_matrix()


def cue(keys, seconds, loop, ramp=0.16):
    """Steps through (time, value) keys. A short ramp keeps the speed of the target finite."""
    keys = sorted(keys)

    def at(t):
        if loop:
            t %= seconds
        value = keys[-1][1] if loop else keys[0][1]
        for start, goal in keys:
            if t < start:
                break
            value = mix(value, goal, smooth((t - start) / ramp))
        return value

    return at


def follow(at, seconds, loop, f=1.6, z=0.75, r=0.0):
    """A second-order system behind a cue. f: speed in Hz. z: below 1 it overshoots. r: below 0 it anticipates."""
    k1, k2, k3 = z / (pi * f), 1 / (tau * f) ** 2, r * z / (tau * f)
    dt = 1 / (FPS * SUB)
    count = round(seconds * FPS) * SUB
    x = at(0)
    y, v, last = x, x * 0, x
    out = []
    for lap in range(3 if loop else 1):
        out = []
        for i in range(count + 1):
            x = at(i * dt)
            speed = (x - last) / dt
            last = x
            out.append(y)
            y = y + v * dt
            v = v + (x + speed * k3 - y - v * k1) * (dt / max(k2, dt * dt / 2 + dt * k1 / 2, dt * k1))
    return out


class Track(dict):
    """Channels of an act: name -> a list with one value for each solver step."""

    def __init__(self, seconds, loop=True):
        super().__init__()
        self.seconds, self.loop = seconds, loop
        self.steps = round(seconds * FPS) * SUB

    def key(self, name, *keys, **spring):
        """Adds a filtered cue to a channel. Two cues on one channel add up."""
        self.put(name, follow(cue(keys, self.seconds, self.loop), self.seconds, self.loop, **spring))

    def wave(self, name, function):
        self.put(name, [function(i / (FPS * SUB)) for i in range(self.steps + 1)])

    def put(self, name, values):
        old = self.get(name)
        self[name] = [a + b for a, b in zip(old, values)] if old else list(values)

    def at(self, name, step, default=0.0):
        values = self.get(name)
        return values[min(step, len(values) - 1)] if values else default


def blink(track, *times):
    """Lids close fast and open slower."""
    track.wave("blink", lambda t: max(smooth((t - x) / 0.075) * (1 - smooth((t - x - 0.105) / 0.17)) for x in times))


# Loose parts: frequency in Hz, damping, how much of the body's acceleration they feel, and the limit in degrees.
LOOSE = {
    "ear_1": (3.4, 0.30, 0.42, 16), "ear_2": (2.7, 0.24, 0.42, 20), "ear_3": (2.3, 0.22, 0.42, 24),
    "hair": (3.2, 0.28, 0.30, 9), "fringe": (3.4, 0.28, 0.35, 11), "crest": (3.0, 0.26, 0.40, 13),
    "nape": (2.8, 0.28, 0.25, 8), "beret": (3.0, 0.32, 0.22, 7), "pompom": (3.1, 0.18, 0.60, 22),
    "bun": (3.6, 0.28, 0.25, 7), "quill": (3.8, 0.16, 0.20, 6), "curl": (2.6, 0.20, 0.45, 18),
    "beard": (3.2, 0.24, 0.35, 12), "scarf": (1.7, 0.24, 0.45, 13), "pocket": (3.4, 0.35, 0.20, 5),
    "headband": (3.6, 0.30, 0.18, 4), "cup": (3.0, 0.24, 0.30, 7), "tie": (2.8, 0.30, 0.25, 8),
    "ribbon": (2.4, 0.22, 0.45, 18), "jam_3": (2.2, 0.16, 0.55, 24),
}


class Actor:
    """A rig at rest, with a forward solver that needs no Blender update."""

    def __init__(self, rig, action):
        self.rig, self.pose = rig, rig.pose.bones
        use(rig, action)
        bpy.context.scene.frame_set(0)
        self.order, self.parent, self.head, self.tail, self.basis = [], {}, {}, {}, {}
        self.base, self.shift = {}, {}
        for bone in rig.data.bones:  # parents come first
            n = bone.name
            self.order.append(n)
            self.parent[n] = bone.parent.name if bone.parent else None
            self.head[n], self.tail[n] = bone.head_local * 1000, bone.tail_local * 1000
            self.basis[n] = bone.matrix_local.to_3x3()
            pose = self.pose[n]
            pose.rotation_mode = "QUATERNION"
            b = self.basis[n]
            self.base[n] = b @ pose.rotation_quaternion.to_matrix() @ b.inverted()
            self.shift[n] = b @ pose.location * 1000
        self.loose = {}
        for n in self.order:
            stem = n.removesuffix(".L").removesuffix(".R")
            if stem in LOOSE:
                self.loose[n] = LOOSE[stem]
        self.thigh, self.shin = ((self.tail[n] - self.head[n]).length for n in ("thigh.L", "shin.L"))
        self.shin = (self.head["foot.L"] - self.head["shin.L"]).length
        self.span = self.thigh + self.shin
        self.palm, self.twist = {}, {}
        self.digits = {side: [n for n in self.order if n.endswith(side) and n.split("_")[0].split(".")[0] in DIGITS] for _, side in SIDES}
        for s, side in SIDES:
            u = Vector((s * 54, 0, 36)).normalized()
            v = Vector((s * 36, 0, -54)).normalized()
            self.palm[side] = Matrix((u, v, Vector((0, -1, 0)))).transposed()

    def hand(self, side, fingers, back):
        """The hand rotation that points the fingers and the back of the hand in the given directions."""
        fingers = Vector(fingers).normalized()
        back = Vector(back)
        back = (back - fingers * back.dot(fingers)).normalized()
        pinky = back.cross(fingers) if side == ".L" else fingers.cross(back)
        return Matrix((pinky, fingers, back)).transposed() @ self.palm[side].inverted()

    def solve(self, local, move, arms, feet, springs, dt):
        """Rotations and head positions of every bone in rig space.

        local, move: rotation and offset of a bone relative to its parent, in rig axes. arms: side -> a function
        that gets (D, H) down to the shoulder and returns the three arm rotations. feet: side -> (ankle, rotation).
        """
        D, H, R = {}, {}, {}
        for n in self.order:
            p = self.parent[n]
            pd = D[p] if p else I3
            H[n] = (H[p] + pd @ (self.head[n] - self.head[p]) if p else self.head[n].copy()) + pd @ move.get(n, self.shift[n])
            side = n[-2:]
            stem = n[:-2]
            if n in R:
                pass
            elif stem == "upper_arm" and side in arms:
                upper, lower, hand = arms[side](D, H)
                R[n] = pd.inverted() @ upper
                R["forearm" + side] = upper.inverted() @ lower
                R["hand" + side] = lower.inverted() @ hand
            elif stem == "thigh" and side in feet:
                self.leg(side, feet[side], pd, H[n], R)
            elif n in self.loose and springs is not None:
                R[n] = self.swing(n, pd, H[n], springs, dt) @ local.get(n, self.base[n])
            else:
                R[n] = local.get(n, self.base[n])
            D[n] = pd @ R[n]
        return D, H, R

    def place(self, bone, R, M):
        """Where a solved frame has a bone: its rotation and its head."""
        if bone is None:
            return I3, Vector()
        p = self.parent[bone]
        D, H = self.place(p, R, M)
        head = H + D @ (self.head[bone] - (self.head[p] if p else Vector()) + M.get(bone, self.shift[bone]))
        return D @ R[bone], head

    def leg(self, side, foot, hips, start, R):
        goal, turned = foot
        target = goal - start
        a, b = self.thigh, self.shin
        reach = min(target.length, (a + b) * 0.9998)
        target = target.normalized() * reach
        middle = (reach * reach + a * a - b * b) / (2 * reach)
        # The knee points where the foot points.
        pole = turned @ Vector((0, -1, 0))
        pole.z = 0
        bend = target.cross(pole).cross(target).normalized()
        knee = target.normalized() * middle + bend * sqrt(max(0, a * a - middle * middle))
        rest_a = self.head["shin" + side] - self.head["thigh" + side]
        rest_b = self.head["foot" + side] - self.head["shin" + side]
        upper = rest_a.rotation_difference(knee).to_matrix()
        lower = rest_b.rotation_difference(target - knee).to_matrix()
        R["thigh" + side] = hips.inverted() @ upper
        R["shin" + side] = upper.inverted() @ lower
        R["foot" + side] = lower.inverted() @ turned

    def swing(self, n, parent, head, springs, dt):
        """A loose part lags behind the point that carries it."""
        f, z, gain, limit = self.loose[n]
        along = parent @ (self.tail[n] - self.head[n])
        point = head + along
        state = springs.setdefault(n, {"p": point, "v": Vector(), "a": Vector(), "w": Vector()})
        velocity = (point - state["p"]) / dt
        push = (velocity - state["v"]) / dt
        state["p"], state["v"] = point, velocity
        if push.length > 60000:
            push = push.normalized() * 60000
        torque = parent.inverted() @ along.cross(push * -gain) / along.length_squared
        w = tau * f
        # The first steps of a simulation only find the speed.
        if state.setdefault("n", 0) < 3:
            state["n"] += 1
        else:
            state["w"] += (torque - state["a"] * w * w - state["w"] * 2 * z * w) * dt
            state["a"] += state["w"] * dt
        angle = state["a"].length
        top = radians(limit)
        if angle < 1e-6:
            return I3
        shown = top * (1 - exp(-angle / top))
        return Matrix.Rotation(shown, 3, state["a"])

    def reach(self, side, wrist, hand, elbow, D, H, task="work"):
        """Two links from the posed shoulder to a wrist. The elbow points to `elbow`. Returns rig rotations.

        A task remembers its last twist of the forearm, so that the twist does not jump by a full turn.
        """
        upper, lower = "upper_arm" + side, "forearm" + side
        rest_a = self.head[lower] - self.head[upper]
        rest_b = self.head["hand" + side] - self.head[lower]
        shoulder = self.parent[upper]
        start = H[shoulder] + D[shoulder] @ (self.head[upper] - self.head[shoulder])
        target = wrist - start
        a, b = rest_a.length, rest_b.length
        span = min(target.length, (a + b) * 0.998)
        target = target.normalized() * max(span, abs(a - b) + 1)
        span = target.length
        middle = (span * span + a * a - b * b) / (2 * span)
        out = target.cross(Vector(elbow)).cross(target).normalized()
        joint = target.normalized() * middle + out * sqrt(max(0, a * a - middle * middle))
        arm = rest_a.rotation_difference(joint).to_matrix()
        fore = rest_b.rotation_difference(target - joint).to_matrix()
        axis = rest_b.normalized()
        twist = (fore.inverted() @ hand).to_quaternion()
        angle = 2 * atan2(axis.dot(Vector(twist[1:])), twist.w)
        last = self.twist.get((side, task), 0.0)
        angle = last + (angle - last + pi) % tau - pi
        self.twist[side, task] = angle
        return arm, fore @ Matrix.Rotation(angle * 0.7, 3, axis), hand

    def fingertip(self, side, hand, local, digit="index"):
        """From the wrist to the tip of a finger, for a hand rotation in rig space."""
        base, tip = digit + side, digit + "_tip" + side
        a = local.get(base, self.base[base])
        b = local.get(tip, self.base[tip])
        first = self.head[base] - self.head["hand" + side]
        second = self.head[tip] - self.head[base]
        third = self.tail[tip] - self.head[tip]
        return hand @ (first + a @ (second + b @ third))


def use(rig, action):
    data = rig.animation_data or rig.animation_data_create()
    data.action = action
    if getattr(action, "slots", None):
        data.action_slot = action.slots[0]


def relaxed(actor, side, s, *, adduct=2, swing=0.0, bend=20.0, twist=(28, 22), hang=12.0, out=0.0):
    """A hanging arm. swing: forward. bend: the elbow. out: away from the body. Angles in degrees."""
    along = Vector((s * 36, 0, -54)).normalized()
    across = Vector((s * 54, 0, 36)).normalized()
    upper = rot("X", 8 - swing) @ rot("Y", s * (adduct - out))
    lower = upper @ Matrix.Rotation(radians(-s * bend), 3, across) @ Matrix.Rotation(radians(-s * twist[0]), 3, along)
    hand = rot("Y", s * hang) @ lower @ Matrix.Rotation(radians(-s * twist[1]), 3, along)
    return upper, lower, hand


def curl(actor, local, side, s, amount, point=0.0):
    """Bends the fingers. 0 is flat, 1 is a fist. The little finger leads a little. point: only the index is straight."""
    across = Vector((s * 54, 0, 36)).normalized()
    for digit, base, tip in (("index", 62, 70), ("middle", 68, 74), ("little", 74, 78), ("thumb", 30, 38)):
        if digit + side in actor.basis:
            f = min(1.0, amount * {"index": 0.85, "middle": 1.0, "little": 1.15, "thumb": 0.8}[digit])
            f = mix(f, 0.06 if digit == "index" else 0.85, point)
            local[digit + side] = Matrix.Rotation(radians(s * base * f), 3, across)
            local[digit + "_tip" + side] = Matrix.Rotation(radians(s * tip * f), 3, across)


class Foot:
    """Where a sole is: position in rig or path space, heading, and the roll over the heel or the ball."""

    def __init__(self, actor):
        self.actor = actor

    def ankle(self, side, place, yaw, pitch=0.0, lift=0.0):
        """pitch > 0 lifts the heel over the ball of the foot, pitch < 0 lifts the toes over the heel."""
        a = self.actor
        rest = a.head["foot" + side]
        length = (a.tail["foot" + side] - rest).length
        pivot = Vector((0, -length * 0.55, -rest.z)) if pitch > 0 else Vector((0, length * 0.22, -rest.z))
        turned = Matrix.Rotation(yaw, 3, "Z") @ rot("X", pitch)
        back = Matrix.Rotation(yaw, 3, "Z") @ pivot - turned @ pivot
        return Vector((place.x, place.y, rest.z + lift)) + back, turned


def quiet(actor, frames, start=True, end=True, count=16):
    """The ears and the hair come to rest at the ends of a clip, so that every clip can follow every other one."""
    for i in range(count):
        for used, at in ((start, i), (end, len(frames) - 1 - i)):
            if used:
                R = frames[at][0]
                for n in actor.loose:
                    rest = I3 if n.startswith(("ear_1", "ear_2")) else actor.base[n]
                    R[n] = slerp(R[n], rest, 1 - smooth(i / count))


TOOLS = ("brush", "palette", "jar", "spoon")


def write(actor, action, frames, scales=()):
    """Keys the solved frames: a list of (R, M, blink) with rig-axis rotations and offsets for every bone.

    scales: the size of the tools in the hands for each frame, when they come out or go away.
    """
    pose = actor.pose
    use(actor.rig, action)
    for layer in action.layers:
        for strip in layer.strips:
            for bag in strip.channelbags:
                for curve in list(bag.fcurves):
                    if scales or not curve.data_path.endswith("scale"):
                        bag.fcurves.remove(curve)
    last = {}
    for frame, (R, M, lids) in enumerate(frames):
        for n in actor.order:
            b = actor.basis[n]
            q = (b.inverted() @ R[n] @ b).to_quaternion()
            if n in last and last[n].dot(q) < 0:
                q.negate()
            last[n] = q
            bone = pose[n]
            bone.rotation_quaternion = q
            bone.keyframe_insert("rotation_quaternion", frame=frame, group=n)
            if n in M or frame == 0:
                bone.location = b.inverted() @ (M.get(n, actor.shift[n]) / 1000)
                bone.keyframe_insert("location", frame=frame, group=n)
        for n in TOOLS:
            if scales and n in actor.basis:
                pose[n].scale = (scales[frame],) * 3
                pose[n].keyframe_insert("scale", frame=frame, group=n)
        for _, side in SIDES:
            eye = pose["pupil" + side]
            eye["Blink"] = float(lids)
            eye.keyframe_insert('["Blink"]', frame=frame, group=eye.name)
