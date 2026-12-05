"""Export the forest goblin skin and four game motion clips from the authored mesh.

From the repository root:
    blender -b -t 4 --python-exit-code 1 --python scripts/export-forest-goblin.py
"""

from pathlib import Path
import sys

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import forest_duel_motion as motion

MODEL = Path(__file__).resolve().parents[1] / "docs/3d-assets/dungeons/mirkwood/monsters/grunt/model"
FPS = 50
# Nominal walk playback at 62 game units/s. Runtime advances it by distance.
CLIPS = (("Idle", "idle", 71), ("Walk", "walk", 42),
         ("Attack", "swipe", 26), ("Down", "fall", 13))


def make_action(rig, mesh, name, clip, count, floor, feet, stride):
    action = bpy.data.actions.new(name)
    action.use_fake_user = True
    rig.animation_data.action = action
    root = rig.pose.bones["root"]
    vertical = root.bone.matrix_local.to_quaternion().inverted() @ Vector((0, 0, 1))
    for index in range(count):
        frame = index + 1
        motion.set_goblin_pose(rig, clip, index / (count - 1), stride)
        bpy.context.view_layer.update()
        heights = motion.coordinates(mesh)[:, 1]
        root.location += vertical * motion.goblin_floor_offset(clip, heights, floor, feet)
        root.keyframe_insert(data_path="location", frame=frame, group=root.name)
        for bone in rig.pose.bones:
            bone.keyframe_insert(data_path="rotation_quaternion", frame=frame, group=bone.name)
    if clip == "swipe":
        action.pose_markers.new("Hit").frame = round((count - 1) * motion.GOBLIN_SWIPE_CONTACT) + 1
    slot = rig.animation_data.action_slot
    rig.animation_data.action = None
    track = rig.animation_data.nla_tracks.new()
    track.name = name
    strip = track.strips.new(name, 1, action)
    strip.action_slot = slot
    track.mute = True
    return action, slot


def main():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(MODEL / "goblin-scout.glb"), merge_vertices=True)
    mesh, = [obj for obj in bpy.context.scene.objects if obj.type == "MESH"]
    rig = motion.add_goblin_rig(mesh)
    mesh.parent = rig
    mesh.matrix_parent_inverse = rig.matrix_world.inverted()
    rig.show_in_front = True
    rig.data.display_type = "STICK"
    rig.animation_data_create()
    scene = bpy.context.scene
    scene.render.fps = FPS
    scene.frame_end = max(count for _, _, count in CLIPS)
    rest = motion.coordinates(mesh)
    floor = rest[:, 1].min()
    # The rasterizer maps 75 game units per world unit and gives the mesh a
    # height of 1.45. Keep the same stride on the editable mesh at its own scale.
    stride = 51 * (rest[:, 1].max() - floor) / (75 * 1.45)
    feet = rest[:, 1] < floor + .10
    actions = [make_action(rig, mesh, name, clip, count, floor, feet, stride)
               for name, clip, count in CLIPS]
    bpy.ops.object.select_all(action="DESELECT")
    rig.select_set(True)
    bpy.context.view_layer.objects.active = rig

    # Leave the idle action active in the editable Blender file.
    idle, slot = actions[0]
    rig.animation_data.action = idle
    rig.animation_data.action_slot = slot
    scene.frame_set(1)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(MODEL / "goblin-scout-rig.blend"))

    rig.animation_data.action = None
    for track in rig.animation_data.nla_tracks:
        track.mute = False
    bpy.ops.export_scene.gltf(
        filepath=str(MODEL / "goblin-scout-rig.glb"), export_format="GLB",
        export_animation_mode="NLA_TRACKS", export_animations=True,
        export_force_sampling=True, export_frame_range=False, export_anim_slide_to_zero=True,
    )


if __name__ == "__main__":
    main()
