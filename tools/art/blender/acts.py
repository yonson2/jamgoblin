"""What each studio character does while it stands at its spot: idle, waiting and done.

Every act starts and ends in the same quiet pose, so the app can go from one act to another. An idle act is
quiet in the middle too. Times are in seconds. Angles are in degrees and lengths in millimetres.
"""

from math import cos, exp, log, pi, sin, tau

from mathutils import Matrix, Vector

from blender.motion import FPS, SIDES, SUB, Foot, Track, blink, curl, relaxed, rot, slerp, smooth

IDLE, MOOD, WAITING, DONE = 8.0, 7.0, 5.0, 5.0

# Arms at rest: adduct and elbow bend. Wide clothes keep the hands away from the body.
ARMS = {"producer": (1, 24), "art": (2, 24), "code": (5, 16), "audio": (0, 26), "story": (3, 20), "qa": (2, 28)}


def scale(actor):
    """Pec is 1. Lanky characters move more, short ones less."""
    return actor.head["hips"].z / 220 * 0.35 + 0.65


def breathe(track, actor, period=4.0, depth=1.0):
    k = scale(actor) * depth
    track.wave("pz", lambda t: 2.2 * k * (-cos(tau * t / period) - 1))
    track.wave("chest_x", lambda t: -1.3 * depth * sin(tau * t / period - pi / 2) - 1.3 * depth)
    track.wave("head_x", lambda t: 1.0 * depth * (sin(tau * t / period - pi / 2 - 0.5) - sin(-pi / 2 - 0.5)))
    track.wave("shrug", lambda t: 2.5 * k * (1 - cos(tau * t / period)))


def lean(track, actor, *keys, amount=20.0):
    """Weight on one leg: the hips go over it, the free knee relaxes, and the chest and head level out."""
    k = scale(actor)
    track.key("px", *[(t, v * amount * k) for t, v in keys], f=1.0, z=0.8)
    track.key("hips_y", *[(t, -3.2 * v) for t, v in keys], f=1.0, z=0.8)
    track.key("chest_y", *[(t, 4.6 * v) for t, v in keys], f=1.1, z=0.7)
    track.key("head_y", *[(t, -3.0 * v) for t, v in keys], f=1.0, z=0.7)


def look(track, *keys, speed=1.7):
    """(time, yaw, pitch): the eyes go first, then the head, then the chest. Positive is to its left, and down."""
    track.key("gaze_x", *[(t - 0.10, 6.5 * y) for t, y, _ in keys], f=5.0, z=0.9)
    track.key("gaze_z", *[(t - 0.10, -6.0 * p) for t, _, p in keys], f=5.0, z=0.9)
    track.key("head_z", *[(t, 0.72 * y) for t, y, _ in keys], f=speed, z=0.72, r=-0.35)
    track.key("head_x", *[(t, 0.8 * p) for t, _, p in keys], f=speed, z=0.72)
    track.key("chest_z", *[(t + 0.12, 0.22 * y) for t, y, _ in keys], f=1.2, z=0.8)


def spot(bone, point, fingers, back, elbow, tip=None):
    """A place for a hand, fixed to a bone. With `tip`, that finger touches the point; else the wrist is there."""
    return dict(bone=bone, point=Vector(point), fingers=fingers, back=back, elbow=elbow, tip=tip)


def ease(weight):
    """Arrives softly. The spring of the weight already makes the soft start."""
    return sin(min(1.0, max(0.0, weight)) * pi / 2)


