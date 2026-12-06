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


def blade_axes(obj, rig):
    bone = rig.data.bones["sword.R"]
    group = obj.vertex_groups["sword.R"].index
    blade = np.array([
        tuple(vertex.co)
        for vertex in obj.data.vertices
        if any(influence.group == group and influence.weight > 0.95 for influence in vertex.groups)
    ])
    points = blade - np.asarray(bone.head_local)
    direction = points[np.argmax(np.linalg.norm(points, axis=1))]
    length = np.linalg.norm(direction)
    along = direction / length
    depths = points @ along
    # Fit the cross-section of the blade away from the guard and tip.
    middle = (depths > 0.58 * length) & (depths < 0.79 * length)
    across = points[middle] - depths[middle, None] * along
    _, widths, axes = np.linalg.svd(across - across.mean(axis=0), full_matrices=False)
    assert widths[0] > 1.5 * widths[1], "sword blade has no clear broad face"
    face = Vector(np.cross(along, axes[0])).normalized()
    inverse = bone.matrix_local.to_quaternion().inverted()
    return inverse @ Vector(direction), inverse @ face


def blade_direction(yaw, pitch):
    yaw, pitch = radians(yaw), radians(pitch)
    return Vector((sin(yaw) * cos(pitch), -cos(yaw) * cos(pitch), sin(pitch)))


def aim_blade(rig, axis, yaw, pitch):
    bpy.context.view_layer.update()
    sword = rig.pose.bones["sword.R"]
    transform = sword.matrix.to_quaternion()
    correction = (transform @ axis).normalized().rotation_difference(blade_direction(yaw, pitch))
    sword.rotation_quaternion = transform.inverted() @ correction @ transform


# Palm centres in the original model's neutral pose. The ghost hand is larger,
# so each centre is calibrated separately from the wrists.
PALM_CENTRES = {
    "R": Vector((-0.174, -0.010, 0.499)),
    "L": Vector((0.219, -0.027, 0.466)),
}
GRIP_SEATS = {"R": -0.012, "L": -0.081}
CARRY_GRIP_SEAT = -0.034


def hold_sword(rig, grip, blade_axes, blade_angles):
    # Use the grip's rest orientation to keep the fist and the hilt locked
    # together. Control blade roll independently of pitch and direction.
    _, sword_rest, arms = grip
    arm = arms["R"]
    upper, lower, hand, _, _, hand_rest, palm = arm
    axis, face = blade_axes
    sword = rig.pose.bones["sword.R"]
    direction = blade_direction(*blade_angles)
    aim = (sword_rest @ axis).normalized().rotation_difference(direction)
    natural = aim @ sword_rest
    normal = natural @ face
    across = Vector((1, 0, 0))
    broadside = (across - direction * across.dot(direction)).normalized()
    if normal.dot(broadside) < 0:
        broadside.negate()
    rotation = normal.rotation_difference(broadside) @ natural

    bpy.context.view_layer.update()
    palm_target = (hand.matrix @ palm) + Vector((0.003, 0.022, -0.014))
    hand_rotation = rotation @ sword_rest.inverted() @ hand_rest
    wrist = palm_target - hand_rotation @ palm
    guide = lower.head - upper.head
    place_wrist(rig, arm, wrist, hand_rotation, guide)
    bpy.context.view_layer.update()

    placed_palm = hand.matrix @ palm
    assert (placed_palm - palm_target).length < 0.016, "carrying wrist is beyond its reach"
    origin = placed_palm - direction * CARRY_GRIP_SEAT
    sword.matrix = Matrix.LocRotScale(origin, rotation, Vector((1, 1, 1)))
    bpy.context.view_layer.update()
    seat = sword.head + (sword.matrix.to_quaternion() @ axis).normalized() * CARRY_GRIP_SEAT
    # Confirm both positional contact and the calibrated relative wrist roll.
    relative = sword.matrix.to_quaternion().inverted() @ hand.matrix.to_quaternion()
    neutral = sword_rest.inverted() @ hand_rest
    assert abs(relative.dot(neutral)) > 0.9999, "carrying hand lost its grip orientation"
    assert abs((sword.matrix.to_quaternion() @ face).dot(broadside)) > 0.9999
    return (placed_palm - seat).length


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


