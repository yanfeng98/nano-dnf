"""Editable poses for the two forest duel meshes, sampled by bake-forest-duel.py."""

from math import cos, pi, radians, sin, tau

import bmesh
import bpy
import numpy as np
from mathutils import Euler, Matrix, Quaternion, Vector


def ease(value):
    t = max(0.0, min(1.0, value))
    return t * t * (3.0 - 2.0 * t)


def ramp(value, start, end):
    return ease((value - start) / (end - start))


def set_pose(rig, angles, shift=(0.0, 0.0, 0.0)):
    for bone in rig.pose.bones:
        rest = bone.bone.matrix_local.to_quaternion()
        rotation = Euler(tuple(map(radians, angles.get(bone.name, (0, 0, 0))))).to_quaternion()
        bone.rotation_mode = "QUATERNION"
        bone.rotation_quaternion = rest.inverted() @ rotation @ rest
        bone.location = rest.inverted() @ Vector(shift) if bone.name == "root" else (0, 0, 0)


def blade_axis(obj, rig):
    bone = rig.data.bones["sword.R"]
    group = obj.vertex_groups["sword.R"].index
    blade = np.array([
        tuple(vertex.co)
        for vertex in obj.data.vertices
        if any(influence.group == group and influence.weight > 0.95 for influence in vertex.groups)
    ])
    origin = np.asarray(bone.head_local)
    direction = blade[np.argmax(np.linalg.norm(blade - origin, axis=1))] - origin
    return bone.matrix_local.to_quaternion().inverted() @ Vector(direction)


def aim_blade(rig, axis, yaw, pitch):
    bpy.context.view_layer.update()
    sword = rig.pose.bones["sword.R"]
    transform = sword.matrix.to_quaternion()
    yaw, pitch = radians(yaw), radians(pitch)
    target = Vector((sin(yaw) * cos(pitch), -cos(yaw) * cos(pitch), sin(pitch)))
    correction = (transform @ axis).normalized().rotation_difference(target)
    sword.rotation_quaternion = transform.inverted() @ correction @ transform


# Palm centres in the original model's neutral pose. The ghost hand is larger,
# so each centre is calibrated separately from the wrists.
PALM_CENTRES = {
    "R": Vector((-0.174, -0.010, 0.499)),
    "L": Vector((0.219, -0.027, 0.466)),
}
GRIP_SEATS = {"R": -0.012, "L": -0.081}


def extend_hilt(obj, rig, blade):
    # The source blade starts beyond the original palm. Add a wrapped hilt
    # from the guard to the pommel so both palms have visible material to hold.
    bone = rig.data.bones["sword.R"]
    axis = (bone.matrix_local.to_quaternion() @ blade).normalized()
    tangent = axis.cross(Vector((1, 0, 0))).normalized()
    across = axis.cross(tangent)
    group = obj.vertex_groups["sword.R"].index
    mesh = bmesh.new()
    try:
        mesh.from_mesh(obj.data)
        weights = mesh.verts.layers.deform.verify()
        uv_layer = mesh.loops.layers.uv.active
        # Borrow tone from the source guard by using its existing UV islands.
        swatches = []
        for face in mesh.faces:
            distance = (face.calc_center_median() - bone.head_local).dot(axis)
            if 0.045 < distance < 0.085 and all(v[weights].get(group, 0.0) > 0.95 for v in face.verts):
                swatches.extend(tuple(loop[uv_layer].uv) for loop in face.loops)
        assert swatches, "no hilt texture samples on sword mesh"
        rings = []
        for length, radius in [
            (-0.136, 0.014), (-0.130, 0.021), (-0.118, 0.020),
            (-0.110, 0.014), (0.027, 0.014), (0.044, 0.017), (0.056, 0.017),
        ]:
            ring = []
            for side in range(10):
                angle = side * tau / 10.0
                radial = tangent * cos(angle) + across * sin(angle)
                vertex = mesh.verts.new(bone.head_local + axis * length + radial * radius)
                vertex[weights][group] = 1.0
                ring.append(vertex)
            rings.append(ring)
        for ring, (a, b) in enumerate(zip(rings, rings[1:])):
            for side in range(10):
                following = (side + 1) % 10
                face = mesh.faces.new((a[side], a[following], b[following], b[side]))
                sample = swatches[(side * 5 + ring * 3) % len(swatches)]
                for loop in face.loops:
                    loop[uv_layer].uv = sample
        for ring in (list(reversed(rings[0])), rings[-1]):
            face = mesh.faces.new(ring)
            for loop in face.loops:
                loop[uv_layer].uv = swatches[0]
        mesh.normal_update()
        mesh.to_mesh(obj.data)
    finally:
        mesh.free()
    obj.data.update()


def prepare_grip(rig, blade):
    sword_rest = rig.data.bones["sword.R"].matrix_local.to_quaternion()
    direction = (sword_rest @ blade).normalized()
    straight = direction.rotation_difference(Vector((0, -1, 0))) @ sword_rest
    arms = {}
    for side, palm in PALM_CENTRES.items():
        upper, lower, hand = (rig.pose.bones[f"{part}.{side}"] for part in ("upper_arm", "forearm", "hand"))
        upper_rest, lower_rest, hand_rest = (bone.bone for bone in (upper, lower, hand))
        upper_axis = lower_rest.head_local - upper_rest.head_local
        lower_axis = hand_rest.head_local - lower_rest.head_local
        rest = hand_rest.matrix_local.to_quaternion()
        arms[side] = (upper, lower, hand, upper_axis, lower_axis, rest, rest.inverted() @ (palm - hand_rest.head_local))
    return straight, sword_rest, arms