def pose(track, step, actor, foot, gestures=(), plants=None, yaw=0.0):
    """The track's channels at one step, as input for Actor.solve."""
    c = lambda name, d=0.0: track.at(name, step, d)
    s_ = lambda name, side: c(name) + c(name + side)
    local = {
        "hips": rot("Z", c("hips_z")) @ rot("Y", c("hips_y")) @ rot("X", c("hips_x")),
        "spine": rot("Z", c("spine_z")) @ rot("Y", c("spine_y")) @ rot("X", c("spine_x")),
        "chest": rot("Z", c("chest_z")) @ rot("Y", c("chest_y")) @ rot("X", c("chest_x")),
        "neck": rot("X", c("neck_x")),
        "head": rot("Z", c("head_z")) @ rot("Y", c("head_y")) @ rot("X", c("head_x")),
        "jaw": rot("X", c("jaw")),
    }
    move = {
        "hips": Vector((c("px"), c("py"), c("pz") + c("jump"))),
        "Gaze": Vector((c("gaze_x"), 0, 12 + c("gaze_z"))),
    }
    for s, side in SIDES:
        local["shoulder" + side] = actor.base["shoulder" + side] if c("keep_shoulders") else rot("Y", 0)
        move["shoulder" + side] = Vector((0, 0, s_("shrug", side)))
        move["thigh" + side] = Vector()
        move["brow" + side] = Vector((0, 0, s_("brow", side)))
        # Upright ears are up already: they only open a little.
        up = s_("ear", side) * (-0.35 if actor.tail["ear_3" + side].z > actor.head["ear_1" + side].z else 1)
        local["ear_1" + side] = rot("Y", -s * up)
        local["ear_2" + side] = rot("Y", -s * 0.6 * up)
        for n in actor.digits[side]:
            move[n] = Vector()
        curl(actor, local, side, s, 0.22 + s_("curl", side), min(1.0, max(0.0, c("index" + side))))
    adduct, bend = ARMS[actor.rig.name.split("_")[0].lower()]
    arms = {}
    for s, side in SIDES:
        arms[side] = lambda D, H, s=s, side=side: arm(actor, local, c, s, side, adduct, bend, gestures, D, H)
    feet = {}
    for s, side in SIDES:
        if plants:
            place, angle, pitch, lift = plants[side]
        else:
            rest = actor.head["foot" + side]
            place, angle, pitch, lift = Vector((rest.x, rest.y, 0)), 0.0, 0.0, 0.0
        pitch += s_("heel", side)
        feet[side] = foot.ankle(side, place, angle, pitch, lift + c("jump") + s_("lift", side))
        for name in ("toe_big", "toe_middle", "toe_outer"):
            local[name + side] = rot("X", -0.8 * max(0.0, pitch))
    settle(actor, local, move, feet)
    return local, move, arms, feet


def settle(actor, local, move, feet):
    """Lowers the hips until both legs reach the floor. The knees stay a little bent: a straight knee snaps."""
    pull = 1.0
    hips = local["hips"]
    limit = actor.span * 0.985
    soft = 5.0
    for _, side in SIDES:
        hip = actor.head["hips"] + move["hips"] + hips @ (actor.head["thigh" + side] - actor.head["hips"])
        ankle = feet[side][0]
        flat = (hip.xy - ankle.xy).length_squared
        need = hip.z - ankle.z - max(1.0, limit * limit - flat) ** 0.5
        pull += exp(min(60.0, need / soft))
    move["hips"] = move["hips"] - Vector((0, 0, soft * log(pull)))


def arm(actor, local, c, s, side, adduct, bend, gestures, D, H):
    chest = D[actor.parent["upper_arm" + side]]
    v = lambda name: c(name) + c(name + side)
    hanging = relaxed(actor, side, s, adduct=adduct, swing=v("swing"), bend=bend + v("bend"), out=v("out"),
                      hang=12 + v("hang"))
    result = [chest @ m for m in hanging]
    for index, gesture in enumerate(gestures):
        if gesture["side"] != side:
            continue
        weight = c(gesture["weight"])
        if weight < 0.002:
            continue
        place = gesture["at"](c) if callable(gesture["at"]) else gesture["at"]
        b = place["bone"]
        frame, origin = (D[b], H[b]) if b else (Matrix.Identity(3), Vector())
        rest = actor.head[b] if b else Vector()
        hand = frame @ actor.hand(side, place["fingers"], place["back"])
        point = origin + frame @ (place["point"] - rest)
        if place["tip"]:
            point = point - actor.fingertip(side, hand, local, place["tip"])
        solved = actor.reach(side, point, hand, frame @ Vector(place["elbow"]), D, H, index)
        # A hand travels on an arc: the elbow leads and the hand follows.
        result = [slerp(a, b, ease(weight * lead)) for a, b, lead in zip(result, solved, (1.12, 1.05, 1.0))]
    return result


def perform(actor, track, gestures=(), hook=None):
    """Solves an act. Returns one (R, M, lids) for each frame."""
    foot = Foot(actor)
    dt = 1 / (FPS * SUB)
    springs = {}
    frames = []
    laps = 3 if track.loop else 1
    for lap in range(laps):
        for step in range(track.steps):
            local, move, arms, feet = pose(track, step, actor, foot, gestures)
            if hook:
                hook(track, step, local, move, arms, feet)
            D, H, R = actor.solve(local, move, arms, feet, springs, dt)
            if lap == laps - 1 and step % SUB == 0:
                frames.append((R, move, min(1.0, max(0.0, track.at("blink", step)))))
    return frames


