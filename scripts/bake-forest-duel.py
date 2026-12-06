"""Bake authored GLBs for the native software rasterizer with Blender 4.5.

Run from the repository root:
    blender -b -t 4 --python-exit-code 1 --python scripts/bake-forest-duel.py
"""

from pathlib import Path
import struct
import sys

import bmesh
import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import forest_duel_motion as motion

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "docs/3d-assets"
OUTPUT = ROOT / "assets/models/forest-duel"
MODEL_SPECS = (
    (
        "swordsman",
        "player/four-path-swordsman/model/four-path-swordsman-rig.glb",
        9_000,
        2.1,
        (
            ("idle", 9), ("walk", 33), ("run", 17), ("slash", 41),
            ("reverse", 41), ("heavy", 41), ("up", 21), ("jump", 13),
            ("air_slash", 19), ("hurt", 13), ("fall", 15),
            ("skill_slash", 26), ("skill_reverse", 26), ("skill_heavy", 26),
        ),
    ),
    (
        "goblin",
        "dungeons/mirkwood/monsters/grunt/model/goblin-scout.glb",
        7_000,
        1.45,
        (
            ("idle", 9), ("walk", 17), ("swipe", 21), ("hurt", 13),
            ("airborne", 1), ("fall", 15),
        ),
    ),
)


def decimate(obj, limit):
    # glTF can duplicate the same position for UVs or custom normals. Weld
    # those copies before decimation so adjacent faces collapse together.
    # UVs live on Blender face corners and remain distinct across their seams.
    source = bmesh.new()
    try:
        source.from_mesh(obj.data)
        bmesh.ops.remove_doubles(source, verts=list(source.verts), dist=0.000005)
        source.to_mesh(obj.data)
    finally:
        source.free()
    obj.data.update()
    bpy.context.view_layer.objects.active = obj
    reduction = obj.modifiers.new(name="Runtime triangle budget", type="DECIMATE")
    reduction.ratio = min(1.0, limit / len(obj.data.polygons))
    bpy.ops.object.modifier_move_to_index(modifier=reduction.name, index=0)
    bpy.ops.object.modifier_apply(modifier=reduction.name)


def texture_coordinates(mesh):
    uvs = np.empty(len(mesh.loops) * 2, dtype=np.float32)
    mesh.uv_layers.active.uv.foreach_get("vector", uvs)
    # Blender's UV origin is bottom-left. The packed JPEG starts at top-left.
    uvs = uvs.reshape(-1, 2)
    uvs[:, 1] = 1.0 - uvs[:, 1]
    assert uvs.min() >= -0.0001 and uvs.max() <= 1.0001
    loops = np.array([tri.loops for tri in mesh.loop_triangles])
    return np.rint(uvs[loops].clip(0, 1) * 65535).astype("<u2")


def base_color_jpeg(mesh):
    (material,) = mesh.materials
    shader = next(node for node in material.node_tree.nodes if node.type == "BSDF_PRINCIPLED")
    packed = shader.inputs["Base Color"].links[0].from_node.image.packed_file.data
    assert packed.startswith(b"\xff\xd8"), "expected embedded JPEG base color"
    return packed


def smooth_normals(positions, indices):
    # Weld shading across UV seams. Use more than one face to light the surface
    # so small variations in triangle direction do not become speckling.
    rest_grid = np.rint(positions[0] * 2048)
    welds, inverse = np.unique(rest_grid, axis=0, return_inverse=True)
    inverse = inverse.reshape(-1)
    vertex_faces = inverse[indices]
    frames = []
    for frame in positions:
        triangles = frame[indices]
        normals = np.cross(triangles[:, 1] - triangles[:, 0], triangles[:, 2] - triangles[:, 0])
        averages = np.zeros((len(welds), 3), dtype=np.float32)
        for corners in vertex_faces.T:
            np.add.at(averages, corners, normals)
        lengths = np.linalg.norm(averages, axis=1, keepdims=True)
        directions = (averages / np.maximum(lengths, 1e-12))[inverse]
        frames.append(np.rint(directions * 127).astype("i1"))
    return np.stack(frames)


