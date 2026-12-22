"""Walks: the root follows a path with a soft start and stop, and the feet are planted ahead of it.

A step is planned from the root, not the other way round: a foot lands where the body will be in the middle of
the next stance. So long and short legs, turns on the spot and curves all come from the same rule. A hop goes
to or from a footstool. Path positions are millimetres on the floor, with +Y away from the viewer.
"""

from math import atan2, ceil, pi, sin, tau

from mathutils import Matrix, Vector

from blender.acts import cushion, pose
from blender.motion import FPS, SIDES, SUB, Foot, Track, follow, smooth

STEP = 1 / (FPS * SUB)
GRAVITY = 3600.0
TURN = 4.4  # radians a second


def turned(angle):
    return Matrix.Rotation(angle, 3, "Z")


def nearest(angle, to):
    """The same heading, less than half a turn from another one."""
    return to + (angle - to + pi) % tau - pi


class Trip:
    """A timeline of the root: walk, wait and hop parts, one after the other."""

    def __init__(self, actor, place, yaw=0.0, height=0.0):
        self.actor = actor
        self.root = [(Vector((*place, 0)), yaw)]
        self.height = [height]
        self.air = []  # (first step, last step)
        self.walks = []
        self.pace = 1.0
        self.k = actor.span / 155  # Pec is 1

    @property
    def now(self):
        return len(self.root) - 1

    @property
    def seconds(self):
        return self.now * STEP

    def wait(self, seconds, yaw=None):
        place, old = self.root[-1]
        new = old if yaw is None else nearest(yaw, old)
        count = round(seconds / STEP)
        start = self.now
        for i in range(1, count + 1):
            f = i / count
            self.root.append((place.copy(), old + (new - old) * f * f * (3 - 2 * f)))
            self.height.append(self.height[-1])
        if abs(new - old) > 0.05:
            self.walks.append((start, self.now))

    def walk(self, points, yaw=None, speed=1.0):
        """Goes through the points. The heading looks ahead on the path, and turns to `yaw` at the end."""
        place, old = self.root[-1]
        line = [place.copy()] + [Vector((*p, 0)) for p in points]
        # Round the corners: sample the line, then average each sample with its neighbours.
        dense = []
        for a, b in zip(line, line[1:]):
            n = max(1, ceil((b - a).length / 8))
            dense += [a.lerp(b, i / n) for i in range(n)]
        dense.append(line[-1])
        for _ in range(14):
            dense = [dense[0]] + [(a + b * 2 + c) / 4 for a, b, c in zip(dense, dense[1:], dense[2:])] + [dense[-1]]
        length = [0.0]
        for a, b in zip(dense, dense[1:]):
            length.append(length[-1] + (b - a).length)

        def along(d):
            d = min(max(d, 0.0), length[-1])
            lo, hi = 0, len(length) - 1
            while hi - lo > 1:
                mid = (lo + hi) // 2
                lo, hi = (mid, hi) if length[mid] <= d else (lo, mid)
            return dense[lo].lerp(dense[hi], (d - length[lo]) / max(1e-6, length[hi] - length[lo]))

        self.pace = max(self.pace, speed)
        cruise = 250 * self.k**0.62 * speed + 115  # mm a second
        total = length[-1]
        speedup = 0.42
        first = along(min(60.0, total)) - along(0)
        heading = nearest(atan2(first.x, -first.y), old)
        # A turn of almost half a circle goes through the front: the viewer sees the face.
        if abs(heading - old) > 2.3 and abs(heading) > 2.3 > abs(old) > 0.3:
            heading -= tau * (1 if heading > 0 else -1)
        turn_in = min(0.5, abs(heading - old) / 4.2)
        moving = total / cruise + speedup
        last = along(total) - along(total - min(60.0, total))
        final = nearest(atan2(last.x, -last.y), heading)
        goal = final if yaw is None else yaw
        turn_out = min(0.55, abs(nearest(goal, final) - final) / 4.0)
        count = ceil((turn_in * 0.75 + moving + turn_out * 0.75) / STEP)
        start = self.now
        angle, want = old, heading
        speed_now = 0.0
        for i in range(1, count + 1):
            t = i * STEP - turn_in * 0.75
            d = self.distance(t, total, cruise, speedup)
            here = along(d)
            ahead = along(d + 55)
            behind = along(d - 25)
            way = ahead - behind
            if t > moving - speedup * 0.75:
                want = nearest(goal, want)
            elif way.length > 1:
                want = nearest(atan2(way.x, -way.y), want)
            # The body turns as fast as a body can: it speeds up, and slows down before the goal.
            rate = max(-TURN, min(TURN, (want - angle) * 7))
            speed_now += (rate - speed_now) * min(1, STEP * 13)
            angle += speed_now * STEP
            self.root.append((here, angle))
            self.height.append(self.height[-1])
        while abs(nearest(goal, angle) - angle) > 0.004 or abs(speed_now) > 0.03:
            rate = max(-TURN, min(TURN, (nearest(goal, angle) - angle) * 7))
            speed_now += (rate - speed_now) * min(1, STEP * 13)
            angle += speed_now * STEP
            self.root.append((self.root[-1][0].copy(), angle))
            self.height.append(self.height[-1])
        self.root[-1] = (self.root[-1][0], nearest(goal, angle))
        self.walks.append((start, self.now))

    @staticmethod
    def distance(t, total, cruise, ease):
        """Distance after t seconds, with the speed eased in and out."""
        moving = total / cruise + ease
        t = min(max(t, 0.0), moving)
        ramp = lambda x: ease * ((x / ease) - sin(pi * x / ease) / pi) / 2
        if t < ease:
            d = ramp(t)
        elif t < moving - ease:
            d = ease / 2 + (t - ease)
        else:
            d = (moving - ease) - ramp(moving - t)
        return d / (moving - ease) * total if moving > 2 * ease else smooth(t / moving) * total

    def hop(self, place, height, yaw=None, arc=60.0):
        """Crouch, jump and land. The wind-up and the landing are cues in `motion`."""
        self.wait(0.24)
        start, old = self.root[-1]
        new = old if yaw is None else nearest(yaw, old)
        low, end = self.height[-1], Vector((*place, 0))
        top = max(low, height) + arc
        up, down = (2 * (top - low) / GRAVITY) ** 0.5, (2 * (top - height) / GRAVITY) ** 0.5
        count = round((up + down) / STEP)
        first = self.now
        for i in range(1, count + 1):
            t = i / count * (up + down)
            f = i / count
            self.root.append((start.lerp(end, f * f * (3 - 2 * f)), old + (new - old) * smooth(f)))
            self.height.append(top - GRAVITY * (t - up) ** 2 / 2)
        self.height[-1] = height
        self.air.append((first, self.now, GRAVITY * up, GRAVITY * down))

    # Feet

    def plants(self):
        """For each solver step and side: (place, yaw, pitch, lift) in path space."""
        actor = self.actor
        home = {side: Vector((actor.head["foot" + side].x, actor.head["foot" + side].y, 0)) for _, side in SIDES}

        def at(step, side):
            place, yaw = self.root[min(max(step, 0), self.now)]
            return place + turned(yaw) @ home[side], yaw

        beat = round(0.30 * self.k**0.28 / self.pace**0.45 / STEP)  # from one landing to the next
        swing = round(beat * 0.82)
        state = {side: at(0, side) for _, side in SIDES}
        swings = {side: [] for _, side in SIDES}
        for start, end in self.walks:
            # The first step goes to the side of the turn, so the legs do not cross.
            ahead = self.root[min(start + 2 * beat, self.now)]
            side = ".L" if ahead[1] - self.root[start][1] >= 0 else ".R"
            t = start
            still = 0
            while still < 2 and t < self.now + 4 * beat:
                land = t + swing
                goal = at(min(land + round(0.62 * beat), end), side)
                far = (goal[0] - state[side][0]).length + abs(goal[1] - state[side][1]) * 60
                if far > 3:
                    swings[side].append((t, land, state[side], goal))
                    state[side] = goal
                    still = 0
                    t += beat
                else:
                    still += 1
                side = ".R" if side == ".L" else ".L"
            if t + swing - beat > self.now:
                self.hold(t + swing - beat - self.now)
            for a, b, *_ in self.air:
                if a >= end:
                    if t + swing - beat > a:
                        raise SystemExit(f"a step lands {t + swing - beat - a} solver steps after the start of a hop")
                    state = {s: at(b, s) for _, s in SIDES}
                    break
        length = {side: (actor.tail["foot" + side] - actor.head["foot" + side]).length for _, side in SIDES}
        out = []
        for step in range(self.now + 1):
            frame = {}
            for _, side in SIDES:
                frame[side] = self.sole(step, side, swings[side], at, beat, length[side])
            out.append(frame)
        self.swings, self.beat = swings, beat
        return out

    def hold(self, steps):
        for _ in range(steps):
            self.root.append((self.root[-1][0].copy(), self.root[-1][1]))
            self.height.append(self.height[-1])

    def sole(self, step, side, swings, at, beat, length):
        for a, b, *_ in self.air:
            if a <= step <= b:
                place, yaw = at(step, side)
                f = (step - a) / (b - a)
                return place, yaw, 34 * (1 - smooth(f * 2.2)) - 10 * smooth(f * 2 - 0.8) * (1 - smooth(f * 8 - 7)), self.height[step]
        floor = self.height[step]
        place, yaw = at(0, side)
        for a, b, *_ in self.air:
            if step > b:
                place, yaw = at(b, side)
        pitch, lift = 0.0, 0.0
        for t0, t1, old, new in swings:
            if any(a >= t0 and step > b for a, b, *_ in self.air):
                continue
            size = min(1.0, (new[0] - old[0]).length / (0.75 * self.actor.span))
            rise = round(beat * 0.34)
            if step < t0 - rise:
                break
            if step < t0:
                # Heel off: the body is already past this foot.
                place, yaw = old
                pitch = 24 * size * smooth((step - t0 + rise) / rise)
            elif step <= t1:
                f = (step - t0) / (t1 - t0)
                glide = f * f * (3 - 2 * f)
                place = old[0].lerp(new[0], glide)
                yaw = old[1] + (new[1] - old[1]) * smooth(f)
                lift = (10 + 19 * size) * self.k**0.3 * sin(pi * f**0.85) ** 2
                pitch = size * (24 * (1 - smooth(f * 1.6)) + 13 * sin(pi * min(1, f * 1.6)) ** 2) - 13 * size * smooth(f * 2.4 - 1.35)
            elif step <= t1 + 15:
                place, yaw = new
                pitch = -13 * size * (1 - smooth((step - t1) / 15))
            else:
                place, yaw = new
                pitch, lift = 0.0, 0.0
        for a, *_ in self.air:
            # Up on the toes for the take-off.
            if step < a:
                pitch += 34 * smooth((step - a + 20) / 20)
        return place, yaw, pitch, floor + lift