def cushion(t, leave, land, up, down):
    """The legs push the body to its speed before a jump, and take the speed away after it. Speeds in mm a second."""
    soft = 0.055
    if t < leave:
        return -up * (leave - t) * exp((t - leave) / soft)
    if t > land:
        return -down * (t - land) * exp((land - t) / soft)
    return 0.0


def rise(track, times, heel=16.0, up=9.0):
    """Goes up on the toes and down again."""
    keys = [(0, 0)] + [k for t, d in times for k in ((t, 1), (t + d, 0))]
    track.key("heel", *[(t, v * heel) for t, v in keys], f=2.4, z=0.7)
    track.key("pz", *[(t, v * up) for t, v in keys], f=2.2, z=0.65, r=-0.6)


def idle(actor):
    name = actor.rig.name.split("_")[0].lower()
    track = Track(IDLE)
    breathe(track, actor)
    gestures = []
    scale(actor)
    if name == "producer":
        # Checks the team on both sides, then rocks on the toes: ready for the next job.
        lean(track, actor, (0, 0), (0.5, 1), (2.9, 0), (6.0, 0))
        look(track, (0, 0, 0), (0.7, 34, -2), (1.9, 20, 6), (2.9, 0, 0), (4.5, -32, 0), (5.6, 0, -6), (7.0, 0, 0))
        rise(track, [(5.55, 0.42), (6.2, 0.38)])
        track.key("swing", (0, 0), (5.35, -20), (5.6, 26), (6.0, -14), (6.25, 20), (6.6, 0), f=2.0, z=0.6)
        track.key("bend", (0, 0), (5.6, 22), (6.0, 5), (6.25, 18), (6.6, 0), f=2.2, z=0.6)
        track.key("brow", (0, 0), (5.5, 6), (6.9, 0), f=4)
        blink(track, 0.62, 2.85, 4.42, 7.1)
    elif name == "art":
        # Looks at the room as a picture: a hand at the chin, the head on one side, then an idea.
        lean(track, actor, (0, 0), (0.3, -1), (3.2, 0), (4.5, 1), (7.0, 0))
        look(track, (0, 0, 0), (0.6, -30, 4), (1.7, -16, -8), (3.1, 0, 0), (4.6, 26, -10), (6.2, 8, -2), (7.0, 0, 0))
        track.key("head_y", (0, 0), (0.9, 9), (1.9, -8), (3.0, 0), (4.8, -9), (6.4, 0), f=1.3, z=0.7)
        chin = Vector((-14, -122, 748))
        gestures.append(dict(side=".R", weight="think", at=spot("head", chin, (0.42, -0.15, 0.9), (-0.45, -0.85, 0.1), (-1, 0.3, -1), "index")))
        track.key("think", (0, 0), (0.55, 1), (2.75, 0), f=1.7, z=0.95)
        track.key("curl.R", (0, 0), (0.6, 0.42), (2.7, 0), f=3)
        track.key("bend.L", (0, 0), (0.6, 14), (2.8, 0), (5.0, 10), (6.4, 0), f=1.4)
        track.key("brow", (0, 0), (4.7, 9), (6.5, 0), f=4)
        track.key("ear", (0, 0), (4.7, 10), (6.4, 0), f=2.2, z=0.4)
        blink(track, 0.52, 2.0, 3.05, 4.5, 6.95)
    elif name == "code":
        # Slow and sleepy. Pushes the glasses up, then looks at the ceiling for a bug.
        lean(track, actor, (0, 0), (0.6, 1), (3.3, 0), (4.6, -1), (7.0, 0), amount=26)
        look(track, (0, 0, 0), (0.9, 0, 10), (2.5, 18, 2), (3.4, 0, 0), (4.7, -24, -12), (5.9, 10, -14), (6.9, 0, 0), speed=1.2)
        rim = Vector((-118, -100, 806))
        gestures.append(dict(side=".R", weight="push", at=spot("head", rim, (0.72, -0.25, 0.65), (-0.6, -0.5, 0.6), (-1, -0.1, -0.9), "index")))
        track.key("push", (0, 0), (0.7, 1), (1.75, 0), f=1.9, z=0.95)
        track.key("index.R", (0, 0), (0.6, 1), (1.85, 0), f=3)
        track.key("head_x", (0, 0), (1.2, -7), (1.6, 0), f=3.2, z=0.6)
        track.key("spine_x", (0, 0), (0.7, 3), (2.4, 0), f=1.2)
        track.key("bend.L", (0, 0), (4.8, 16), (6.6, 0), f=1.1)
        blink(track, 0.8, 1.05, 3.3, 4.5, 6.6, 6.95)
    elif name == "audio":
        # Hears a beat that nobody else hears: 112 beats a minute, head, shoulders and one foot.
        beat = IDLE / 15
        sway = lambda t: smooth((t - 0.5) / 0.7) * (1 - smooth((t - 2.9) / 0.7)) + smooth((t - 4.3) / 0.7) * (1 - smooth((t - 6.9) / 0.7))
        track.wave("head_x", lambda t: sway(t) * (7 - 9 * abs(sin(pi * t / beat))))
        track.wave("pz", lambda t: -sway(t) * 7 * (1 - abs(sin(pi * t / beat))))
        track.wave("px", lambda t: sway(t) * 15 * sin(pi * t / beat / 2))
        track.wave("hips_y", lambda t: -sway(t) * 4.5 * sin(pi * t / beat / 2))
        track.wave("chest_y", lambda t: sway(t) * 6 * sin(pi * t / beat / 2 - 0.4))
        track.wave("head_y", lambda t: -sway(t) * 6 * sin(pi * t / beat / 2 - 0.8))
        track.wave("heel.R", lambda t: -sway(t) * 15 * max(0, sin(tau * t / beat)) ** 1.5)
        track.wave("swing.L", lambda t: sway(t) * 13 * sin(pi * t / beat / 2 - 0.5))
        track.wave("swing.R", lambda t: -sway(t) * 13 * sin(pi * t / beat / 2 - 0.5))
        track.wave("bend", lambda t: sway(t) * 24)
        look(track, (0, 0, 0), (1.4, 22, 0), (3.0, 0, 0), (4.8, -20, -4), (6.9, 0, 0))
        blink(track, 0.5, 1.1, 3.0, 4.6, 7.2)
    elif name == "story":
        # Hears a sentence in the head, points at it in the air, and nods: that is the one.
        lean(track, actor, (0, 0), (0.4, 1), (3.2, 0), (4.5, -1), (7.0, 0), amount=22)
        look(track, (0, 0, 0), (0.6, 26, -12), (2.4, 10, -6), (3.2, 0, 0), (4.6, -26, 4), (5.8, 0, 0))
        up = spot("chest", (-150, -170, 700), (-0.12, -0.1, 1), (-0.25, 1, 0.1), (-1, 0.4, -1))
        gestures.append(dict(side=".R", weight="point", at=up))
        track.key("point", (0, 0), (0.9, 1), (2.7, 0), f=1.8, z=0.85)
        track.key("index.R", (0, 0), (0.85, 1), (2.75, 0), f=3)
        track.key("brow", (0, 0), (0.95, 10), (2.7, 0), f=4)
        track.key("ear", (0, 0), (0.9, 12), (2.9, 0), (4.5, 7), (6, 0), f=2.4, z=0.4)
        track.key("head_x", (0, 0), (1.7, 7), (1.95, -2), (2.2, 6), (2.45, 0), f=3.2, z=0.7)
        track.key("bend", (0, 0), (4.7, 12), (6.7, 0), f=1.2)
        blink(track, 0.5, 2.4, 4.5, 6.9)
    else:
        # The old goblin strokes the beard, gives one side a careful look, and says nothing yet.
        lean(track, actor, (0, 0), (0.4, -1), (3.2, 0), (4.6, 1), (7.0, 0), amount=16)
        look(track, (0, 0, 0), (0.7, -26, 4), (3.2, 0, 0), (4.6, 30, 0), (6.0, 14, 6), (7.0, 0, 0), speed=1.2)
        beard = lambda c: spot("head", (-6, -168 + 0.3 * c("stroke"), 512 - c("stroke")), (0.45, -0.2, 0.85), (-0.5, -0.85, 0), (-1, 0.2, -0.7), "index")
        gestures.append(dict(side=".R", weight="beard", at=beard))
        track.key("beard", (0, 0), (0.6, 1), (2.8, 0), f=1.6, z=0.95)
        track.key("stroke", (0, 0), (1.15, 26), (1.55, 0), (1.95, 26), (2.4, 0), f=2.2, z=0.9)
        track.key("curl.R", (0, 0), (0.6, 0.3), (2.8, 0), f=3)
        track.key("brow.L", (0, 0), (4.8, 13), (6.4, 0), f=3.5)
        track.key("head_y", (0, 0), (4.8, -8), (6.4, 0), f=1.1)
        track.key("spine_x", (0, 0), (4.7, 5), (6.5, 0), f=1.0)
        track.key("ear.L", (0, 0), (4.6, 10), (4.85, 0), (5.1, 10), (5.35, 0), f=4, z=0.4)
        blink(track, 0.6, 1.9, 3.1, 4.5, 6.9)
    return track, gestures