def place_wrist(rig, arm, wrist, orientation, elbow_guide):
    upper, lower, hand, first, second, _, _ = arm
    shoulder = upper.head.copy()
    direction = wrist - shoulder
    along = direction.normalized()
    minimum = abs(first.length - second.length) + 0.001
    maximum = first.length + second.length - 0.001
    distance = max(minimum, min(maximum, direction.length))
    wrist = shoulder + along * distance
    pole = (elbow_guide - along * along.dot(elbow_guide)).normalized()
    projected = (first.length_squared + distance * distance - second.length_squared) / (2.0 * distance)
    lift = max(0.0, first.length_squared - projected * projected) ** 0.5
    elbow = shoulder + along * projected + pole * lift
    steer_bone(rig, upper.name, upper.bone.matrix_local.to_quaternion().inverted() @ first, elbow - shoulder)
    bpy.context.view_layer.update()
    steer_bone(rig, lower.name, lower.bone.matrix_local.to_quaternion().inverted() @ second, wrist - lower.head)
    bpy.context.view_layer.update()
    # Share the hand rotation with the forearm about its long axis. This
    # keeps the elbow position and avoids concentrating the roll at the wrist.
    axis = (hand.head - lower.head).normalized()
    difference = orientation @ hand.matrix.to_quaternion().inverted()
    projected = Vector((difference.x, difference.y, difference.z)).dot(axis)
    twist = Quaternion((difference.w, *(axis * projected))).normalized()
    parent_rotation = lower.matrix.to_quaternion()
    lower.rotation_quaternion = lower.rotation_quaternion @ parent_rotation.inverted() @ (
        Quaternion().slerp(twist, 0.46)
    ) @ parent_rotation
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


# Per-hand roll, shoulder reach/lift, and elbow guide in side/forward/up axes.
# Together these describe the wind-up, extension and recovery of each arm.
READY_ARMS = (12, -42, 0., 0., 0., 0., .72, .16, -.60, .72, .16, -.60)
CUT_ARMS = (22, -54, .021, -.012, .016, -.019, .52, -.31, -.72, .93, .21, -.11)
RETURN_ARMS = (-7, -24, -.014, .008, .018, .018, .94, .08, .14, .54, -.40, -.35)
RAISED_ARMS = (2, -29, .010, .025, .016, .031, .73, -.24, .02, .69, -.31, .12)
COMBO_ARMS = {
    "slash": (
        (0.00, READY_ARMS),
        (0.24, (-12, -20, -.015, .021, .010, .012, .96, .36, .39, .59, -.15, .07)),
        (0.41, (5, -42, .030, .010, .021, .003, .53, -.53, -.10, .58, -.36, -.36)),
        (0.54, (28, -59, .031, -.018, .025, -.020, .47, -.37, -.64, .91, .28, -.05)),
        (0.76, CUT_ARMS),
        (1.00, CUT_ARMS),
    ),
    "reverse": (
        (0.00, CUT_ARMS),
        (0.20, CUT_ARMS),
        (0.36, (6, -43, .034, .001, .037, .006, .40, -.62, -.74, .44, -.64, -.74)),
        (0.48, (1, -34, .017, .010, .025, .017, .66, -.38, -.36, .67, -.72, -.32)),
        (0.64, (-13, -18, -.018, .016, .024, .022, .97, .14, .30, .53, -.46, -.19)),
        (0.81, RETURN_ARMS),
        (1.00, RETURN_ARMS),
    ),
    "heavy": (
        (0.00, RETURN_ARMS),
        (0.24, (20, -58, -.012, -.022, -.005, -.016, .88, .32, -.47, .82, .25, -.59)),
        (0.38, (13, -48, .030, -.007, .028, -.010, .39, -.41, -.72, .52, -.25, -.59)),
        (0.55, (-2, -28, .019, .028, .019, .027, .76, -.28, .06, .69, -.38, .10)),
        (0.66, RAISED_ARMS),
        (1.00, RAISED_ARMS),
    ),
}