def place_wrist(rig, arm, wrist, orientation, side):
    upper, lower, hand, first, second, _, _ = arm
    shoulder = upper.head.copy()
    direction = wrist - shoulder
    along = direction.normalized()
    minimum = abs(first.length - second.length) + 0.001
    maximum = first.length + second.length - 0.001
    distance = max(minimum, min(maximum, direction.length))
    wrist = shoulder + along * distance
    sign = 1 if side == "L" else -1
    outward = Vector((sign, 0.16, -0.6))
    pole = (outward - along * along.dot(outward)).normalized()
    projected = (first.length_squared + distance * distance - second.length_squared) / (2.0 * distance)
    lift = max(0.0, first.length_squared - projected * projected) ** 0.5
    elbow = shoulder + along * projected + pole * lift
    steer_bone(rig, upper.name, upper.bone.matrix_local.to_quaternion().inverted() @ first, elbow - shoulder)
    bpy.context.view_layer.update()
    steer_bone(rig, lower.name, lower.bone.matrix_local.to_quaternion().inverted() @ second, wrist - lower.head)
    bpy.context.view_layer.update()
    current = hand.matrix.to_quaternion()
    hand.rotation_quaternion = hand.rotation_quaternion @ current.inverted() @ orientation


# Hilt path in armature space, with the lead hand nearer the guard. Attack
# boundaries share the same value so the second hand stays on the grip.
GRIP_PATHS = {
    "slash": (
        (0.00, (-.015, -.140, .650)), (0.15, (-.148, -.028, .784)),
        (0.29, (-.148, .007, .809)), (0.35, (-.107, -.155, .812)),
        (0.41, (.005, -.249, .754)),
        (0.53, (.133, -.178, .560)), (0.65, (.122, -.070, .566)),
        (1.00, (.122, -.070, .566)),
    ),
    "reverse": (
        (0.00, (.122, -.070, .566)), (0.19, (.133, -.113, .606)),
        (0.36, (.007, -.283, .704)), (0.45, (.009, -.245, .720)),
        (0.63, (-.112, -.042, .788)), (1.00, (-.112, -.042, .788)),
    ),
    "heavy": (
        (0.00, (-.112, -.042, .788)), (0.20, (-.092, -.048, .449)),
        (0.30, (-.082, -.148, .437)),
        (0.38, (.014, -.244, .558)), (0.54, (.018, -.117, .958)),
        (0.65, (-.034, -.148, .975)), (1.00, (-.034, -.148, .975)),
    ),
}


def two_handed_pose(rig, grip, blade_axis, blade_angles, clip, phase):
    # One rigid weapon supplies both grip points. Clamp its path where the
    # intersection of the two arm reaches is smaller than the authored arc.
    amount = 1.0 - ramp(phase, 0.87, 1.0)
    if clip == "slash":
        amount *= ramp(phase, 0.0, 0.072)
    if amount <= 0:
        return None

    bpy.context.view_layer.update()
    sword = rig.pose.bones["sword.R"]
    initial = sword.matrix.copy()
    straight, rest, arms = grip
    yaw, pitch = map(radians, blade_angles)
    direction = Quaternion((0, 0, 1), yaw) @ Quaternion((1, 0, 0), -pitch)
    rotation = direction @ straight
    unit = (rotation @ blade_axis).normalized()
    relative = rotation @ rest.inverted()
    hands = {}
    for side, arm in arms.items():
        _, _, hand, first, second, neutral, palm = arm
        wrap = Quaternion(unit, radians(-42 if side == "L" else 12))
        orientation = wrap @ relative @ neutral
        seat = unit * GRIP_SEATS[side]
        offset = seat - orientation @ palm
        reach = (first.length + second.length) * 0.985
        hands[side] = (hand.head.copy(), hand.matrix.to_quaternion(), orientation, offset, reach)

    phase_in_swing = min(1.0, phase / ACTIVE_COMBO_END)
    target = Vector(interpolate_keys(phase_in_swing, GRIP_PATHS[clip]))
    for _ in range(12):
        for side, arm in arms.items():
            _, _, _, offset, reach = hands[side]
            shoulder = arm[0].head
            delta = target + offset - shoulder
            if delta.length > reach:
                target = shoulder - offset + delta.normalized() * reach
    for side, arm in arms.items():
        wrist, initial_hand, orientation, offset, _ = hands[side]
        place_wrist(rig, arm, wrist.lerp(target + offset, amount), initial_hand.slerp(orientation, amount), side)

    bpy.context.view_layer.update()
    sword.matrix = Matrix.LocRotScale(initial.translation.lerp(target, amount),
                                     initial.to_quaternion().slerp(rotation, amount), Vector((1, 1, 1)))
    bpy.context.view_layer.update()
    if amount > 0.999:
        origin = sword.head
        worst = 0.0
        for side, arm in arms.items():
            hand = arm[2]
            palm = hand.matrix @ arm[-1]
            expected = origin + (sword.matrix.to_quaternion() @ blade_axis).normalized() * GRIP_SEATS[side]
            gap = (palm - expected).length
            assert gap < 0.008, f"{clip} frame {phase:.3f}, {side} grip error {gap:.4f}"
            worst = max(worst, gap)
        return worst
    return None



