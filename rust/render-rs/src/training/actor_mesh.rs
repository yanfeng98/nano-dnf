//! Compact triangle and animation data baked from the project's authored GLBs.

use super::mesh::{trail_light, v, Mesh, Pose, Rasterizer, Texture, TexturedVertex, Vec3};
use super::motion::{GoblinClip, PlayerClip};
use std::ops::Range;
use std::sync::OnceLock;

const SWORDSMAN_MESH: &[u8] =
    include_bytes!("../../../../assets/models/forest-duel/swordsman.mesh");
const SWORDSMAN_COLOR: &[u8] =
    include_bytes!("../../../../assets/models/forest-duel/swordsman-base-color.jpg");
const GOBLIN_MESH: &[u8] = include_bytes!("../../../../assets/models/forest-duel/goblin.mesh");
const GOBLIN_COLOR: &[u8] =
    include_bytes!("../../../../assets/models/forest-duel/goblin-base-color.jpg");

pub(super) fn actors() -> (&'static ActorMesh, &'static ActorMesh) {
    static SWORDSMAN: OnceLock<ActorMesh> = OnceLock::new();
    static GOBLIN: OnceLock<ActorMesh> = OnceLock::new();
    (
        SWORDSMAN.get_or_init(|| {
            ActorMesh::read(
                SWORDSMAN_MESH,
                SWORDSMAN_COLOR,
                PlayerClip::SkillHeavy as usize + 1,
                true,
            )
            .expect("baked swordsman mesh")
        }),
        GOBLIN.get_or_init(|| {
            ActorMesh::read(
                GOBLIN_MESH,
                GOBLIN_COLOR,
                GoblinClip::Fall as usize + 1,
                false,
            )
            .expect("baked goblin mesh")
        }),
    )
}

struct Face {
    corners: [usize; 3],
    uv: [[f32; 2]; 3],
}

#[derive(Clone, Copy)]
struct Vertex {
    position: Vec3,
    normal: Vec3,
}

pub(super) struct ActorMesh {
    faces: Vec<Face>,
    frames: Vec<Vec<Vertex>>,
    clips: Vec<Range<usize>>,
    blades: Vec<[Vec3; 2]>,
    texture: Texture,
}

impl ActorMesh {
    fn read(bytes: &[u8], jpeg: &[u8], expected_clips: usize, has_blade: bool) -> Option<Self> {
        let bytes = bytes.strip_prefix(b"FDM4")?;
        let read_count = |data: &[u8]| Some(u32::from_le_bytes(data.try_into().ok()?) as usize);
        let vertex_count = read_count(bytes.get(..4)?)?;
        let face_count = read_count(bytes.get(4..8)?)?;
        if vertex_count == 0 || vertex_count > usize::from(u16::MAX) || face_count == 0 {
            return None;
        }
        let clip_count = read_count(bytes.get(8..12)?)?;
        if clip_count != expected_clips {
            return None;
        }
        let (counts, bytes) = bytes.get(12..)?.split_at_checked(clip_count * 2)?;
        let mut frame_count = 0usize;
        let clips = counts
            .chunks_exact(2)
            .map(|bytes| {
                let count = usize::from(u16::from_le_bytes([bytes[0], bytes[1]]));
                let start = frame_count;
                frame_count = frame_count.checked_add(count)?;
                (count > 0).then_some(start..frame_count)
            })
            .collect::<Option<_>>()?;
        let (topology, bytes) = bytes.split_at_checked(face_count.checked_mul(6)?)?;
        let (uvs, bytes) = bytes.split_at_checked(face_count.checked_mul(12)?)?;
        let vertex_records = frame_count.checked_mul(vertex_count)?;
        let (positions, bytes) = bytes.split_at_checked(vertex_records.checked_mul(6)?)?;
        let (normals, blades) = bytes.split_at_checked(vertex_records.checked_mul(3)?)?;
        if blades.len() != usize::from(has_blade) * frame_count.checked_mul(12)? {
            return None;
        }

        let read_pair = |data: &[u8], offset| [data[offset], data[offset + 1]];
        let position = |record: &[u8]| {
            let [x, y, z] = [0, 2, 4]
                .map(|offset| f32::from(i16::from_le_bytes(read_pair(record, offset))) / 4096.0);
            v(x, y, z)
        };
        let faces = topology
            .chunks_exact(6)
            .zip(uvs.chunks_exact(12))
            .map(|(record, uv)| {
                let corners = [0, 2, 4]
                    .map(|offset| usize::from(u16::from_le_bytes(read_pair(record, offset))));
                let uv = [0, 4, 8].map(|offset| {
                    [offset, offset + 2]
                        .map(|index| f32::from(u16::from_le_bytes(read_pair(uv, index))) / 65535.0)
                });
                (corners.iter().all(|corner| *corner < vertex_count))
                    .then_some(Face { corners, uv })
            })
            .collect::<Option<_>>()?;
        let frames = positions
            .chunks_exact(vertex_count * 6)
            .zip(normals.chunks_exact(vertex_count * 3))
            .map(|(positions, normals)| {
                positions
                    .chunks_exact(6)
                    .zip(normals.chunks_exact(3))
                    .map(|(record, normal)| {
                        let [nx, ny, nz] = [0, 1, 2].map(|i| f32::from(normal[i] as i8) / 127.0);
                        Vertex {
                            position: position(record),
                            normal: v(nx, ny, nz),
                        }
                    })
                    .collect()
            })
            .collect();
        Some(Self {
            faces,
            frames,
            clips,
            blades: blades
                .chunks_exact(12)
                .map(|sample| [position(&sample[..6]), position(&sample[6..])])
                .collect(),
            texture: Texture::decode(jpeg)?,
        })
    }