def move_shoulder(rig, side, reach, lift):
    clavicle = rig.pose.bones[f"clavicle.{side}"]
    shoulder = rig.pose.bones[f"upper_arm.{side}"]
    arm_axis = shoulder.bone.head_local - clavicle.bone.head_local
    guide = shoulder.head - clavicle.head + Vector((0., -reach, lift))
    steer_bone(rig, clavicle.name, clavicle.bone.matrix_local.to_quaternion().inverted() @ arm_axis, guide)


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
    progress = min(1.0, phase / ACTIVE_COMBO_END)
    right_roll, left_roll, rr, rz, lr, lz, rx, ry, ru, lx, ly, lu = interpolate_keys(
        progress, COMBO_ARMS[clip]
    )
    guides = {
        "R": (right_roll, rr, rz, Vector((-rx, ry, ru))),
        "L": (left_roll, lr, lz, Vector((lx, ly, lu))),
    }
    hands = {}
    for side, arm in arms.items():
        _, _, hand, first, second, neutral, palm = arm
        roll, reach, lift, _ = guides[side]
        move_shoulder(rig, side, reach * amount, lift * amount)
        bpy.context.view_layer.update()
        wrap = Quaternion(unit, radians(roll))
        orientation = wrap @ relative @ neutral
        seat = unit * GRIP_SEATS[side]
        offset = seat - orientation @ palm
        reach = (first.length + second.length) * 0.985
        hands[side] = (hand.head.copy(), hand.matrix.to_quaternion(), orientation, offset, reach)

    target = Vector(interpolate_keys(progress, GRIP_PATHS[clip]))
    for _ in range(12):
        for side, arm in arms.items():
            _, _, _, offset, reach = hands[side]
            shoulder = arm[0].head
            delta = target + offset - shoulder
            if delta.length > reach:
                target = shoulder - offset + delta.normalized() * reach
    hilt_origin = initial.translation.lerp(target, amount)
    hilt_rotation = initial.to_quaternion().slerp(rotation, amount)
    hilt_axis = (hilt_rotation @ blade_axis).normalized()
    for side, arm in arms.items():
        wrist, initial_hand, orientation, _, _ = hands[side]
        _, _, _, guide = guides[side]
        # The dominant hand follows the hilt first. The off hand reaches for
        # its seat after the lift and releases before the sword returns.
        contact = ramp(amount, 0.0, .60) if side == "R" else ramp(amount, .14, 1.0)
        hand_rotation = initial_hand.slerp(orientation, contact)
        seat = hilt_origin + hilt_axis * GRIP_SEATS[side]
        desired = seat - hand_rotation @ arm[-1]
        neutral_guide = Vector((-.72 if side == "R" else .72, .16, -.60))
        place_wrist(rig, arm, wrist.lerp(desired, contact), hand_rotation,
                    neutral_guide.lerp(guide, contact))

    bpy.context.view_layer.update()
    sword.matrix = Matrix.LocRotScale(hilt_origin, hilt_rotation, Vector((1, 1, 1)))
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
    if not running:
        cycle = phase * tau
        reach = cos(cycle)
        transfer = cos(2 * cycle - 0.42)
        # The left arm swings with the opposite foot, with a little lag.
        # Carry the sword near the right hip and keep the upper body steady.
        free_arm = cos(cycle - 0.28)
        angles = with_stance({
            "pelvis": (1, -2 + 1.5 * reach, 7 + 3.4 * reach),
            "chest": (2 - 0.7 * transfer, -0.7 * reach, -7 - 3.0 * reach),
            "head": (-1.3 + 0.45 * transfer, -0.5 * reach, 1.0 * reach),
            "upper_arm.R": (22 - 1.2 * reach, -2, 5),
            "forearm.R": (24 + 1.35 * sin(cycle - 0.65), -1, 0),
            "upper_arm.L": (20 + 5 * free_arm, 0, -2),
            "forearm.L": (19 - 2.5 * max(0, -free_arm), 0, 0),
        })
        # Let the lead heel reach out ahead of the hips. Keep the front knee
        # open through the transfer while the rear heel is still lifting.
        step_phase = (phase * 2.0) % 1.0
        landing = 1.0 - ramp(min(step_phase, 1.0 - step_phase), 0.0, 0.24)
        loading = ramp(step_phase, 0.0, 0.12) * (1.0 - ramp(step_phase, 0.15, 0.43))
        midstance = ramp(step_phase, 0.21, 0.48) * (1.0 - ramp(step_phase, 0.65, 0.89))
        rise = (0.0067 if phase % 1.0 < 0.5 else 0.0059) * midstance
        early_support = (0.0070 + 0.0017 * reach) * loading
        hip_height = -0.012 - 0.010 * transfer + rise + 0.0055 * landing + early_support
        shift = (0.011 * sin(cycle), 0.009 * landing, hip_height)
        blade = (5 + 1.4 * sin(cycle - 0.65), -34 + 1.25 * sin(cycle - 0.90))
        return angles, shift, blade

    swing = cos(phase * tau)
    angles = with_stance({
        "pelvis": (0, 1.4 * swing, 4 * swing),
        "chest": (13, 0, -3.5 * swing),
        "head": (-8, 0, 2 * swing),
        "upper_arm.R": (17 + 5 * swing, 0, 0),
        "forearm.R": (19, 0, 0),
        "upper_arm.L": (-17 * swing, 0, -2),
        "forearm.L": (-12, 0, 0),
    })
    step = abs(sin(phase * tau))
    shift = (0.009 * swing, 0.0, -0.028 + step * 0.024)
    blade = (-23 + swing * 5, -46)
    return angles, shift, blade


def steer_bone(rig, name, axis, target):
    bpy.context.view_layer.update()
    bone = rig.pose.bones[name]
    orientation = bone.matrix.to_quaternion()
    delta = (orientation @ axis).normalized().rotation_difference(target.normalized())
    bone.rotation_quaternion = bone.rotation_quaternion @ orientation.inverted() @ delta @ orientation