STANCE = {
    "pelvis": (1, 2, -7),
    "chest": (-3, -5, 11),
    "upper_arm.R": (-23, 5, -5),
    "forearm.R": (-34, 4, 4),
    "upper_arm.L": (-12, -3, 3),
    "forearm.L": (-19, 0, 0),
    "thigh.R": (11, 0, 2),
    "shin.R": (8, 0, 0),
    "thigh.L": (-5, 0, -4),
    "shin.L": (9, 0, 0),
}
READY_BLADE = (-23, -41)


def with_stance(deltas):
    result = STANCE.copy()
    for bone, delta in deltas.items():
        result[bone] = tuple(a + b for a, b in zip(result.get(bone, (0, 0, 0)), delta))
    return result


def player_walk(phase, running):
    swing = cos(phase * tau)
    angles = with_stance({
        "pelvis": (0, 1.4 * swing, 4 * swing),
        "chest": (13 if running else 2.0, 0, -3.5 * swing),
        "head": (-8 if running else -1.5, 0, 2 * swing),
        "upper_arm.R": (17 + 5 * swing, 0, 0),
        "forearm.R": (19, 0, 0),
        "upper_arm.L": (-(17 if running else 9) * swing, 0, -2),
        "forearm.L": (-12 if running else 1, 0, 0),
    })
    step = abs(sin(phase * tau))
    shift = (0.009 * swing, 0.0, -0.028 + step * (0.024 if running else 0.013))
    blade = (-23 + swing * 5, -46 if running else -55 + 3 * swing)
    return angles, shift, blade


def steer_bone(rig, name, axis, target):
    bpy.context.view_layer.update()
    bone = rig.pose.bones[name]
    orientation = bone.matrix.to_quaternion()
    delta = (orientation @ axis).normalized().rotation_difference(target.normalized())
    bone.rotation_quaternion = bone.rotation_quaternion @ orientation.inverted() @ delta @ orientation


def plant_leg(rig, side, forward, lift, width=0.0, foot_angle=0.0):
    thigh, shin, foot = (rig.pose.bones[f"{part}.{side}"] for part in ("thigh", "shin", "foot"))
    hip_rest, knee_rest, ankle_rest = (bone.bone.head_local for bone in (thigh, shin, foot))
    ankle = ankle_rest + Vector((width, -forward, lift))
    bpy.context.view_layer.update()
    hip = thigh.head.copy()
    line = ankle - hip
    direct = line.normalized()
    femur = knee_rest - hip_rest
    calf = ankle_rest - knee_rest
    upper, lower = femur.length, calf.length
    reach = min(line.length, upper + lower - 0.001)
    ankle = hip + direct * reach
    plane = Vector((0, -1, 0))
    pole = (plane - direct * direct.dot(plane)).normalized()
    along = (upper * upper + reach * reach - lower * lower) / (2.0 * reach)
    bend = max(0.0, upper * upper - along * along) ** 0.5
    knee = hip + direct * along + pole * bend
    steer_bone(rig, thigh.name, thigh.bone.matrix_local.to_quaternion().inverted() @ femur, knee - hip)
    bpy.context.view_layer.update()
    steer_bone(rig, shin.name, shin.bone.matrix_local.to_quaternion().inverted() @ calf, ankle - shin.head)
    bpy.context.view_layer.update()
    rest = foot.bone.matrix_local.to_quaternion()
    pitch = Euler((radians(foot_angle), 0, 0)).to_quaternion()
    foot.rotation_quaternion = foot.rotation_quaternion @ foot.matrix.to_quaternion().inverted() @ pitch @ rest


def walk_legs(rig, phase, stride, running):
    # A planted foot moves back at the same rate that the root advances in game.
    # The other leg passes through on an arc and ends at the next heel strike.
    support = 0.49 if running else 0.59
    for side, offset in (("L", 0.0), ("R", 0.5)):
        t = (phase + offset) % 1.0
        front = stride * support * 0.5
        swing = max(0.0, (t - support) / (1.0 - support))
        if t < support:
            forward = front - stride * t
            lift = 0.0
        else:
            forward = -front + 2.0 * front * ease(swing)
            lift = (0.090 if running else 0.042) * sin(pi * swing)
        angle = sin(2.0 * pi * swing) * (21 if running else 13)
        plant_leg(rig, side, forward, lift, foot_angle=angle)