def beside(actor, side, s, place, fingers, back, elbow, bone="chest"):
    """A place for a hand in arm lengths from the shoulder. x is away from the body, y is to the back."""
    reach = (actor.head["hand.L"] - actor.head["upper_arm.L"]).length
    x, y, z = place
    point = actor.head["upper_arm" + side] + Vector((s * x, y, z)) * reach
    return spot(bone, point, (s * fingers[0], *fingers[1:]), (s * back[0], *back[1:]), (s * elbow[0], *elbow[1:]))


def mood(actor):
    """The second idle act, for variety: what this character does when nobody asks for anything."""
    name = actor.rig.name.split("_")[0].lower()
    track = Track(MOOD)
    breathe(track, actor, period=3.5)
    gestures = []

    def both(weight, *place, **more):
        for s, side in SIDES:
            gestures.append(dict(side=side, weight=weight, at=beside(actor, side, s, *place, **more)))

    if name == "producer":
        # The boss of the kitchen: fists on the hips, a nod to each side, and a proud look at the team.
        both("proud", (0.10, -0.05, -0.62), (-0.55, -0.55, -0.5), (0.7, -0.6, 0.2), (1, 0.55, 0.1), bone="hips")
        track.key("proud", (0, 0), (0.5, 1), (5.6, 0), f=1.9, z=0.8)
        track.key("curl", (0, 0), (0.45, 0.6), (5.7, 0), f=3)
        track.key("chest_x", (0, 0), (0.6, -5), (5.5, 0), f=1.6, z=0.7)
        lean(track, actor, (0, 0), (0.9, -1), (2.9, 1), (5.2, 0))
        look(track, (0, 0, 0), (1.0, -28, 4), (3.0, 30, 4), (4.7, 0, -5), (6.0, 0, 0))
        track.key("head_x", (0, 0), (1.7, 9), (1.95, 0), (3.7, 9), (3.95, 0), f=3.2, z=0.7)
        track.key("brow", (0, 0), (4.7, 9), (6.0, 0), f=4)
        track.key("ear", (0, 0), (4.7, 12), (6.0, 0), f=2.4, z=0.35)
        blink(track, 0.9, 2.85, 4.6, 6.1)
    elif name == "art":
        # Measures the room as painters do: a straight arm, one finger up, and the head on one side.
        for s, side in SIDES:
            weight = "measure" + side
            gestures.append(dict(side=side, weight=weight, at=beside(actor, side, s, (0.42, -0.84, 0.20), (0.05, -0.12, 1), (0.1, 1, 0.1), (1, 0.1, -0.6))))
            start, end = (0.5, 2.45) if s > 0 else (2.75, 4.8)
            track.key(weight, (0, 0), (start, 1), (end, 0), f=1.8, z=0.8)
            track.key("index" + side, (0, 0), (start, 1), (end + 0.1, 0), f=3)
        track.key("chest_z", (0, 0), (0.5, 24), (2.6, -24), (4.7, 0), f=1.0, z=0.8)
        track.key("head_z", (0, 0), (0.5, 12), (2.6, -12), (4.7, 0), f=1.2, z=0.8)
        track.key("head_y", (0, 0), (1.1, 11), (2.6, 0), (3.3, -12), (4.7, 0), f=1.3, z=0.7)
        track.key("gaze_x", (0, 0), (0.45, 110), (2.5, -110), (4.6, 0), f=4)
        track.key("spine_x", (0, 0), (1.2, 5), (2.3, 0), (3.3, 5), (4.7, 0), f=1.4)
        lean(track, actor, (0, 0), (0.5, 1), (2.6, -1), (4.8, 0))
        track.key("brow", (0, 0), (4.8, 10), (6.2, 0), f=4)
        track.key("ear", (0, 0), (4.8, 14), (6.2, 0), f=2.4, z=0.35)
        rise(track, [(4.9, 0.4)], heel=13, up=8)
        blink(track, 0.4, 2.55, 4.65, 6.3)
    elif name == "code":
        # A long yawn: the arms go up, the back bends, everything falls down, and a small shake to wake up.
        both("up", (0.16, -0.06, 0.93), (-0.25, 0.1, 1), (0.5, 0.9, 0), (1, 0.2, 0))
        track.key("up", (0, 0), (0.5, 1), (3.0, 0), f=1.25, z=0.75)
        track.key("curl", (0, 0), (0.6, 0.6), (3.2, 0), f=2.4)
        track.key("shrug", (0, 0), (0.6, 22), (2.9, -8), (3.8, 0), f=1.6, z=0.6)
        track.key("chest_x", (0, 0), (0.7, -9), (2.9, 7), (4.0, 0), f=1.3, z=0.7)
        track.key("head_x", (0, 0), (0.7, -13), (2.9, 13), (4.0, 0), f=1.4, z=0.7)
        track.key("pz", (0, 0), (0.8, 5), (2.95, -12), (3.8, 0), f=1.8, z=0.6)
        track.key("chest_y", (0, 0), (1.3, 5), (2.1, -5), (2.9, 0), f=1.2)
        track.key("heel", (0, 0), (1.0, 13), (2.8, 0), f=1.6, z=0.8)
        track.key("blink", (0, 0), (0.75, 1), (2.9, 0), f=4, z=1)
        track.key("jaw", (0, 0), (0.8, 9), (2.6, 0), f=2)
        shake = lambda t: smooth((t - 4.1) / 0.15) * (1 - smooth((t - 4.6) / 0.35))
        track.wave("head_z", lambda t: 13 * shake(t) * sin(tau * 3.2 * (t - 4.1)))
        track.key("ear", (0, 0), (0.7, -10), (2.9, 0), f=2.0, z=0.35)
        track.key("brow", (0, 0), (0.7, 12), (2.9, 0), (4.8, 6), (6.0, 0), f=3)
        blink(track, 3.7, 4.15, 6.1)
    elif name == "audio":
        # Plays a solo on keys that are not there, with closed eyes, and ends with one big chord.
        beat = 0.5
        go = lambda t: smooth((t - 0.6) / 0.4) * (1 - smooth((t - 4.0) / 0.4))
        for s, side in SIDES:
            def key(c, s=s, side=side):
                n = "tap" + side
                return beside(actor, side, s, (0.16 + 0.12 * c("slide") * s, -0.78, -0.24 + 0.34 * c(n)), (0, -1, 0.6 * c(n) - 0.15), (0, 0.1, 1), (1, 0.3, -0.5))

            gestures.append(dict(side=side, weight="play", at=key))
            track.wave("tap" + side, lambda t, s=s: go(t) * abs(sin(pi * t / beat + (pi / 2 if s < 0 else 0))) ** 1.5)
        track.key("tap", (0, 0), (4.35, 1.7), (4.75, -0.2), (5.3, 0), f=3.2, z=0.7)
        track.key("play", (0, 0), (0.45, 1), (5.4, 0), f=2.0, z=0.85)
        track.key("slide", (0, 0), (1.6, 1), (2.6, -1), (3.6, 1), (4.4, 0), f=1.4)
        track.wave("pz", lambda t: -go(t) * 8 * (1 - abs(sin(pi * t / beat))))
        track.wave("head_x", lambda t: go(t) * 9 * (1 - abs(sin(pi * (t - 0.05) / beat))) - go(t) * 3)
        track.wave("chest_y", lambda t: go(t) * 5 * sin(pi * t / beat / 2))
        track.wave("px", lambda t: go(t) * 12 * sin(pi * t / beat / 2 + 0.3))
        track.key("head_z", (0, 0), (1.0, 14), (2.6, -14), (4.2, 0), f=1.2)
        track.key("spine_x", (0, 0), (0.6, 5), (4.35, -8), (4.72, 11), (5.4, 0), f=2.4, z=0.65)
        track.key("head_x", (0, 0), (4.35, -9), (4.75, 10), (5.4, 0), f=2.6, z=0.65)
        track.key("blink", (0, 0), (0.9, 1), (3.9, 0), f=5, z=1)
        track.key("brow", (0, 0), (0.9, 8), (5.6, 0), f=4)
        blink(track, 5.35, 6.3)
    elif name == "story":
        # Tells a story to the room: one hand on the heart, the other one opens the sky.
        heart = beside(actor, ".R", -1, (-0.20, -0.56, -0.24), (-1, -0.05, 0.3), (0.1, -1, 0.2), (1, 0.1, -0.7))
        gestures.append(dict(side=".R", weight="heart", at=heart))

        def sky(c):
            a = c("sweep")
            return beside(actor, ".L", 1, (0.45 + 0.35 * a, -0.55 + 0.2 * a, 0.10 + 0.42 * a), (0.3 + 0.5 * a, -0.5, 0.7), (0.3, 0.5, -0.8), (1, 0.4, -0.8))

        gestures.append(dict(side=".L", weight="open", at=sky))
        track.key("heart", (0, 0), (0.5, 1), (5.2, 0), f=1.8, z=0.85)
        track.key("open", (0, 0), (0.8, 1), (4.7, 0), f=1.6, z=0.8)
        track.key("sweep", (0, 0), (1.3, 1), (4.4, 0), f=0.9, z=0.85)
        track.key("chest_z", (0, 0), (0.8, -8), (1.5, 16), (4.7, 0), f=1.1, z=0.75)
        look(track, (0, 0, 0), (0.7, -14, 6), (1.5, 32, -14), (3.4, 10, -4), (4.7, 0, 0), speed=1.3)
        lean(track, actor, (0, 0), (0.6, -1), (1.6, 1), (4.9, 0), amount=22)
        track.key("chest_x", (0, 0), (1.4, -5), (4.8, 0), f=1.2)
        track.key("brow", (0, 0), (1.4, 11), (4.7, 0), f=4)
        track.key("ear", (0, 0), (1.4, 13), (4.7, 0), f=2.4, z=0.35)
        track.key("head_x", (0, 0), (5.1, 9), (5.6, 0), f=2.2)
        blink(track, 0.65, 3.3, 5.15, 6.2)
    else:
        # Hands behind the back, bends forward and looks very closely at you. Hm. Approved.
        both("behind", (-0.12, 0.52, -0.72), (-0.9, 0.1, -0.4), (0, -1, 0), (1, 0.7, -0.1), bone="spine")
        track.key("behind", (0, 0), (0.35, 1), (5.4, 0), f=1.5, z=0.9)
        track.key("spine_x", (0, 0), (1.0, 27), (3.6, -6), (4.7, 0), f=1.1, z=0.75)
        track.key("py", (0, 0), (1.0, 26), (3.6, 0), f=1.1)
        track.key("head_x", (0, 0), (1.05, -21), (3.6, 2), (3.95, 11), (4.25, 1), (4.5, 9), (4.85, 0), f=2.2, z=0.75)
        track.key("head_y", (0, 0), (1.5, 13), (2.6, -13), (3.6, 0), f=1.3, z=0.75)
        track.key("brow.L", (0, 0), (1.4, 13), (2.5, 0), f=3.5)
        track.key("brow.R", (0, 0), (2.5, 13), (3.7, 0), f=3.5)
        track.key("gaze_x", (0, 0), (1.5, 26), (2.6, -26), (3.6, 0), f=4)
        track.key("ear", (0, 0), (1.0, 14), (3.6, 0), f=2.2, z=0.35)
        lean(track, actor, (0, 0), (1.5, 0.6), (2.6, -0.6), (3.7, 0), amount=16)
        blink(track, 0.95, 2.5, 3.6, 5.6)
    return track, gestures