def plant_leg(
    rig, side, forward, lift, width=0.0, foot_angle=0.0, turn=0.0,
    sole_pivot=None, knee_turn=None,
):
    thigh, shin, foot = (rig.pose.bones[f"{part}.{side}"] for part in ("thigh", "shin", "foot"))
    hip_rest, knee_rest, ankle_rest = (bone.bone.head_local for bone in (thigh, shin, foot))
    heading = radians(turn)
    rotation = Euler((radians(foot_angle), 0, heading)).to_quaternion()
    ankle = ankle_rest + Vector((width, -forward, lift))
    if sole_pivot is not None:
        # Apply the standing toe angle to the pivot before comparing it to
        # the pitched foot. Switching between heel and toe at zero pitch
        # should never shift the ankle.
        level_rotation = Quaternion((0, 0, 1), heading)
        ankle += level_rotation @ sole_pivot - rotation @ sole_pivot
    bpy.context.view_layer.update()
    hip = thigh.head.copy()
    line = ankle - hip
    direct = line.normalized()
    femur = knee_rest - hip_rest
    calf = ankle_rest - knee_rest
    upper, lower = femur.length, calf.length
    reach = min(line.length, upper + lower - 0.001)
    ankle = hip + direct * reach
    bend_heading = heading if knee_turn is None else radians(knee_turn)
    plane = Vector((sin(bend_heading), -cos(bend_heading), 0))
    pole = (plane - direct * direct.dot(plane)).normalized()
    along = (upper * upper + reach * reach - lower * lower) / (2.0 * reach)
    bend = max(0.0, upper * upper - along * along) ** 0.5
    knee = hip + direct * along + pole * bend
    steer_bone(rig, thigh.name, thigh.bone.matrix_local.to_quaternion().inverted() @ femur, knee - hip)
    bpy.context.view_layer.update()
    steer_bone(rig, shin.name, shin.bone.matrix_local.to_quaternion().inverted() @ calf, ankle - shin.head)
    bpy.context.view_layer.update()
    rest = foot.bone.matrix_local.to_quaternion()
    foot.rotation_quaternion = foot.rotation_quaternion @ foot.matrix.to_quaternion().inverted() @ rotation @ rest
    return line.length - reach


def swordsman_steps(rig, phase, stride):
    support = 0.61
    for side, offset in (("L", 0.0), ("R", 0.5)):
        t = (phase + offset) % 1.0
        swing = max(0.0, (t - support) / (1.0 - support))
        # Keep contact distance-driven. Lift and bring the rear foot forward
        # early in swing so it can straighten into the next heel contact.
        advance = swing + 0.38 * swing * (1.0 - swing)
        forward = stride * (support * 0.5 - t + ease(advance))
        lift = 0.035 * sin(pi * advance) ** 2
        if t < support:
            pitch = -11 * (1.0 - ramp(t, 0.0, 0.11)) + 24 * ramp(t, 0.40, support)
        else:
            pitch = 24 * (1.0 - ramp(advance, 0.0, 0.49)) - 11 * ramp(advance, 0.52, 1.0)
        # Pivot about the actual sole height, using heel and toe positions from
        # this model's boots. Both pivots produce the same ankle at flat contact.
        boot = rig.data.bones[f"foot.{side}"].head_local
        sole_pivot = Vector((0, (0.054 if pitch < 0 else -0.085) - boot.y, -boot.z))
        # The neutral GLB has a wide, externally rotated stance. Put each
        # boot on a track beneath its hip and let the swinging boot pass
        # slightly inward while the support boot stays on its track.
        left = side == "L"
        side_sign = 1 if left else -1
        hip_x = rig.data.bones[f"thigh.{side}"].head_local.x
        width = hip_x - boot.x + side_sign * (0.018 - 0.005 * sin(pi * swing))
        error = plant_leg(
            rig, side, forward, lift, width, foot_angle=pitch, turn=-10 if left else 9,
            sole_pivot=sole_pivot, knee_turn=side_sign * 4,
        )
        assert error < 0.008, f"{side} boot beyond leg reach at {phase:.3f}: {error:.4f}"
        if t <= 0.065 or 0.25 <= t <= 0.31:
            bpy.context.view_layer.update()
            hip, knee, ankle = (rig.pose.bones[f"{part}.{side}"].head for part in ("thigh", "shin", "foot"))
            knee_limit = 16 if t <= 0.065 else 11
            bend = (knee - hip).angle(ankle - knee)
            assert bend < radians(knee_limit), f"{side} knee stayed bent at {phase:.3f}"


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
            lift = (0.090 if running else 0.030) * sin(pi * swing)
        angle = sin(2.0 * pi * swing) * (21 if running else 11)
        turn = (0 if running else (5 if side == "L" else -5))
        plant_leg(rig, side, forward, lift, foot_angle=angle, turn=turn)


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