def perform(actor, trip, extra=None, gestures=(), handover=None):
    """Solves a trip. `extra(track, trip)` adds cues. `handover` mixes in the work at one end.

    Returns frames, the path (x, y, height, yaw for each frame), relative to the root.
    """
    plants = trip.plants()
    count = trip.now + (-trip.now % SUB)
    trip.hold(count - trip.now)
    plants += [plants[-1]] * (count + 1 - len(plants))
    trip.planted = plants
    track = Track(count * STEP, loop=False)
    gait(track, trip, actor)
    if extra:
        extra(track, trip)
    foot = Foot(actor)
    frames, path, springs = [], [], {}
    for step in range(count + 1):
        root, yaw = trip.root[step]
        height = trip.height[step]
        back = turned(-yaw)
        local_plants = {}
        for _, side in SIDES:
            place, angle, pitch, lift = plants[step][side]
            local_plants[side] = (back @ (place - root), angle - yaw, pitch, lift - height)
        local, move, arms, feet = pose(track, step, actor, foot, gestures, local_plants)
        if handover:
            handover.pose(step, foot, local, move, arms)
        D, H, R = actor.solve(local, move, arms, feet, None, STEP)
        sprung(actor, D, H, R, root, yaw, height, springs)
        if step % SUB == 0:
            frames.append((R, move, min(1.0, max(0.0, track.at("blink", step)))))
            path.append((root.x, root.y, height, yaw))
    return frames, path