# The combo poses share their boundaries so the sword and leading foot do
# not snap back into neutral between swings. Positive pitch leans the trunk
# forward and carries the arm back in the source rig's coordinates.
COIL = {
    "pelvis": (2, 0, -15), "chest": (-8, -10, 31), "head": (3, 0, -13),
    "upper_arm.R": (49, -13, 20), "forearm.R": (-18, 0, -10),
    "upper_arm.L": (-26, 0, -14), "forearm.L": (-19, 0, 0),
    "thigh.L": (-10, 0, -5), "shin.L": (10, 0, 0), "thigh.R": (10, 0, 4),
}
CUT = {
    "pelvis": (12, 0, 13), "chest": (26, -11, -27), "head": (-9, 0, 21),
    "upper_arm.R": (-59, 0, -29), "forearm.R": (28, 0, 0),
    "upper_arm.L": (20, -5, -15), "forearm.L": (6, 0, 0),
    "thigh.L": (-30, 0, -6), "shin.L": (36, 0, 0),
    "thigh.R": (24, 0, 5), "shin.R": (3, 0, 0),
}
LUNGE = {
    **CUT, "chest": (19, -6, -20), "upper_arm.R": (28, 0, -24),
    "forearm.R": (23, 0, 4), "head": (-8, 0, 15),
}
CROSS = {
    "pelvis": (1, 0, -14), "chest": (0, -8, 29), "head": (0, 0, -15),
    "upper_arm.R": (-16, -9, 33), "forearm.R": (-31, -2, 0),
    "upper_arm.L": (-20, 2, -15), "forearm.L": (-12, 0, 0),
    "thigh.L": (-15, 0, -8), "shin.L": (11, 0, 0),
    "thigh.R": (12, 0, 8), "shin.R": (9, 0, 0),
}
LOW = {
    **CROSS, "pelvis": (13, 0, -13), "chest": (25, -8, 27), "head": (-5, 0, -12),
    "upper_arm.R": (48, 0, 26), "forearm.R": (12, 0, 0),
    "thigh.L": (-24, 0, -8), "shin.L": (34, 0, 0),
    "thigh.R": (11, 0, 6), "shin.R": (20, 0, 0),
}
LIFT = {
    **CUT, "chest": (16, -4, -16), "head": (-5, 0, 11),
    "upper_arm.R": (-28, -9, -18), "forearm.R": (32, 0, 0),
}
HIGH = {
    **CUT, "chest": (-7, 3, -17), "head": (-4, 0, 17),
    "upper_arm.R": (-106, 12, -11), "forearm.R": (-14, 0, 0),
    "upper_arm.L": (28, -4, -9), "thigh.L": (-19, 0, -6), "shin.L": (22, 0, 0),
}

HIGH_SWEEP = {
    **CUT, "chest": (14, -6, -24), "head": (-5, 0, 16),
    "upper_arm.R": (-63, 5, -21), "forearm.R": (21, 0, 2),
    "upper_arm.L": (9, -4, -11),
}
FORWARD_SEND = {
    **CUT, "chest": (19, -6, -17), "head": (-6, 0, 13),
    "upper_arm.R": (-67, 0, -16), "forearm.R": (34, 0, 0),
    "upper_arm.L": (4, 1, -12),
}
RETURN_SWEEP = {
    **CROSS, "chest": (9, -5, 26), "head": (0, 0, -13),
    "upper_arm.R": (-34, -4, 22), "forearm.R": (-18, -2, 0),
}
# (phase, pose, root shift, blade yaw/pitch). The same impact is used for the
# game hit and the visible cut, regardless of the equipped attack speed.
COMBOS = {
    "slash": (
        (0.00, {}, (0, 0, 0), READY_BLADE),
        (0.13, COIL, (0, .015, -.012), (-143, -14)),
        (0.29, COIL, (0, .015, -.012), (-143, -14)),
        (0.41, HIGH_SWEEP, (0, -.050, -.021), (12, 24)),
        (0.53, CUT, (0, -.089, -.039), (83, -25)),
        (0.65, LUNGE, (0, -.067, -.026), (133, -20)),
        (1.00, LUNGE, (0, -.067, -.026), (133, -20)),
    ),
    "reverse": (
        (0.00, LUNGE, (0, -.067, -.026), (133, -20)),
        (0.19, LUNGE, (0, -.066, -.026), (118, -15)),
        (0.36, FORWARD_SEND, (0, -.088, -.017), (5, 4)),
        (0.50, RETURN_SWEEP, (0, .012, -.017), (-71, 7)),
        (0.62, CROSS, (0, -.015, -.014), (-124, 5)),
        (1.00, CROSS, (0, -.015, -.014), (-124, 5)),
    ),
    "heavy": (
        (0.00, CROSS, (0, -.015, -.014), (-124, 5)),
        (0.20, LOW, (0, .031, -.072), (-143, -34)),
        (0.38, LIFT, (0, -.067, -.045), (6, -33)),
        (0.53, HIGH, (0, -.062, .010), (15, 71)),
        (1.00, HIGH, (0, -.062, .010), (15, 71)),
    ),
}

ACTIVE_COMBO_END = 0.80
# Grounded normal attacks use a fuller arc than the one-handed skill clips.
# The hand path and sword direction share the same contact and finish beats.
COMBO_BLADE = {
    "slash": (
        (0.00, READY_BLADE), (0.15, (-156, 3)), (0.29, (-156, 3)),
        (0.35, (-80, 38)), (0.41, (6, 28)), (0.53, (94, -38)),
        (0.65, (140, -22)), (1.00, (140, -22)),
    ),
    "reverse": (
        (0.00, (140, -22)), (0.19, (117, -13)), (0.36, (0, 4)),
        (0.44, (-35, 6)), (0.53, (-92, 9)), (0.64, (-144, 8)),
        (1.00, (-144, 8)),
    ),
    "heavy": (
        (0.00, (-144, 8)), (0.20, (-153, -44)), (0.30, (-87, -49)),
        (0.38, (6, -43)), (0.46, (15, 23)), (0.54, (20, 77)),
        (0.65, (13, 63)), (1.00, (13, 63)),
    ),
}


