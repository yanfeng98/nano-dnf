"""Bake authored GLBs for the native software rasterizer with Blender 4.5.

Run from the repository root:
    blender -b -t 4 --python-exit-code 1 --python scripts/bake-forest-duel.py
"""

from pathlib import Path
import struct

import bmesh
import bpy
import numpy as np

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "docs/3d-assets"
OUTPUT = ROOT / "assets/models/forest-duel"
MODEL_SPECS = (
    (
        "swordsman",
        "player/four-path-swordsman/model/four-path-swordsman-rig.glb",
        9_000,
        2.1,
        (("Idle", 16), ("Walk", 16), ("Slash", 20)),
    ),
    (
        "goblin",
        "dungeons/mirkwood/monsters/grunt/model/goblin-scout.glb",
        7_000,
        1.45,
        (),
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


def bake(name, source, limit, height, clips):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(SOURCE / source))
    obj = max(
        (obj for obj in bpy.context.scene.objects if obj.type == "MESH"),
        key=lambda obj: len(obj.data.polygons),
    )
    decimate(obj, limit)
    mesh = obj.data
    mesh.calc_loop_triangles()
    indices = np.array([tuple(t.vertices) for t in mesh.loop_triangles], dtype="<u2")
    assert indices.size and len(mesh.vertices) < 65_536
    uvs = texture_coordinates(mesh)
    texture = base_color_jpeg(mesh)
    reference = coordinates(obj)
    floor = reference[:, 1].min()
    scale = height / (reference[:, 1].max() - floor)
    samples = []
    if clips:
        animations = obj.find_armature().animation_data
        animations.use_nla = False
        for clip, count in clips:
            action = bpy.data.actions[clip]
            animations.action = action
            animations.action_slot = action.slots[0]
            start, end = action.frame_range
            for frame in np.linspace(start, end, count):
                whole = int(frame)
                bpy.context.scene.frame_set(whole, subframe=frame - whole)
                samples.append(coordinates(obj))
    else:
        samples.append(reference)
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
        file.write(struct.pack("<4sII", b"FDM2", len(first), len(indices)))
        file.write(indices.tobytes())
        file.write(uvs.tobytes())
        file.write(positions.tobytes())
        file.write(normals.tobytes())
    print(f"{path.name}: {len(indices)} triangles, {len(first)} vertices, {len(samples)} frames")


if __name__ == "__main__":
    for spec in MODEL_SPECS:
        bake(*spec)