def sprung(actor, D, H, R, root, yaw, height, springs):
    """Loose parts feel the motion through the room, not only the motion in the rig."""
    world = turned(yaw)
    base = root + Vector((0, 0, height))
    for n in actor.order:
        if n not in actor.loose:
            continue
        p = actor.parent[n]
        # A parent that swings carries its children.
        D[n] = D[p] @ R[n]
        H[n] = H[p] + D[p] @ (actor.head[n] - actor.head[p] + actor.shift[n])
        extra = actor.swing(n, world @ D[p], base + world @ H[n], springs, STEP)
        R[n] = extra @ R[n]
        D[n] = D[p] @ R[n]


def gait(track, trip, actor):
    """The body over the feet: weight, bob, hips against shoulders, and arms against legs."""
    count = track.steps
    k = trip.k
    weight, stride, effort, press = [], [], [], []
    for step in range(count + 1):
        root, yaw = trip.root[min(step, trip.now)]
        back = turned(-yaw)
        legs = {}
        load = 0.0
        moving = 0.0
        for s, side in SIDES:
            for t0, t1, old, new in trip.swings[side]:
                if t0 - 5 <= step <= t1:
                    size = min(1.0, (new[0] - old[0]).length / (0.75 * actor.span) + abs(new[1] - old[1]) * 0.35)
                    load -= s * size * sin(pi * min(1, max(0, (step - t0 + 5) / (t1 - t0 + 5)))) ** 0.6
                    moving = max(moving, size)
            legs[side] = -(back @ (trip.planted[step][side][0] - root)).y
        weight.append(load)
        effort.append(moving)
        stride.append((legs[".L"] - legs[".R"]) / max(1.0, 0.75 * actor.span))
        yaw_ahead = trip.root[min(step + 32, trip.now)][1] - yaw
        press.append(max(-0.65, min(0.65, yaw_ahead)))
    for values in (weight, stride, effort, press):
        values[0] = 0.0  # a clip starts from the quiet pose
    index = lambda values: lambda t: values[min(count, max(0, round(t / STEP)))]
    seconds = track.seconds
    sway = follow(index(weight), seconds, False, f=2.6, z=0.8)
    pace = follow(index(effort), seconds, False, f=1.8, z=1.0)
    legs = follow(index(stride), seconds, False, f=5.0, z=0.9)
    drag = follow(index(stride), seconds, False, f=2.4, z=0.7)
    turn = follow(index(press), seconds, False, f=2.6, z=0.8)
    wide = 17 * k**0.3

    def knee(v):
        """The part above zero, with a round corner."""
        return (v + (v * v + 0.03) ** 0.5) / 2 - 0.0866

    track.put("px", [v * wide for v in sway])
    track.put("hips_y", [-v * 5.0 / k**0.3 for v in sway])
    track.put("chest_y", [v * 5.5 / k**0.3 for v in sway])
    track.put("head_y", [-v * 2.2 for v in sway])
    track.put("hips_z", [-v * 7 for v in legs])
    track.put("chest_z", [v * 13 + t * 9 for v, t in zip(drag, turn)])
    track.put("head_z", [-v * 6 + t * 30 for v, t in zip(drag, turn)])
    track.put("gaze_x", [t * 150 for t in turn])
    track.put("pz", [-actor.span * 0.035 * p + 3.5 * k**0.4 * abs(v) for p, v in zip(pace, sway)])
    track.put("spine_x", [4.5 * p for p in pace])
    track.put("head_x", [-3.5 * p + 2.2 * abs(v) for p, v in zip(pace, sway)])
    track.put("swing.L", [-v * 30 for v in drag])
    track.put("swing.R", [v * 30 for v in drag])
    track.put("bend.L", [knee(-v) * 22 + p * 8 for v, p in zip(drag, pace)])
    track.put("bend.R", [knee(v) * 22 + p * 8 for v, p in zip(drag, pace)])
    track.put("out", [p * 5 for p in pace])
    deep = min(42.0, actor.span * 0.26)
    for a, b, leave, hit in trip.air:
        up, land = a * STEP, b * STEP
        track.wave("pz", lambda t: cushion(t, up, land, leave, hit))
        for name, wind, fly, hit, f in (("pz", -deep, 5, -deep, 3.6), ("spine_x", 14, -4, 12, 3.6), ("head_x", 6, -6, 2, 3.4),
                                        ("swing", -34, 46, 8, 3.4), ("bend", 6, 30, 14, 3.4), ("out", 4, 24, 14, 3.2),
                                        ("ear", -8, 12, -4, 3.0)):
            track.key(name, (0, 0), (max(0.01, up - 0.22), wind), (up - 0.02, fly), (land - 0.03, hit), (land + 0.17, 0), f=f, z=0.66)