def combo_blade(clip, phase):
    active = phase / ACTIVE_COMBO_END
    keys = COMBO_BLADE[clip]
    if active > 1.0:
        keys = ((1.0, keys[-1][1]), (1.0 / ACTIVE_COMBO_END, READY_BLADE))
    return interpolate_keys(active, keys)


# Extra body motion for grounded normals only. Each key adds a root shift
# (right, back, up) and pelvis/chest pitch and yaw to the base pose. Carry
# the same finish into the start of the next slash.
FIRST_WEIGHT = (-.021, -.033, -.042, 4, 7, 10, -9)
SECOND_WEIGHT = (.018, .018, -.020, -4, -7, -9, 9)
COMBO_WEIGHT = {
    "slash": (
        (0.00, (0,) * 7),
        (0.24, (.027, .039, -.027, -3, -8, -9, 12)),
        (0.41, (-.014, -.024, -.022, 3, 7, 10, -8)),
        (0.53, FIRST_WEIGHT),
        (1.00, FIRST_WEIGHT),
    ),
    "reverse": (
        (0.00, FIRST_WEIGHT),
        (0.22, FIRST_WEIGHT),
        (0.36, (-.031, -.040, -.025, 4, 9, 5, -4)),
        (0.44, (-.014, -.024, -.025, 2, 4, 4, -1)),
        (0.64, SECOND_WEIGHT),
        (1.00, SECOND_WEIGHT),
    ),
    "heavy": (
        (0.00, SECOND_WEIGHT),
        (0.20, (.033, .021, -.089, 8, 7, -7, 10)),
        (0.28, (.019, .008, -.091, 7, 12, -6, 6)),
        (0.38, (-.024, -.041, -.055, 5, 8, 8, -5)),
        (0.54, (-.021, -.025, -.027, -8, -13, 9, -6)),
        (0.65, (-.031, -.006, -.035, -10, -18, 5, -9)),
        (1.00, (-.031, -.006, -.035, -10, -18, 5, -9)),
    ),
}


def combo_weight(angles, shift, clip, phase):
    keys = COMBO_WEIGHT[clip]
    active = phase / ACTIVE_COMBO_END
    if active > 1.0:
        keys = ((1.0, keys[-1][1]), (1.0 / ACTIVE_COMBO_END, (0,) * 7))
    x, y, z, hip_pitch, chest_pitch, hip_yaw, chest_yaw = interpolate_keys(active, keys)
    for bone, pitch, yaw in (("pelvis", hip_pitch, hip_yaw), ("chest", chest_pitch, chest_yaw)):
        a, b, c = angles[bone]
        angles[bone] = (a + pitch, b, c + yaw)
    return shift[0] + x, shift[1] + y, shift[2] + z


# Lead reach/lift, rear reach/lift and lateral offset for each foot. Plant
# targets stay fixed between steps. The attacking right leg lands on contact.
NEUTRAL_FEET = (.045, 0., -.045, 0., -.006, .006, 0.)
FIRST_FINISH_FEET = (.174, 0., -.105, 0., -.030, .020, 11.)
SECOND_FINISH_FEET = (.174, 0., -.050, 0., -.030, .034, 0.)
COMBO_FEET = {
    "slash": (
        (0.00, NEUTRAL_FEET),
        (0.09, (.045, 0., -.045, 0., -.006, .006, 0.)),
        (0.17, (.045, 0., -.074, .031, -.006, .012, 0.)),
        (0.24, (.045, 0., -.105, 0., -.006, .020, 0.)),
        (0.32, (.092, .055, -.105, 0., -.017, .020, 3.)),
        (0.41, (.174, 0., -.105, 0., -.030, .020, 8.)),
        (0.53, FIRST_FINISH_FEET),
        (1.00, FIRST_FINISH_FEET),
    ),
    "reverse": (
        (0.00, FIRST_FINISH_FEET),
        (0.33, FIRST_FINISH_FEET),
        (0.44, (.174, 0., -.105, 0., -.030, .020, 0.)),
        (0.53, (.174, 0., -.078, .048, -.030, .029, 0.)),
        (0.62, SECOND_FINISH_FEET),
        (1.00, SECOND_FINISH_FEET),
    ),
    "heavy": (
        (0.00, SECOND_FINISH_FEET),
        (0.20, SECOND_FINISH_FEET),
        (0.28, (.184, .063, -.050, 0., -.039, .034, 5.)),
        (0.38, (.216, 0., -.050, 0., -.046, .034, 15.)),
        (0.54, (.216, 0., -.050, 0., -.046, .034, 19.)),
        (1.00, (.216, 0., -.050, 0., -.046, .034, 19.)),
    ),
}


