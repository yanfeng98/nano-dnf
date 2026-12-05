//! Compact triangle and animation data baked from the project's authored GLBs.

use super::mesh::{color, v, Pose, Rasterizer, Vec3};
use std::sync::OnceLock;

const ASSETS: (&[u8], &[u8]) = (
    include_bytes!("../../../../assets/models/forest-duel/swordsman.mesh"),
    include_bytes!("../../../../assets/models/forest-duel/goblin.mesh"),
);

pub(super) fn actors() -> (&'static ActorMesh, &'static ActorMesh) {
    static SWORDSMAN: OnceLock<ActorMesh> = OnceLock::new();
    static GOBLIN: OnceLock<ActorMesh> = OnceLock::new();
    (
        SWORDSMAN.get_or_init(|| ActorMesh::read(ASSETS.0, 52).expect("baked swordsman mesh")),
        GOBLIN.get_or_init(|| ActorMesh::read(ASSETS.1, 1).expect("baked goblin mesh")),
    )
}

struct Face {
    corners: [usize; 3],
    rgb: [u8; 3],
}

pub(super) struct ActorMesh {
    faces: Vec<Face>,
    frames: Vec<Vec<Vec3>>,
}

impl ActorMesh {
    fn read(bytes: &[u8], frame_count: usize) -> Option<Self> {
        let bytes = bytes.strip_prefix(b"FDM1")?;
        let read_count = |data: &[u8]| Some(u32::from_le_bytes(data.try_into().ok()?) as usize);
        let vertex_count = read_count(bytes.get(..4)?)?;
        let face_count = read_count(bytes.get(4..8)?)?;
        if vertex_count == 0 || vertex_count > usize::from(u16::MAX) || face_count == 0 {
            return None;
        }
        let (topology, bytes) = bytes
            .get(8..)?
            .split_at_checked(face_count.checked_mul(6)?)?;
        let (colors, vertices) = bytes.split_at_checked(face_count.checked_mul(3)?)?;
        if vertices.len() != frame_count.checked_mul(vertex_count)?.checked_mul(6)? {
            return None;
        }
        let read_pair = |data: &[u8], offset| [data[offset], data[offset + 1]];
        let faces = topology
            .chunks_exact(6)
            .zip(colors.chunks_exact(3))
            .map(|(record, rgb)| {
                let corners = [0, 2, 4]
                    .map(|offset| usize::from(u16::from_le_bytes(read_pair(record, offset))));
                (corners.iter().all(|corner| *corner < vertex_count)).then_some(Face {
                    corners,
                    rgb: [rgb[0], rgb[1], rgb[2]],
                })
            })
            .collect::<Option<_>>()?;
        let frames = vertices
            .chunks_exact(vertex_count * 6)
            .map(|frame| {
                frame
                    .chunks_exact(6)
                    .map(|record| {
                        let [x, y, z] = [0, 2, 4].map(|offset| {
                            f32::from(i16::from_le_bytes(read_pair(record, offset))) / 4096.0
                        });
                        v(x, y, z)
                    })
                    .collect()
            })
            .collect();
        Some(Self { faces, frames })
    }

    pub fn draw(&self, raster: &mut Rasterizer<'_>, pose: Pose, frame: f32, flash: bool) {
        let index = frame as usize;
        let from = &self.frames[index];
        let to = &self.frames[(index + 1).min(self.frames.len() - 1)];
        let mix = frame.fract();
        for Face { corners, rgb } in &self.faces {
            let points = corners.map(|i| from[i] + (to[i] - from[i]) * mix);
            let [r, g, b] = *rgb;
            let material = if flash {
                color(r / 2 + 127, g / 2 + 112, b / 2 + 80)
            } else {
                color(r, g, b)
            };
            raster.render_triangle(points, material, pose);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::actors;

    #[test]
    fn baked_combatants_have_geometry_and_distinct_motion_frames() {
        let (swordsman, goblin) = actors();
        assert!(!swordsman.faces.is_empty());
        assert!(!goblin.faces.is_empty());
        for frames in [0..16, 16..32, 32..52] {
            let first = &swordsman.frames[frames.start];
            assert!(swordsman.frames[frames].iter().any(|frame| {
                frame
                    .iter()
                    .zip(first)
                    .any(|(a, b)| (a.x - b.x).abs() + (a.y - b.y).abs() + (a.z - b.z).abs() > 0.05)
            }));
        }
    }
}