def bake(name, source, limit, height, clips):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(SOURCE / source))
    obj = max(
        (obj for obj in bpy.context.scene.objects if obj.type == "MESH"),
        key=lambda obj: len(obj.data.polygons),
    )
    decimate(obj, limit)
    player = name == "swordsman"
    rig = obj.find_armature() if player else motion.add_goblin_rig(obj)
    blade_axes = motion.blade_axes(obj, rig) if player else (None, None)
    blade_axis, _ = blade_axes
    if player:
        motion.extend_hilt(obj, rig, blade_axis)
    mesh = obj.data
    mesh.calc_loop_triangles()
    indices = np.array([tuple(t.vertices) for t in mesh.loop_triangles], dtype="<u2")
    assert indices.size and len(mesh.vertices) < 65_536
    uvs = texture_coordinates(mesh)
    texture = base_color_jpeg(mesh)
    if rig.animation_data:
        rig.animation_data.use_nla = False
        rig.animation_data.action = None
    motion.set_pose(rig, {})
    bpy.context.view_layer.update()
    reference = motion.coordinates(obj)
    floor = reference[:, 1].min()
    scale = height / (reference[:, 1].max() - floor)
    foot_vertices = reference[:, 1] < floor + 0.10
    grip_setup = motion.prepare_grip(rig, blade_axis) if player else None
    samples = []
    sword_samples = []
    grip_checks = []
    carry_checks = []
    for clip, count in clips:
        pose_name = clip.removeprefix("skill_")
        for phase in np.linspace(0.0, 1.0, count):
            if player:
                angles, shift, blade = motion.player_pose(pose_name, phase)
                if clip in motion.COMBOS:
                    shift = motion.combo_weight(angles, shift, clip, phase)
                    blade = motion.combo_blade(clip, phase)
                motion.set_pose(rig, angles, shift)
                if clip == "idle":
                    motion.plant_leg(rig, "L", 0.078, 0.0, width=-0.058, turn=-7, knee_turn=5)
                    motion.plant_leg(rig, "R", -0.065, 0.0, width=0.050, turn=6, knee_turn=-5)
                elif clip == "walk":
                    # Cycle distances match the walk and run values in motion.rs.
                    motion.swordsman_steps(rig, phase, 84.0 / (75.0 * scale))
                elif clip == "run":
                    motion.walk_legs(rig, phase, 118.0 / (75.0 * scale), running=True)
                elif clip in motion.COMBOS:
                    # The final hit travels 26 game units in core-rs training.
                    motion.combo_legs(rig, clip, phase, 26.0 / (75.0 * scale))
                elif pose_name in motion.COMBOS:
                    motion.skill_legs(rig, pose_name, phase)
                if clip in ("idle", "walk"):
                    carry_checks.append(motion.hold_sword(rig, grip_setup, blade_axes, blade))
                    if clip == "walk":
                        _, _, arms = grip_setup
                        _, _, hand, _, _, _, palm = arms["L"]
                        hip = rig.pose.bones["pelvis"].head
                        offset = ((hand.matrix @ palm) - hip) * scale
                        assert offset.z < -0.15 and offset.y > -0.075, "left hand rose out of the walking swing"
                        assert offset.x < 0.38, "left hand swung too far sideways"
                else:
                    motion.aim_blade(rig, blade_axis, *blade)
                if clip in motion.COMBOS:
                    error = motion.two_handed_pose(rig, grip_setup, blade_axis, blade, clip, phase)
                    if error is not None:
                        grip_checks.append(error)
            else:
                # Match MotionCycles' 51 game units per goblin gait cycle.
                motion.set_goblin_pose(rig, clip, phase, 51.0 / (75.0 * scale))
            bpy.context.view_layer.update()
            pose = motion.coordinates(obj)
            offset = 0.0
            if not player:
                offset = motion.goblin_floor_offset(clip, pose[:, 1], floor, foot_vertices)
            elif clip == "fall":
                offset = max(0.0, floor - pose[:, 1].min())
            elif clip not in ("jump", "airborne", "air_slash"):
                offset = floor - pose[foot_vertices, 1].min()
            pose[:, 1] += offset
            samples.append(pose)
            if player:
                bone = rig.pose.bones["sword.R"]
                grip = bone.head
                tip = grip + (bone.matrix.to_quaternion() @ blade_axis)
                points = np.array([tuple(rig.matrix_world @ point) for point in (grip, tip)])
                points = points[:, [0, 2, 1]]
                points[:, 1] += offset - floor
                points[:, 2] *= -1.0
                sword_samples.append(np.rint(points * scale * 4096.0).astype("<i2"))
    # Collapse coincident vertices, retaining seams where the animated positions
    # differ. UVs are stored per corner, so they survive position welding.
    used_vertices, indices = np.unique(indices, return_inverse=True)
    positions = np.stack(samples)[:, used_vertices, :]
    assert positions.shape[1:] == (len(used_vertices), 3)
    positions[:, :, 1] -= floor
    quantized = np.rint(positions * scale * 4096.0)
    assert np.abs(quantized).max() < 32768
    trajectories = quantized.astype("<i2").transpose(1, 0, 2).reshape(len(used_vertices), -1)
    _, first, remap = np.unique(trajectories, axis=0, return_index=True, return_inverse=True)
    indices = remap[indices].reshape(-1, 3).astype("<u2")
    normals = smooth_normals(positions[:, first, :], indices)
    positions = quantized[:, first, :].astype("<i2")

    path = OUTPUT / (name + ".mesh")
    OUTPUT.mkdir(parents=True, exist_ok=True)
    (OUTPUT / (name + "-base-color.jpg")).write_bytes(texture)
    with path.open("wb") as file:
        file.write(struct.pack("<4sIII", b"FDM4", len(first), len(indices), len(clips)))
        file.write(np.array([count for _, count in clips], dtype="<u2").tobytes())
        file.write(indices.tobytes())
        file.write(uvs.tobytes())
        file.write(positions.tobytes())
        file.write(normals.tobytes())
        if player:
            file.write(np.stack(sword_samples).tobytes())
    print(f"{path.name}: {len(indices)} triangles, {len(first)} vertices, {len(samples)} frames")
    if player:
        assert carry_checks and max(carry_checks) * scale < 0.001, "right hand lost the hilt"
        print(f"Checked the carrying grip in {len(carry_checks)} frames")
        assert len(grip_checks) >= 90, "missing two-handed contact checks"
        millimeters = max(grip_checks) * scale * 1000.0
        print(f"Checked both palms in {len(grip_checks)} frames; largest gap {millimeters:.2f} mm")


if __name__ == "__main__":
    for spec in MODEL_SPECS:
        bake(*spec)