SKILL_FEET = {
    "slash": (
        (0.00, (0.045, -0.045, 0.000)), (0.20, (0.076, -0.108, 0.022)),
        (0.41, (0.147, -0.108, 0.023)), (0.53, (0.178, -0.108, 0.023)),
        (1.00, (0.171, -0.108, 0.023)),
    ),
    "reverse": (
        (0.00, (0.171, -0.108, 0.023)), (0.36, (0.172, -0.108, 0.023)),
        (0.62, (0.120, -0.124, 0.031)), (1.00, (0.120, -0.124, 0.031)),
    ),
    "heavy": (
        (0.00, (0.120, -0.124, 0.031)), (0.20, (0.105, -0.129, 0.043)),
        (0.38, (0.175, -0.235, 0.043)), (1.00, (0.174, -0.230, 0.043)),
    ),
}


def skill_legs(rig, clip, phase):
    keys = SKILL_FEET[clip]
    if phase > ACTIVE_COMBO_END:
        keys = ((0.0, keys[-1][1]), (1.0, (0.045, -0.045, 0.0)))
        phase = (phase - ACTIVE_COMBO_END) / (1.0 - ACTIVE_COMBO_END)
    else:
        phase /= ACTIVE_COMBO_END
    left, right, width = interpolate_keys(phase, keys)
    plant_leg(rig, "L", left, 0.0, width)
    plant_leg(rig, "R", right, 0.0, -width, 6.0 * width / 0.043)


def combo_legs(rig, clip, phase, lunge_distance):
    keys = COMBO_FEET[clip]
    active = phase / ACTIVE_COMBO_END
    # The simulation advances the actor during the third cut. Subtract that
    # travel in mesh space so the rear toe stays at its original world position.
    travel = lunge_distance * ramp(active, 0.20, 0.38) if clip == "heavy" else 0.0
    if phase > ACTIVE_COMBO_END:
        lead, _, rear, _, lead_width, rear_width, pitch = keys[-1][1]
        rear -= travel
        keys = (
            (0.00, (lead, 0., rear, 0., lead_width, rear_width, pitch)),
            (0.28, (lead, 0., rear * .60, .062, lead_width, rear_width * .6, pitch * .3)),
            (0.54, (lead, 0., -.045, 0., lead_width, .006, 0.)),
            (0.78, (lead * .59, .039, -.045, 0., lead_width * .49, .006, 0.)),
            (1.00, NEUTRAL_FEET),
        )
        active = (phase - ACTIVE_COMBO_END) / (1.0 - ACTIVE_COMBO_END)
        travel = 0.0
    lead, lead_lift, rear, rear_lift, lead_width, rear_width, rear_pitch = interpolate_keys(active, keys)
    assert min(lead_lift, rear_lift) < 0.001, f"{clip} loses both support feet at {active:.3f}"
    plant_leg(rig, "R", lead, lead_lift, lead_width)
    # Roll around the ball of the rear foot by compensating the ankle for
    # the toe's local displacement. A lifted foot still follows its step arc.
    foot = rig.data.bones["foot.L"]
    toe = foot.tail_local - foot.head_local
    pivot_shift = Euler((radians(rear_pitch), 0, 0)).to_quaternion() @ toe - toe
    plant_leg(rig, "L", rear - travel + pivot_shift.y, rear_lift - pivot_shift.z, rear_width, rear_pitch)


STRIKES = {
    "up": ((-37, -66), (13, 3), (23, 76), READY_BLADE),
    "air_slash": ((-106, 23), (8, -16), (94, -39), READY_BLADE),
}


def interpolate_keys(phase, keys):
    for (start, a), (end, b) in zip(keys, keys[1:]):
        if phase <= end:
            blend = ramp(phase, start, end)
            return tuple(x + (y - x) * blend for x, y in zip(a, b))
    return keys[-1][1]


def player_combo(phase, clip):
    # The last quarter is used only if the player stops chaining attacks.
    active_end = ACTIVE_COMBO_END
    keys = COMBOS[clip]
    if phase > active_end:
        _, angles, shift, blade = keys[-1]
        keys = ((0.0, angles, shift, blade), (1.0, {}, (0, 0, 0), READY_BLADE))
        phase = (phase - active_end) / (1.0 - active_end)
    else:
        phase /= active_end
    for (start, a, shift_a, blade_a), (end, b, shift_b, blade_b) in zip(keys, keys[1:]):
        if phase <= end:
            blend = ramp(phase, start, end)
            def mix(left, right):
                return tuple(x + (y - x) * blend for x, y in zip(left, right))
            angles = {
                bone: mix(a.get(bone, (0, 0, 0)), b.get(bone, (0, 0, 0)))
                for bone in set(a) | set(b)
            }
            return with_stance(angles), mix(shift_a, shift_b), mix(blade_a, blade_b)
    _, angles, shift, blade = keys[-1]
    return with_stance(angles), shift, blade