# Root offset (right, back, up), then added pelvis and chest rotations.
# The tilt through the hips and spine transfers weight over the planted leg.
FIRST_WEIGHT = (-.032, -.045, -.049, (5, -8, 16), (5, 8, -14))
SECOND_WEIGHT = (.035, .013, -.067, (-5, 9, -17), (-8, -10, 15))
HEAVY_WEIGHT = (-.036, .006, -.067, (-10, -9, 11), (-16, 6, -13))
NEUTRAL_WEIGHT = (0., 0., 0., (0, 0, 0), (0, 0, 0))
COMBO_WEIGHT = {
    "slash": (
        (0.00, NEUTRAL_WEIGHT),
        (0.24, (.045, .047, -.060, (-2, 10, -18), (-13, -12, 18))),
        (0.38, (-.010, -.019, -.025, (2, -5, 16), (6, 2, -11))),
        (0.47, (-.041, -.052, -.057, (6, -10, 20), (8, 11, -16))),
        (0.73, FIRST_WEIGHT),
        (1.00, FIRST_WEIGHT),
    ),
    "reverse": (
        (0.00, FIRST_WEIGHT),
        (0.22, FIRST_WEIGHT),
        (0.36, (-.041, -.048, -.035, (5, -8, 16), (4, 7, -9))),
        (0.44, (-.014, -.020, -.053, (2, -4, 4), (4, 4, -1))),
        (0.65, SECOND_WEIGHT),
        (1.00, SECOND_WEIGHT),
    ),
    "heavy": (
        (0.00, SECOND_WEIGHT),
        (0.18, (.055, .041, -.097, (9, 11, -6), (-8, -10, 13))),
        (0.28, (.022, .013, -.097, (8, 6, 14), (-7, -5, 7))),
        (0.41, (-.039, -.053, -.066, (6, -10, 15), (11, 9, -9))),
        (0.54, (-.035, -.004, -.063, (-8, -10, 14), (-12, 9, -11))),
        (0.67, HEAVY_WEIGHT),
        (1.00, HEAVY_WEIGHT),
    ),
}


def combo_weight(angles, shift, clip, phase):
    active = phase / ACTIVE_COMBO_END
    root_keys = []
    pelvis_keys = []
    chest_keys = []
    recovery = (
        (1.08, (-.020, -.041, -.046, (2, -4, 3), (1, 3, -3))),
        (1.18, (.013, -.002, -.028, (1, 3, -3), (1, -3, 4))),
        (1.0 / ACTIVE_COMBO_END, NEUTRAL_WEIGHT),
    )
    for at, (x, y, z, pelvis, chest) in (*COMBO_WEIGHT[clip], *recovery):
        root_keys.append((at, (x, y, z)))
        pelvis_keys.append((at, pelvis))
        chest_keys.append((at, chest))
    for bone, keys in (("pelvis", pelvis_keys), ("chest", chest_keys)):
        angles[bone] = tuple(a + b for a, b in zip(angles[bone], interpolate_keys(active, keys)))
    return tuple(a + b for a, b in zip(shift, interpolate_keys(active, root_keys)))


# Each foot key contains forward distance, lift, lateral offset, pitch and yaw.
# The right boot leads. Negative pitch brings the heel down first and positive
# pitch leaves the ball of the foot planted as the heel rises.
READY_LEAD = (.045, 0., -.006, 0., 0.)
READY_REAR = (-.045, 0., .006, 0., 0.)
CUT_LEAD = (.202, 0., -.035, 0., -12.)
CUT_REAR = (-.123, 0., .025, 16., 21.)
RETURN_LEAD = (.202, 0., -.035, 11., -4.)
RETURN_REAR = (-.045, 0., .049, 0., 25.)
HEAVY_LEAD = (.234, 0., -.054, 0., -13.)
HEAVY_REAR = (-.045, 0., .049, 24., 25.)
COMBO_FEET = {
    "slash": (
        (
            (0.00, READY_LEAD), (0.24, READY_LEAD),
            (0.32, (.106, .067, -.023, -17., -10.)),
            (0.41, (.202, 0., -.035, -13., -12.)),
            (0.49, CUT_LEAD), (1.00, CUT_LEAD),
        ),
        (
            (0.00, READY_REAR), (0.08, READY_REAR),
            (0.16, (-.081, .042, .014, 6., 13.)),
            (0.24, (-.123, 0., .025, 0., 21.)),
            (0.44, CUT_REAR), (1.00, CUT_REAR),
        ),
    ),
    "reverse": (
        (
            (0.00, CUT_LEAD), (0.40, CUT_LEAD),
            (0.65, RETURN_LEAD), (1.00, RETURN_LEAD),
        ),
        (
            (0.00, CUT_REAR), (0.34, CUT_REAR),
            (0.44, (-.123, 0., .025, 22., 21.)),
            (0.54, (-.093, .063, .040, 6., 24.)),
            (0.63, RETURN_REAR), (1.00, RETURN_REAR),
        ),
    ),
    "heavy": (
        (
            (0.00, RETURN_LEAD), (0.18, (.202, 0., -.035, 8., -4.)),
            (0.29, (.173, .073, -.047, -14., -11.)),
            (0.38, (.234, 0., -.054, -12., -13.)),
            (0.46, HEAVY_LEAD), (1.00, HEAVY_LEAD),
        ),
        (
            (0.00, RETURN_REAR), (0.18, (-.045, 0., .049, 9., 25.)),
            (0.35, (-.045, 0., .049, 26., 25.)),
            (0.57, HEAVY_REAR), (1.00, HEAVY_REAR),
        ),
    ),
}