    pub fn draw(
        &self,
        raster: &mut Rasterizer<'_>,
        pose: Pose,
        clip: usize,
        phase: f32,
        flash: bool,
        blend: Option<(usize, f32, f32)>,
    ) {
        let sample = |clip, phase| {
            let (from, to, mix) = self.frame_at(clip, phase);
            (&self.frames[from], &self.frames[to], mix)
        };
        let (from, to, mix) = sample(clip, phase);
        let blend = blend.map(|(clip, phase, weight)| (sample(clip, phase), weight));
        for Face { corners, uv } in &self.faces {
            let vertices = std::array::from_fn(|corner| {
                let i = corners[corner];
                let (a, b) = (from[i], to[i]);
                let mut position = a.position + (b.position - a.position) * mix;
                let mut normal = a.normal + (b.normal - a.normal) * mix;
                if let Some(((from, to, mix), weight)) = blend {
                    let (a, b) = (from[i], to[i]);
                    position = position
                        + (a.position + (b.position - a.position) * mix - position) * weight;
                    normal = normal + (a.normal + (b.normal - a.normal) * mix - normal) * weight;
                }
                TexturedVertex {
                    position,
                    normal,
                    uv: uv[corner],
                }
            });
            raster.render_textured(vertices, pose, &self.texture, flash);
        }
    }
    fn frame_at(&self, clip: usize, phase: f32) -> (usize, usize, f32) {
        let frames = &self.clips[clip];
        let end = frames.end - 1;
        let frame = phase.clamp(0.0, 1.0) * (end - frames.start) as f32;
        let index = frames.start + frame as usize;
        (index, (index + 1).min(end), frame.fract())
    }

    fn blade_at(&self, clip: PlayerClip, phase: f32) -> [Vec3; 2] {
        let (start, end, mix) = self.frame_at(clip as usize, phase);
        std::array::from_fn(|point| {
            let a = self.blades[start][point];
            a + (self.blades[end][point] - a) * mix
        })
    }

