//! Compact triangle and animation data baked from the project's authored GLBs.

use super::mesh::{v, Pose, Rasterizer, Texture, TexturedVertex, Vec3};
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
            ActorMesh::read(SWORDSMAN_MESH, SWORDSMAN_COLOR, 52).expect("baked swordsman mesh")
        }),
        GOBLIN.get_or_init(|| {
            ActorMesh::read(GOBLIN_MESH, GOBLIN_COLOR, 1).expect("baked goblin mesh")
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
    texture: Texture,
}

impl ActorMesh {
    fn read(bytes: &[u8], jpeg: &[u8], frame_count: usize) -> Option<Self> {
        let bytes = bytes.strip_prefix(b"FDM2")?;
        let read_count = |data: &[u8]| Some(u32::from_le_bytes(data.try_into().ok()?) as usize);
        let vertex_count = read_count(bytes.get(..4)?)?;
        let face_count = read_count(bytes.get(4..8)?)?;
        if vertex_count == 0 || vertex_count > usize::from(u16::MAX) || face_count == 0 {
            return None;
        }
        let (topology, bytes) = bytes
            .get(8..)?
            .split_at_checked(face_count.checked_mul(6)?)?;
        let (uvs, bytes) = bytes.split_at_checked(face_count.checked_mul(12)?)?;
        let vertex_records = frame_count.checked_mul(vertex_count)?;
        let (positions, normals) = bytes.split_at_checked(vertex_records.checked_mul(6)?)?;
        if normals.len() != vertex_records.checked_mul(3)? {
            return None;
        }

        let read_pair = |data: &[u8], offset| [data[offset], data[offset + 1]];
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
                        let [x, y, z] = [0, 2, 4].map(|offset| {
                            f32::from(i16::from_le_bytes(read_pair(record, offset))) / 4096.0
                        });
                        let [nx, ny, nz] = [0, 1, 2].map(|i| f32::from(normal[i] as i8) / 127.0);
                        Vertex {
                            position: v(x, y, z),
                            normal: v(nx, ny, nz),
                        }
                    })
                    .collect()
            })
            .collect();
        Some(Self {
            faces,
            frames,
            texture: Texture::decode(jpeg)?,
        })
    }

    pub fn draw(&self, raster: &mut Rasterizer<'_>, pose: Pose, frame: f32, flash: bool) {
        let index = frame as usize;
        let from = &self.frames[index];
        let to = &self.frames[(index + 1).min(self.frames.len() - 1)];
        let mix = frame.fract();
        for Face { corners, uv } in &self.faces {
            let vertices = std::array::from_fn(|corner| {
                let i = corners[corner];
                let (a, b) = (from[i], to[i]);
                TexturedVertex {
                    position: a.position + (b.position - a.position) * mix,
                    normal: a.normal + (b.normal - a.normal) * mix,
                    uv: uv[corner],
                }
            });
            raster.render_textured(vertices, pose, &self.texture, flash);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::actors;
    use std::collections::HashMap;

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
        for frames in [0..16, 16..32, 32..52] {
            let first = &swordsman.frames[frames.start];
            assert!(swordsman.frames[frames].iter().any(|frame| {
                frame.iter().zip(first).any(|(a, b)| {
                    let delta = a.position - b.position;
                    delta.x.abs() + delta.y.abs() + delta.z.abs() > 0.05
                })
            }));
        }
    }
}