# Heel and ball positions measured on the source mesh, in armature space.
# The rig's foot bones extend past the boots and do not locate the pivots.
BOOT_CONTACT = {
    "R": (Vector((-.089, .034, .004)), Vector((-.115, -.074, .008))),
    "L": (Vector(( .131, .036, .003)), Vector(( .159, -.073, .008))),
}


def combo_boot(rig, side, control):
    forward, lift, width, pitch, yaw = control
    heel, ball = BOOT_CONTACT[side]
    foot = rig.data.bones[f"foot.{side}"]
    # Move the ankle by the inverse pivot displacement. A turned boot can
    # peel off the ground or land on its heel without the contact point skating.
    pivot = (ball if pitch >= 0 else heel) - foot.head_local
    pitch_rotation = Quaternion((1, 0, 0), radians(pitch))
    yaw_rotation = Quaternion((0, 0, 1), radians(yaw))
    centre = (heel + ball) * .5 - foot.head_local
    shift = yaw_rotation @ (pitch_rotation @ pivot - pivot + centre) - centre
    return plant_leg(rig, side, forward + shift.y, lift - shift.z, width - shift.x, pitch, yaw)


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
    lead_keys, rear_keys = COMBO_FEET[clip]
    active = phase / ACTIVE_COMBO_END
    # Subtract the simulation's forward travel from the planted rear foot.
    travel = lunge_distance * ramp(active, 0.20, 0.38) if clip == "heavy" else 0.0
    if phase > ACTIVE_COMBO_END:
        rear, _, rear_width, pitch, yaw = rear_keys[-1][1]
        rear -= travel
        rear_keys = (
            (0.00, (rear, 0., rear_width, pitch, yaw)),
            (0.28, (rear * .55, .068, rear_width * .6, -4., yaw * .55)),
            (0.54, READY_REAR),
            (1.00, READY_REAR),
        )
        lead, _, lead_width, pitch, yaw = lead_keys[-1][1]
        lead_keys = (
            (0.00, lead_keys[-1][1]),
            (0.54, (lead, 0., lead_width, 11., yaw)),
            (0.78, (lead * .61, .057, lead_width * .49, -9., yaw * .45)),
            (1.00, READY_LEAD),
        )
        active = (phase - ACTIVE_COMBO_END) / (1.0 - ACTIVE_COMBO_END)
        travel = 0.0
    lead = interpolate_keys(active, lead_keys)
    rear = interpolate_keys(active, rear_keys)
    feet = (("R", lead), ("L", (rear[0] - travel, *rear[1:])))
    errors = [(control[1], combo_boot(rig, side, control)) for side, control in feet]
    support_error = max(error for lift, error in errors if lift < 0.001)
    assert support_error < .012, f"{clip} at {phase:.3f}: supporting boot misses by {support_error:.4f}"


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
        "pelvis": (1, -2, 2),
        "chest": (3 + 1.8 * breath, 3, -4),
        "upper_arm.R": (21, -2, 5),
        "forearm.R": (23 + 1.6 * breath, -1, 0),
        "upper_arm.L": (7, 0, 4),
        "forearm.L": (7 - 1.2 * breath, 0, 0),
        "head": (-1.0 * breath, 0, 2),
    }), (0, 0, -0.020 + 0.004 * breath), (-11 + breath, -42 + 1.5 * breath)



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
        hip, knee, ankle = end(.087, .087, .458), end(.137, -.027, .316), end(.136, .124, .076)
        shoulder, elbow, wrist = end(.151, .101, .744), end(.221, .128, .638), end(.334, .088, .444)
        bone(f"thigh.{side}", hip, knee, "hips")
        bone(f"shin.{side}", knee, ankle, f"thigh.{side}")
        bone(f"foot.{side}", ankle, end(.164, -.012, .023), f"shin.{side}")
        bone(f"upper_arm.{side}", shoulder, elbow, "chest")
        bone(f"forearm.{side}", elbow, wrist, f"upper_arm.{side}")
        bone(f"hand.{side}", wrist, end(.342, .104, .251), f"forearm.{side}")
    bpy.ops.object.mode_set(mode="OBJECT")

    groups = {bone.name: obj.vertex_groups.new(name=bone.name) for bone in armature.bones}
    for vertex in obj.data.vertices:
        x, y, z = vertex.co
        side = "L" if x >= 0 else "R"
        edge = .125 + max(0.0, .73 - z) * .27
        arm = ramp(abs(x), edge, edge + .064) * (1.0 - ramp(z, .742, .778))
        # The curved fingers extend inward of the knuckles. Bind the entire
        # grip silhouette to the hand instead of to the hip or trouser hem.
        grip = ramp(abs(x), .246, .275) * ramp(z, .190, .226) * (1.0 - ramp(z, .42, .48))
        arm = max(arm, grip)
        leg = (1.0 - ramp(z, .405, .525)) * ramp(abs(x), .042, .107)
        cloth = ramp(y, .147, .204) * ramp(z, .206, .30)
        leg *= 1.0 - cloth
        upper = ramp(z, .48, .655)
        face = (1.0 - ramp(y, -.155, -.084)) * ramp(z, .608, .69)
        head = max(ramp(z, .742, .84), face)
        # Beard, ears and fern crown move with the head as a unit.
        upper = max(upper, face)
        arm *= 1.0 - head
        body = (1.0 - arm) * (1.0 - leg)
        weights = {"hips": body * (1.0 - upper), "chest": body * upper * (1.0 - head),
                   "head": body * upper * head}
        leg *= 1.0 - arm
        shin, toe = 1.0 - ramp(z, .27, .37), 1.0 - ramp(z, .046, .117)
        weights.update({
            f"thigh.{side}": leg * (1.0 - shin),
            f"shin.{side}": leg * shin * (1.0 - toe),
            f"foot.{side}": leg * shin * toe,
        })
        forearm, hand = 1.0 - ramp(z, .586, .682), 1.0 - ramp(z, .407, .483)
        weights.update({
            f"upper_arm.{side}": arm * (1.0 - forearm),
            f"forearm.{side}": arm * forearm * (1.0 - hand),
            f"hand.{side}": arm * forearm * hand,
        })
        # Share the same four normalized influences between glTF and the
        # simulation's mesh baker.
        strongest = sorted(weights.items(), key=lambda influence: influence[1], reverse=True)[:4]
        total = sum(weight for _, weight in strongest)
        for name, weight in strongest:
            if weight > 0.0:
                groups[name].add([vertex.index], weight / total, "REPLACE")
    bend = obj.modifiers.new("Forest goblin rig", "ARMATURE")
    bend.object = rig
    return rig