    pub fn sword_trail(
        &self,
        raster: &mut Rasterizer<'_>,
        pose: Pose,
        clip: PlayerClip,
        phase: f32,
    ) {
        if !matches!(
            clip,
            PlayerClip::Slash
                | PlayerClip::Reverse
                | PlayerClip::Heavy
                | PlayerClip::Up
                | PlayerClip::AirSlash
                | PlayerClip::SkillSlash
                | PlayerClip::SkillReverse
                | PlayerClip::SkillHeavy
        ) || !(0.24..0.73).contains(&phase)
        {
            return;
        }
        let leading = phase.min(0.62);
        let trailing = (phase - 0.19).max(0.20);
        let fade = ((0.73 - phase) / 0.11).clamp(0.0, 1.0);
        let mut ribbon = Mesh::default();
        let segment = |t: f32| {
            let [grip, tip] = self.blade_at(clip, clip.sample(trailing + (leading - trailing) * t));
            let blade = tip - grip;
            [grip + blade * (0.90 - 0.15 * t), grip + blade * 0.97, tip]
        };
        let mut previous = segment(0.0);
        for i in 1..=6 {
            let progress = i as f32 / 6.0;
            let current = segment(progress);
            let alpha = fade * progress;
            ribbon.quad(
                previous[0],
                previous[1],
                current[1],
                current[0],
                trail_light((alpha * 45.0) as u8),
            );
            ribbon.quad(
                previous[1],
                previous[2],
                current[2],
                current[1],
                trail_light((alpha * 130.0) as u8),
            );
            previous = current;
        }
        raster.render(&ribbon, pose);
    }
}

#[cfg(test)]
mod tests {
    use super::actors;
    use std::collections::HashMap;

    #[test]
    fn upslash_sweeps_the_blade_upward_through_the_contact_pose() {
        let swordsman = actors().0;
        let relative_height = |phase| {
            let [grip, tip] = swordsman.blade_at(super::PlayerClip::Up, phase);
            tip.y - grip.y
        };
        assert!(relative_height(0.19) < -0.35);
        assert!(relative_height(0.54) > 0.35);
    }

    #[test]
    fn opening_blade_sweeps_high_then_low_and_second_reaches_before_returning() {
        use super::PlayerClip;
        let swordsman = actors().0;
        let relative = |clip: PlayerClip, phase| {
            let [grip, tip] = swordsman.blade_at(clip, clip.sample(phase));
            tip - grip
        };
        assert!(relative(PlayerClip::Slash, 0.41).y > 0.25);
        assert!(relative(PlayerClip::Slash, 0.53).y < -0.25);
        assert!(relative(PlayerClip::Reverse, 0.36).z > 0.45);
        assert!(relative(PlayerClip::Reverse, 0.62).z < -0.25);
    }

    #[test]
    fn normal_combo_preserves_the_large_sword_arcs() {
        use super::PlayerClip;
        let swordsman = actors().0;
        let tip = |clip: PlayerClip, phase| swordsman.blade_at(clip, clip.sample(phase))[1];
        let opening_high = tip(PlayerClip::Slash, 0.35);
        let opening_low = tip(PlayerClip::Slash, 0.53);
        assert!(opening_high.y - opening_low.y > 1.60);

        let second_reach = tip(PlayerClip::Reverse, 0.36);
        let second_return = tip(PlayerClip::Reverse, 0.64);
        assert!(second_reach.z > 1.70 && second_return.z < -0.70);

        let rising_low = tip(PlayerClip::Heavy, 0.29);
        let rising_high = tip(PlayerClip::Heavy, 0.55);
        assert!(rising_low.y < 0.20 && rising_high.y > 3.07);
    }

    #[test]
    fn third_combo_cut_finishes_high_and_the_first_two_chain_without_a_pose_jump() {
        use super::PlayerClip;
        let swordsman = actors().0;
        let [grip, tip] = swordsman.blade_at(PlayerClip::Heavy, PlayerClip::Heavy.sample(0.80));
        let finish = tip - grip;
        assert!(finish.y > 0.95 && finish.z > 0.42);
        for (end, start) in [
            (PlayerClip::Slash, PlayerClip::Reverse),
            (PlayerClip::Reverse, PlayerClip::Heavy),
        ] {
            let from = swordsman.blade_at(end, end.sample(1.0));
            let to = swordsman.blade_at(start, 0.0);
            for (previous, next) in from.into_iter().zip(to) {
                let diff = previous - next;
                assert!(diff.x.abs() + diff.y.abs() + diff.z.abs() < 0.015);
            }
            let frames = &swordsman.clips[end as usize];
            let active_end = (end.sample(1.0) * (frames.len() - 1) as f32).round() as usize;
            let before = &swordsman.frames[frames.start + active_end];
            let after = &swordsman.frames[swordsman.clips[start as usize].start];
            let largest_jump = before
                .iter()
                .zip(after)
                .map(|(a, b)| {
                    let delta = a.position - b.position;
                    delta.x.abs() + delta.y.abs() + delta.z.abs()
                })
                .fold(0.0_f32, f32::max);
            assert!(largest_jump < 0.015, "{end:?} to {start:?}: {largest_jump}");
        }
    }