def player_strike(phase, name):
    wind, contact, trail, finish = STRIKES[name]
    blade = interpolate_keys(phase, (
        (0.00, READY_BLADE), (0.19, wind), (0.32, contact),
        (0.54, trail), (0.75, trail), (1.00, finish),
    ))
    charge = ramp(phase, 0.0, 0.19) * (1.0 - ramp(phase, 0.19, 0.34))
    strike = ramp(phase, 0.19, 0.35) * (1.0 - ramp(phase, 0.58, 1.0))
    upward = name == "up"
    angles = with_stance({
        "pelvis": (3 + 8 * strike, 0, 16 * charge - 19 * strike),
        "chest": (7 * strike - 7 * charge,
                  -8 * strike, 27 * charge - 38 * strike),
        "head": (-8 * charge - 3 * strike, 0, 13 * strike - 9 * charge),
        "upper_arm.R": ((20 if upward else 26) * charge - (91 if upward else 52) * strike,
                        6 * charge,
                        29 * charge - 31 * strike),
        "forearm.R": (-20 * charge + 29 * strike, 8 * strike, -7 * strike),
        "upper_arm.L": (8 * charge + 16 * strike, 0, -16 * strike),
        "forearm.L": (-16 * charge, 0, 0),
        "thigh.L": (-22 * strike - 9 * charge, 0, -3 * strike),
        "shin.L": (18 * strike + 12 * charge, 0, 0),
        "shin.R": (11 * charge, 0, 0),
    })
    if name == "air_slash":
        angles["thigh.L"] = (-36, 0, -8)
        angles["shin.L"] = (51, 0, 0)
        angles["thigh.R"] = (-15, 0, 8)
        angles["shin.R"] = (28, 0, 0)
    return angles, (0, 0.025 * charge - 0.049 * strike, 0.03 * strike if upward else -0.033 * strike), blade


def player_pose(clip, phase):
    if clip in COMBOS:
        return player_combo(phase, clip)
    if clip in STRIKES:
        return player_strike(phase, clip)
    if clip in ("walk", "run"):
        return player_walk(phase, clip == "run")
    if clip == "jump":
        tuck = 0.34 + 0.66 * sin(pi * phase)
        return with_stance({
            "chest": (5, 0, -8), "upper_arm.L": (-20, 0, -16),
            "thigh.L": (-38 * tuck, 0, -8), "shin.L": (55 * tuck, 0, 0),
            "thigh.R": (-19 * tuck, 0, 8), "shin.R": (31 * tuck, 0, 0),
        }), (0, 0, 0), (-47, -16 + 29 * phase)
    if clip == "hurt":
        recoil = 1.0 - ramp(phase, 0.06, 1.0)
        return with_stance({
            "chest": (-24 * recoil, 4 * recoil, 0),
            "head": (-17 * recoil, 0, 0),
            "upper_arm.L": (-14 * recoil, 0, -38 * recoil),
            "upper_arm.R": (13 * recoil, 0, 29 * recoil),
            "shin.L": (15 * recoil, 0, 0),
        }), (0, 0.055 * recoil, -0.028 * recoil), (-45, -17)
    if clip == "fall":
        fall = ramp(phase, 0.0, 0.86)
        return with_stance({
            "root": (-82 * fall, 6 * fall, 0),
            "upper_arm.L": (-25 * fall, 0, -33 * fall),
            "upper_arm.R": (-21 * fall, 0, 18 * fall),
            "thigh.L": (-25 * fall, 0, 0),
            "shin.L": (27 * fall, 0, 0),
        }), (0, 0.11 * fall, 0.15 * fall), (-70, 1)
    breath = sin(tau * phase)
    return with_stance({
        "chest": (2.5 * breath, 0, 1.2 * breath),
        "forearm.R": (2.8 * breath, 0, 0),
        "head": (-1.5 * breath, 0, 0),
    }), (0, 0, 0.006 * breath), READY_BLADE


def add_goblin_rig(obj):
    armature = bpy.data.armatures.new("Forest goblin rig")
    rig = bpy.data.objects.new("Forest goblin rig", armature)
    bpy.context.collection.objects.link(rig)
    rig.matrix_world = obj.matrix_world.copy()
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="EDIT")

    def bone(name, start, end, parent=None):
        edit = armature.edit_bones.new(name)
        edit.head, edit.tail = start, end
        if parent:
            edit.parent = armature.edit_bones[parent]

    bone("root", (0, 0.075, 0), (0, 0.09, 0.47))
    bone("hips", (0, 0.09, 0.47), (0, 0.105, 0.55), "root")
    bone("chest", (0, 0.105, 0.55), (0, 0.044, 0.71), "hips")
    bone("head", (0, 0.02, 0.73), (0, -0.19, 0.88), "chest")
    for side, sign in (("L", 1), ("R", -1)):
        def end(x, y, z):
            return (sign * x, y, z)
        hip, knee, ankle = end(.09, .095, .45), end(.145, .001, .276), end(.145, .115, .066)
        shoulder, elbow, wrist = end(.135, .073, .716), end(.254, .162, .574), end(.343, .157, .399)
        bone(f"thigh.{side}", hip, knee, "hips")
        bone(f"shin.{side}", knee, ankle, f"thigh.{side}")
        bone(f"foot.{side}", ankle, end(.164, -.012, .023), f"shin.{side}")
        bone(f"upper_arm.{side}", shoulder, elbow, "chest")
        bone(f"forearm.{side}", elbow, wrist, f"upper_arm.{side}")
        bone(f"hand.{side}", wrist, end(.354, .079, .237), f"forearm.{side}")
    bpy.ops.object.mode_set(mode="OBJECT")

    groups = {bone.name: obj.vertex_groups.new(name=bone.name) for bone in armature.bones}
    for vertex in obj.data.vertices:
        x, y, z = vertex.co
        side = "L" if x >= 0 else "R"
        shoulder = 0.14 + (0.71 - z) * 0.29
        arm = ramp(abs(x), shoulder, shoulder + 0.09) * (1.0 - ramp(z, 0.70, 0.79))
        leg = (1.0 - ramp(z, 0.37, 0.49)) * ramp(abs(x), 0.034, 0.105)
        upper = ramp(z, 0.48, 0.64)
        head = ramp(z, 0.73, 0.89) * (0.4 + 0.6 * (1.0 - ramp(y, -0.08, 0.09)))
        body = (1.0 - arm) * (1.0 - leg)
        weights = {"hips": body * (1.0 - upper), "chest": body * upper * (1.0 - head),
                   "head": body * upper * head}
        leg *= 1.0 - arm
        shin, toe = 1.0 - ramp(z, 0.23, 0.34), 1.0 - ramp(z, 0.047, 0.116)
        weights.update({
            f"thigh.{side}": leg * (1.0 - shin),
            f"shin.{side}": leg * shin * (1.0 - toe),
            f"foot.{side}": leg * shin * toe,
        })
        forearm, hand = 1.0 - ramp(z, 0.49, 0.635), 1.0 - ramp(z, 0.32, 0.45)
        weights.update({
            f"upper_arm.{side}": arm * (1.0 - forearm),
            f"forearm.{side}": arm * forearm * (1.0 - hand),
            f"hand.{side}": arm * forearm * hand,
        })
        for name, weight in weights.items():
            if weight > 0.0:
                groups[name].add([vertex.index], weight, "REPLACE")
    bend = obj.modifiers.new("Forest goblin rig", "ARMATURE")
    bend.object = rig
    return rig