# Playback gives the claws' contact the same beat as the in-game damage.
GOBLIN_SWIPE_CONTACT = 0.56


def goblin_pose(clip, phase):
    beat = phase * tau
    if clip == "walk":
        stride = cos(beat)
        arms = sin(beat)
        return {
            "hips": (2, 5 * stride, 7 * stride),
            "chest": (9, -7 * stride, -12 * stride),
            "head": (-6, 2 * stride, 5 * stride),
            "upper_arm.R": (-10 + 20 * arms, -4, 4),
            "upper_arm.L": (-10 - 20 * arms, 4, -4),
            "forearm.R": (-12 - 9 * arms, 0, 0),
            "forearm.L": (-12 + 9 * arms, 0, 0),
        }, (.019 * stride, 0, -.041 + .021 * abs(sin(beat)))
    if clip == "swipe":
        wind = ramp(phase, .04, .34) * (1.0 - ramp(phase, .37, GOBLIN_SWIPE_CONTACT))
        hit = ramp(phase, .37, GOBLIN_SWIPE_CONTACT) * (1.0 - ramp(phase, .69, 1.0))
        follow = ramp(phase, GOBLIN_SWIPE_CONTACT, .69) * (1.0 - ramp(phase, .75, 1.0))
        return {
            "hips": (6 * wind + 15 * hit, -8 * wind + 6 * hit, 14 * wind - 26 * hit),
            "chest": (-15 * wind + 29 * hit, 11 * wind - 11 * hit, 27 * wind - 40 * hit),
            "head": (10 * wind - 20 * hit, 0, -15 * wind + 23 * hit),
            "upper_arm.R": (50 * wind - 83 * hit, 27 * wind + 4 * hit, 27 * wind - 44 * hit),
            "forearm.R": (-71 * wind - 17 * hit + 31 * follow, 6 * wind + 14 * hit, -11 * hit),
            "hand.R": (-7 * wind - 14 * hit, 4 * wind, -19 * hit),
            "upper_arm.L": (-21 * wind + 27 * hit, 4 * wind + 10 * hit, 8 * wind - 21 * hit),
            "forearm.L": (-22 * wind + 9 * hit, 0, 15 * hit),
        }, (.023 * wind - .040 * hit, .039 * wind - .085 * hit, -.018 - .044 * wind - .060 * hit)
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
        buckle = ramp(phase, 0, .20) * (1.0 - ramp(phase, .22, .72))
        lean = ramp(phase, .12, .79)
        land = ramp(phase, .65, .90)
        return {
            "root": (-111 * lean, 9 * lean, -7 * lean),
            "hips": (9 * buckle - 4 * lean, 8 * buckle, 12 * lean),
            "chest": (-15 * buckle - 9 * lean + 7 * land, 3 * lean, -12 * buckle),
            "head": (-17 * buckle + 18 * land, -9 * lean, 7 * land),
            "thigh.R": (-34 * buckle - 22 * lean + 23 * land, -7 * land, 5 * lean),
            "shin.R": (38 * buckle + 31 * lean - 22 * land, 0, 0),
            "thigh.L": (-22 * buckle - 10 * lean + 13 * land, 8 * land, -9 * lean),
            "shin.L": (30 * buckle + 22 * lean - 16 * land, 0, 0),
            "upper_arm.R": (-37 * lean + 19 * buckle + 39 * land, 11 * land, 29 * lean),
            "forearm.R": (-19 * buckle + 11 * land, 0, 0),
            "upper_arm.L": (-35 * lean - 21 * buckle + 36 * land, -9 * land, -29 * lean),
            "forearm.L": (-14 * buckle + 15 * land, 0, 0),
        }, (-.026 * lean, -.44 * lean + .019 * buckle, .24 * lean - .048 * buckle)
    breath = (1.0 - cos(beat)) * .5
    return {
        "hips": (-breath, 0, 0), "chest": (4 * breath, 0, 2 * sin(beat)),
        "head": (-3 * breath, -2 * sin(beat), -3 * sin(beat)),
        "upper_arm.R": (2 * breath, 0, 3 * sin(beat)),
        "upper_arm.L": (2 * breath, 0, 3 * sin(beat)),
        "forearm.R": (5 * breath, 0, 0), "forearm.L": (4 * breath, 0, 0),
    }, (0, 0, -.018 + .008 * breath)