    #[test]
    fn low_sword_carry_loops_and_keeps_the_tip_clear_of_the_ground() {
        use super::PlayerClip;
        let swordsman = actors().0;
        for clip in [PlayerClip::Idle, PlayerClip::Walk] {
            let range = &swordsman.clips[clip as usize];
            let first = &swordsman.frames[range.start];
            let last = &swordsman.frames[range.end - 1];
            assert!(first.iter().zip(last).all(|(a, b)| {
                let delta = a.position - b.position;
                delta.x.abs() + delta.y.abs() + delta.z.abs() < 0.002
            }));
            let tip_height = if clip == PlayerClip::Walk {
                0.26..0.52
            } else {
                0.08..0.36
            };
            for &[grip, tip] in &swordsman.blades[range.clone()] {
                assert!(tip_height.contains(&tip.y), "{clip:?}: {}", tip.y);
                assert!(grip.y - tip.y > 0.60 && tip.z - grip.z > 0.75);
            }
        }
    }

    #[test]
    fn goblin_steps_loop_and_down_pose_lands_at_the_actor() {
        use super::GoblinClip;
        let goblin = actors().1;
        for clip in [GoblinClip::Idle, GoblinClip::Walk] {
            let frames = &goblin.clips[clip as usize];
            let first = &goblin.frames[frames.start];
            let last = &goblin.frames[frames.end - 1];
            assert!(first.iter().zip(last).all(|(a, b)| {
                let diff = a.position - b.position;
                diff.x.abs() + diff.y.abs() + diff.z.abs() < 0.002
            }));
        }

        let height = |frame: &[super::Vertex]| {
            frame
                .iter()
                .map(|vertex| vertex.position.y)
                .fold(0.0_f32, f32::max)
        };
        let idle = &goblin.frames[goblin.clips[GoblinClip::Idle as usize].start];
        let down = &goblin.frames[goblin.clips[GoblinClip::Fall as usize].end - 1];
        assert!(height(down) < height(idle) * 0.65);
        assert!(down.iter().any(|vertex| vertex.position.y.abs() < 0.002));
        assert!(down.iter().any(|vertex| vertex.position.z > 0.15));
        assert!(down.iter().any(|vertex| vertex.position.z < -0.15));
    }

    #[test]
    fn baked_actor_surfaces_keep_uv_seams_welded() {
        let (swordsman, goblin) = actors();
        for actor in [swordsman, goblin] {
            let mut uses = HashMap::new();
            for [a, b, c] in actor.faces.iter().map(|face| face.corners) {
                for edge in [[a, b], [b, c], [c, a]] {
                    let [a, b] = edge;
                    if a != b {
                        *uses.entry((a.min(b), a.max(b))).or_insert(0) += 1;
                    }
                }
            }
            let open = uses.values().filter(|&&count| count == 1).count();
            assert!(open * 100 < uses.len(), "{open} unsealed edges");
        }
    }

    #[test]
    fn baked_combatants_have_geometry_and_distinct_motion_frames() {
        let (swordsman, goblin) = actors();
        assert!(!swordsman.faces.is_empty());
        assert!(!goblin.faces.is_empty());
        for actor in [swordsman, goblin] {
            for frames in actor.clips.iter().filter(|frames| frames.len() > 1) {
                let first = &actor.frames[frames.start];
                assert!(actor.frames[frames.clone()].iter().any(|frame| {
                    frame.iter().zip(first).any(|(a, b)| {
                        let delta = a.position - b.position;
                        delta.x.abs() + delta.y.abs() + delta.z.abs() > 0.005
                    })
                }));
            }
        }
    }
}