def goblin_pose(clip, phase):
    if clip == "walk":
        beat = phase * tau
        stride = cos(beat)
        angles = {"hips": (0, 5 * stride, 8 * stride), "chest": (7, -4 * stride, -9 * stride),
                  "head": (-4, 0, 7 * stride), "upper_arm.R": (-13 * stride, 0, 0),
                  "upper_arm.L": (13 * stride, 0, 0)}
        for side, angle in (("L", beat), ("R", beat + pi)):
            leg = cos(angle)
            bend = max(0.0, sin(angle))
            angles[f"thigh.{side}"] = (-25 * leg, 0, 0)
            angles[f"shin.{side}"] = (27 * bend, 0, 0)
            angles[f"foot.{side}"] = (-16 * bend + 8 * leg, 0, 0)
        return angles, (0.02 * stride, 0, 0.016 * abs(sin(beat)))
    if clip == "swipe":
        wind = ramp(phase, 0.0, 0.40) * (1.0 - ramp(phase, 0.40, 0.57))
        hit = ramp(phase, 0.40, 0.56) * (1.0 - ramp(phase, 0.68, 1.0))
        return {
            "hips": (11 * hit, 0, 12 * wind - 18 * hit),
            "chest": (-13 * wind + 27 * hit, 6 * wind, 24 * wind - 39 * hit),
            "head": (5 * wind - 14 * hit, 0, 19 * hit),
            "upper_arm.R": (54 * wind - 78 * hit, 22 * wind, 19 * wind - 40 * hit),
            "forearm.R": (-64 * wind - 17 * hit, 3 * wind, -7 * hit),
            "hand.R": (-10 * hit, 0, -16 * hit),
            "upper_arm.L": (-15 * wind + 28 * hit, 11 * hit, -19 * hit),
            "thigh.L": (-19 * hit, 0, 0),
            "shin.L": (14 * hit, 0, 0),
        }, (0, 0.033 * wind - 0.067 * hit, -0.035 * wind - 0.019 * hit)
    if clip == "hurt":
        hit = 1.0 - ramp(phase, 0.06, 1.0)
        return {"chest": (-24 * hit, 8 * hit, 0), "head": (-27 * hit, 0, 0),
                "upper_arm.L": (22 * hit, 0, -22 * hit), "upper_arm.R": (34 * hit, 0, 21 * hit),
                "thigh.R": (-7 * hit, 0, 0), "shin.L": (17 * hit, 0, 0)}, (0, 0.028 * hit, -0.022 * hit)
    if clip == "airborne":
        return {"root": (-24, 13, 0), "head": (-21, 0, 0), "upper_arm.L": (-38, 0, -21),
                "upper_arm.R": (-25, 0, 19), "thigh.L": (-41, 0, 0), "shin.L": (37, 0, 0),
                "thigh.R": (-17, 0, 0), "shin.R": (41, 0, 0)}, (0, 0, 0)
    if clip == "fall":
        lean = ramp(phase, 0.0, 0.84)
        return {"root": (-79 * lean, 17 * lean, -3 * lean), "chest": (-12 * lean, 0, 0),
                "head": (18 * lean, 0, 0), "thigh.R": (-26 * lean, 0, 0),
                "shin.R": (25 * lean, 0, 0), "shin.L": (18 * lean, 0, 0),
                "upper_arm.R": (-35 * lean, 0, 24 * lean),
                "upper_arm.L": (-48 * lean, 0, -17 * lean)}, (0, 0.105 * lean, 0.23 * lean)
    beat = sin(tau * phase)
    return {"chest": (4 * beat, 0, 2 * beat), "head": (-3 * beat, 0, -3 * beat),
            "forearm.R": (5 * beat, 0, 0), "forearm.L": (-4 * beat, 0, 0)}, (0, 0, 0.004 * beat)