def extend_goblin_claw(rig, phase):
    extension = ramp(phase, .39, GOBLIN_SWIPE_CONTACT) * (1.0 - ramp(phase, .68, .94))
    if extension <= 0.0:
        return
    bpy.context.view_layer.update()
    upper, lower, hand = (rig.pose.bones[f"{part}.R"] for part in ("upper_arm", "forearm", "hand"))
    first = lower.bone.head_local - upper.bone.head_local
    second = hand.bone.head_local - lower.bone.head_local
    target = upper.head + Vector((-.122, -.302, -.108))
    orientation = hand.matrix.to_quaternion()
    aim = hand.tail - hand.head
    correction = aim.rotation_difference(Vector((-.10, -.97, -.22)))
    place_wrist(rig, (upper, lower, hand, first, second, None, None),
                hand.head.lerp(target, extension), orientation.slerp(correction @ orientation, extension),
                Vector((-.59, .18, -.83)))


def set_goblin_pose(rig, clip, phase, stride):
    angles, shift = goblin_pose(clip, phase)
    set_pose(rig, angles, shift)
    if clip == "walk":
        walk_legs(rig, phase, stride, running=False)
    elif clip == "swipe":
        # Push from the right boot; hit after the left boot has caught the step.
        step = ramp(phase, .35, GOBLIN_SWIPE_CONTACT) * (1.0 - ramp(phase, .72, 1.0))
        lift = .057 * ramp(phase, .35, .47) * (1.0 - ramp(phase, .47, GOBLIN_SWIPE_CONTACT))
        lift += .041 * ramp(phase, .73, .85) * (1.0 - ramp(phase, .85, 1.0))
        plant_leg(rig, "L", .115 * step, lift, .007 * step, -9 * lift / .057)
        plant_leg(rig, "R", 0., 0.)
        extend_goblin_claw(rig, phase)
    elif clip == "idle":
        plant_leg(rig, "L", 0., 0.)
        plant_leg(rig, "R", 0., 0.)


def goblin_floor_offset(clip, pose_height, floor, feet):
    if clip == "airborne":
        return 0.
    if clip == "fall":
        return floor - pose_height.min()
    return floor - pose_height[feet].min()


def coordinates(obj):
    evaluated = obj.evaluated_get(bpy.context.evaluated_depsgraph_get())
    vertices = evaluated.data.vertices
    data = np.empty(len(vertices) * 3, dtype=np.float32)
    vertices.foreach_get("co", data)
    matrix = np.asarray(evaluated.matrix_world)
    world = data.reshape(-1, 3) @ matrix[:3, :3].T + matrix[:3, 3]
    result = world[:, [0, 2, 1]]
    result[:, 2] *= -1.0
    return result
