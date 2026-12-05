"""Bake authored GLBs for the native software rasterizer with Blender 4.5.

Run from the repository root:
    blender -b -t 4 --python-exit-code 1 --python scripts/bake-forest-duel.py
"""

from pathlib import Path
import struct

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
    bpy.context.view_layer.objects.active = obj
    reduction = obj.modifiers.new(name="Runtime triangle budget", type="DECIMATE")
    reduction.ratio = min(1.0, limit / len(obj.data.polygons))
    bpy.ops.object.modifier_move_to_index(modifier=reduction.name, index=0)
    bpy.ops.object.modifier_apply(modifier=reduction.name)


def sample_base_color(mesh):
    # The source GLBs use one base-color texture referenced by the Principled shader.
    (material,) = mesh.materials
    shader = next(node for node in material.node_tree.nodes if node.type == "BSDF_PRINCIPLED")
    texture = shader.inputs["Base Color"].links[0].from_node.image
    width, height = texture.size
    pixels = np.empty(width * height * 4, dtype=np.float32)
    texture.pixels.foreach_get(pixels)
    pixels = pixels.reshape(height, width, 4)
    uvs = np.empty(len(mesh.loops) * 2, dtype=np.float32)
    mesh.uv_layers.active.uv.foreach_get("vector", uvs)
    loops = np.array([t.loops for t in mesh.loop_triangles])
    uv = (uvs.reshape(-1, 2)[loops].mean(axis=1) % 1.0)
    x = np.minimum((uv[:, 0] * width).astype(int), width - 1)
    y = np.minimum((uv[:, 1] * height).astype(int), height - 1)
    # Blender exposes color-managed texels in linear space. Average enough
    # neighboring samples for the small on-screen triangles, then encode sRGB.
    offsets = np.array([-2, 0, 2])
    neighborhood = pixels[
        (y[:, None, None] + offsets[:, None]) % height,
        (x[:, None, None] + offsets[None, :]) % width,
        :3,
    ]
    linear = np.clip(neighborhood.mean(axis=(1, 2)), 0.0, 1.0)
    srgb = np.where(linear <= 0.0031308, 12.92 * linear, 1.055 * linear**(1 / 2.4) - 0.055)
    return (srgb * 255.0).round().clip(0, 255).astype("u1")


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
    colors = sample_base_color(mesh)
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
    # differ. Color is stored per triangle, so UV splits do not need to survive.
    used_vertices, indices = np.unique(indices, return_inverse=True)
    positions = np.stack(samples)[:, used_vertices, :]
    assert positions.shape[1:] == (len(used_vertices), 3)
    positions[:, :, 1] -= floor
    quantized = np.rint(positions * scale * 4096.0)
    assert np.abs(quantized).max() < 32768
    trajectories = quantized.astype("<i2").transpose(1, 0, 2).reshape(len(used_vertices), -1)
    _, first, remap = np.unique(trajectories, axis=0, return_index=True, return_inverse=True)
    positions = quantized[:, first, :].astype("<i2")
    indices = remap[indices].reshape(-1, 3).astype("<u2")

    path = OUTPUT / (name + ".mesh")
    OUTPUT.mkdir(parents=True, exist_ok=True)
    with path.open("wb") as file:
        file.write(struct.pack("<4sII", b"FDM1", len(first), len(indices)))
        file.write(indices.tobytes())
        file.write(colors.tobytes())
        file.write(positions.tobytes())
    print(f"{path.name}: {len(indices)} triangles, {len(first)} vertices, {len(samples)} frames")



if __name__ == "__main__":
    for spec in MODEL_SPECS:
        bake(*spec)