def waiting(actor):
    """Wants an answer from the director: looks up at the window, waves, then waits on the toes."""
    track = Track(WAITING)
    s = scale(actor)
    breathe(track, actor, period=2.5, depth=0.8)
    look(track, (0, 0, 0), (0.15, 6, -11), (4.3, 0, 0))
    lean(track, actor, (0, 0), (0.35, -1), (2.5, 0.4), (4.2, 0), amount=16)
    reach = (actor.head["hand.L"] - actor.head["upper_arm.L"]).length
    high = actor.head["upper_arm.L"] + Vector((0.82, -0.32, 0.22)) * reach

    def wave(c):
        a = c("wave")
        return spot("chest", high + Vector((14 * a, 0, -4 * a * a)), (0.42 * a + 0.12, -0.12, 1), (0, 1, 0.12), (1, 0.3, -1))

    gestures = [dict(side=".L", weight="up", at=wave)]
    track.key("up", (0, 0), (0.3, 1), (2.75, 0), f=1.6, z=0.85, r=-0.2)
    envelope = lambda t: smooth((t - 0.6) / 0.3) * (1 - smooth((t - 2.5) / 0.4))
    track.wave("wave", lambda t: envelope(t) * sin(tau * 2.1 * (t - 0.6)))
    track.wave("chest_y", lambda t: envelope(t) * 1.6 * sin(tau * 2.1 * (t - 0.6) - 0.7))
    track.key("shrug.L", (0, 0), (0.45, 12 * s), (2.7, 0), f=2.2)
    track.key("curl.L", (0, 0), (0.4, -0.16), (2.8, 0), f=3)
    track.key("brow", (0, 0), (0.3, 9), (4.2, 0), f=4)
    track.key("ear", (0, 0), (0.3, 12), (2.7, 4), (4.2, 0), f=2.4, z=0.35)
    track.key("swing.R", (0, 0), (0.45, -9), (2.7, 0), f=1.6)
    rise(track, [(3.05, 0.35), (3.6, 0.3)], heel=13, up=7)
    blink(track, 0.12, 2.6, 4.3)
    return track, gestures


