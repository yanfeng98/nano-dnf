"""Editable poses for the two forest duel meshes, sampled by bake-forest-duel.py."""

from math import cos, pi, radians, sin, tau

import bpy
import numpy as np
from mathutils import Euler, Vector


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
    stride = 37 if running else 26
    angles = with_stance({
        "pelvis": (0, 2.5 * swing, 7 * swing),
        "chest": ((11 if running else 5), 0, -10 * swing),
        "head": (-6 if running else -2, 0, 5 * swing),
        "upper_arm.R": (7 * swing, 0, 0),
        "upper_arm.L": (-21 * swing, 0, -8 if running else -2),
        "forearm.L": (-18 if running else -5, 0, 0),
    })
    for side, sign in (("L", 1), ("R", -1)):
        turn = phase * tau + (0 if sign == 1 else pi)
        knee = max(0.0, sin(turn)) * (37 if running else 32)
        angles["thigh." + side] = (-stride * cos(turn) - 5, 0, sign * -4)
        angles["shin." + side] = (7 + knee, 0, 0)
        angles["foot." + side] = (-0.55 * knee + 10 * cos(turn), 0, 0)
    shift = (0.018 * swing, 0.0, -0.015 + abs(sin(phase * tau)) * 0.028)
    blade = (-23 + swing * 8, -13 if running else 2)
    return angles, shift, blade


# Four contact silhouettes. Keys are fractions of the simulation action,
# so animation follows the same contact window when attack speed changes.
STRIKES = {
    "slash": ((-125, 37), (16, -16), (97, -25), READY_BLADE),
    "reverse": ((87, 5), (14, -12), (-108, -32), READY_BLADE),
    "heavy": ((-155, 76), (8, -21), (18, -55), READY_BLADE),
    "up": ((-37, -66), (13, 3), (23, 76), READY_BLADE),
    "air_slash": ((-106, 23), (8, -16), (94, -39), READY_BLADE),
}


def interpolate_keys(phase, keys):
    for (start, a), (end, b) in zip(keys, keys[1:]):
        if phase <= end:
            blend = ramp(phase, start, end)
            return tuple(x + (y - x) * blend for x, y in zip(a, b))
    return keys[-1][1]


def player_strike(phase, name):
    wind, contact, trail, finish = STRIKES[name]
    blade = interpolate_keys(phase, (
        (0.00, READY_BLADE), (0.19, wind), (0.32, contact),
        (0.54, trail), (0.75, trail), (1.00, finish),
    ))
    charge = ramp(phase, 0.0, 0.19) * (1.0 - ramp(phase, 0.19, 0.34))
    strike = ramp(phase, 0.19, 0.35) * (1.0 - ramp(phase, 0.58, 1.0))
    reverse = -1 if name == "reverse" else 1
    upward = name == "up"
    heavy = name == "heavy"
    angles = with_stance({
        "pelvis": (3 + 8 * strike, 0, reverse * (16 * charge - 19 * strike)),
        "chest": ((16 if heavy else 7) * strike - 7 * charge,
                  -8 * strike, reverse * (27 * charge - 38 * strike)),
        "head": (-8 * charge - 3 * strike, 0, reverse * (13 * strike - 9 * charge)),
        "upper_arm.R": ((20 if upward else 26) * charge - (91 if upward else 52) * strike,
                        (11 if heavy else 6) * charge,
                        reverse * (29 * charge - 31 * strike)),
        "forearm.R": (-(25 if heavy else 20) * charge + 29 * strike, 8 * strike, -7 * strike),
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