def done(actor):
    """Two hops, fists up, then a happy sway. It ends quietly, so the next loop has a reason to start."""
    track = Track(DONE)
    s = scale(actor)
    k = {"producer": 1.0, "art": 0.95, "code": 0.75, "audio": 0.9, "story": 0.85, "qa": 0.6}[actor.rig.name.split("_")[0].lower()]
    hops = [(0.42, 78 * k), (1.14, 50 * k)]
    gravity = 3600.0

    def jump(t):
        for start, height in hops:
            half = (2 * height / gravity) ** 0.5
            if start <= t <= start + 2 * half:
                x = t - start - half
                return height - gravity * x * x / 2
        return 0.0

    track.wave("jump", jump)
    for start, height in hops:
        half = (2 * height / gravity) ** 0.5
        track.wave("pz", lambda t, a=start, b=start + 2 * half, v=gravity * half: cushion(t, a, b, v, v))
    lands = [start + 2 * (2 * height / gravity) ** 0.5 for start, height in hops]
    deep = min(48.0, actor.span * 0.24)
    track.key("pz", (0, 0), (0.12, -deep), (0.36, 4), (lands[0] - 0.05, -deep * 0.85), (hops[1][0] - 0.06, 3),
              (lands[1] - 0.05, -deep * 0.9), (lands[1] + 0.2, 0), f=3.2, z=0.7)
    track.key("spine_x", (0, 0), (0.12, 11), (0.38, -6), (lands[0] - 0.05, 8), (hops[1][0], -5), (lands[1] - 0.04, 7),
              (lands[1] + 0.25, 0), f=3.4, z=0.65)
    track.key("head_x", (0, 0), (0.14, 6), (0.42, -11), (lands[0], 4), (hops[1][0], -11), (lands[1], 3), (2.0, -5), (3.7, 0), f=3, z=0.65)
    track.key("gaze_z", (0, 0), (0.3, 40), (3.8, 0), f=4)
    for start, height in hops:
        half = (2 * height / gravity) ** 0.5
        track.key("heel", (0, 0), (start - 0.07, 30), (start + half * 1.3, 0), f=6, z=0.9)
    reach = (actor.head["hand.L"] - actor.head["upper_arm.L"]).length
    gestures = []
    for x, side in SIDES:
        shoulder = actor.head["upper_arm" + side]

        def fist(c, x=x, shoulder=shoulder):
            return spot("chest", shoulder + Vector((x * 0.56, -0.36, 0.55 + 0.09 * c("pump"))) * reach, (x * 0.15, -0.2, 1), (x * 0.3, 1, 0), (x, 0.2, -1))

        gestures.append(dict(side=side, weight="cheer", at=fist))
    track.key("cheer", (0, 0), (0.2, 1), (2.9, 0), f=1.9, z=0.85, r=-0.2)
    track.key("curl", (0, 0), (0.3, 0.7), (3.0, 0), f=4)
    track.key("swing", (0, 0), (0.1, -26), (0.4, 0), f=3.4)
    track.key("pump", (0, 0), (0.45, 1), (0.8, -1), (1.15, 1), (1.6, -1), (1.95, 1), (2.3, -1), (2.7, 0), f=3.4, z=0.7)
    happy = lambda t: smooth((t - 1.75) / 0.35) * (1 - smooth((t - 3.7) / 0.6))
    turn = lambda t: sin(tau * 1.15 * (t - 1.75))
    track.wave("px", lambda t: happy(t) * 15 * s * turn(t))
    track.wave("hips_y", lambda t: -happy(t) * 5 * turn(t))
    track.wave("chest_y", lambda t: happy(t) * 6 * sin(tau * 1.15 * (t - 1.75) - 0.5))
    track.wave("head_y", lambda t: -happy(t) * 7 * sin(tau * 1.15 * (t - 1.75) - 0.9))
    track.key("brow", (0, 0), (0.3, 10), (3.8, 0), f=4)
    track.key("ear", (0, 0), (0.12, -10), (0.4, 14), (3.6, 0), f=2.6, z=0.35)
    # Eyes closed with joy in the sway.
    track.key("blink", (0, 0), (1.98, 1), (2.75, 0), f=7, z=1)
    blink(track, 3.9)
    return track, gestures


ACTS = {"idle": idle, "mood": mood, "waiting": waiting, "done": done}
