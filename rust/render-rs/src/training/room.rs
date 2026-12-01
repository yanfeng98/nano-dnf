//! Stone platforms, engraved floor, and lanterns for the Graylamp hall.

use super::mesh::{color, light, v, Mesh, Vec3};
use super::WORLD_SCALE;
use core_rs::constants::{band_depth, BAND_DEFAULT_BACK_Y};
use core_rs::training::{LEFT_WALL, RIGHT_WALL};
use std::sync::OnceLock;

const DARK_STONE: super::mesh::Material = color(38, 52, 57);
const STONE: super::mesh::Material = color(70, 91, 94);
const FACET: super::mesh::Material = color(95, 123, 122);
const BRONZE: super::mesh::Material = color(147, 108, 67);
const TEAL: super::mesh::Material = light(99, 198, 169);

pub(super) struct Hall {
    pub floor: Mesh,
    pub lantern: Mesh,
    pub lantern_positions: [Vec3; 8],
}

pub(super) fn hall() -> &'static Hall {
    static HALL: OnceLock<Hall> = OnceLock::new();
    HALL.get_or_init(build_hall)
}

fn build_hall() -> Hall {
    let left = LEFT_WALL as f32 * WORLD_SCALE;
    let right = RIGHT_WALL as f32 * WORLD_SCALE;
    let back = band_depth(BAND_DEFAULT_BACK_Y) as f32 * WORLD_SCALE;
    let width = right - left;
    let mid_x = (left + right) * 0.5;
    let mut floor = Mesh::default();
    floor.cuboid(
        v(mid_x, -0.62, back * 0.5),
        v(width + 3.6, 0.35, back + 3.6),
        color(24, 35, 44),
    );
    floor.cuboid(
        v(mid_x, -0.27, back * 0.5),
        v(width + 1.5, 0.40, back + 1.5),
        DARK_STONE,
    );
    floor.cuboid(
        v(mid_x, -0.075, back * 0.5),
        v(width + 0.8, 0.14, back + 0.8),
        STONE,
    );

    let tile_width = width / 10.0;
    let tile_depth = back / 8.0;
    for x in 0..10 {
        for z in 0..8 {
            let variation = ((x * 19 + z * 73 + x * z * 23) % 17) as u8;
            let tile = color(51 + variation, 71 + variation, 77 + variation);
            let x0 = left + x as f32 * tile_width;
            let z0 = z as f32 * tile_depth;
            floor.quad(
                v(x0 + 0.016, 0.0, z0 + 0.016),
                v(x0 + tile_width - 0.016, 0.0, z0 + 0.016),
                v(x0 + tile_width - 0.016, 0.0, z0 + tile_depth - 0.016),
                v(x0 + 0.016, 0.0, z0 + tile_depth - 0.016),
                tile,
            );
        }
    }

    for z in [-0.22, back + 0.22] {
        floor.cuboid(v(mid_x, 0.03, z), v(width + 0.58, 0.18, 0.26), DARK_STONE);
        floor.cuboid(v(mid_x, 0.12, z), v(width + 0.62, 0.05, 0.32), FACET);
        floor.cuboid(v(mid_x, 0.15, z), v(width - 0.60, 0.012, 0.055), BRONZE);
        for x in [left + 1.0, mid_x, right - 1.0] {
            floor.cuboid(v(x, 0.16, z), v(0.46, 0.05, 0.068), TEAL);
        }
    }
    for x in [left - 0.22, right + 0.22] {
        floor.cuboid(
            v(x, 0.03, back * 0.5),
            v(0.26, 0.18, back + 0.58),
            DARK_STONE,
        );
        floor.cuboid(v(x, 0.12, back * 0.5), v(0.32, 0.05, back + 0.62), FACET);
        floor.cuboid(v(x, 0.15, back * 0.5), v(0.055, 0.012, back - 0.60), BRONZE);
        for z in [1.0, back * 0.5, back - 1.0] {
            floor.cuboid(v(x, 0.16, z), v(0.068, 0.05, 0.46), TEAL);
        }
    }

    // Engraved circles sit flush with the ground band.
    let center = v(mid_x, 0.012, back * 0.5);
    ring(&mut floor, center, 1.9, 0.055, 40, BRONZE);
    ring(&mut floor, center, 1.75, 0.03, 40, color(82, 126, 123));
    ring(&mut floor, center, 0.61, 0.044, 8, BRONZE);
    for i in 0..8 {
        let angle = i as f32 * std::f32::consts::FRAC_PI_4;
        let (sin, cos) = angle.sin_cos();
        let along = v(sin, 0.0, cos);
        let cross = v(cos, 0.0, -sin);
        floor.quad(
            center + along * 1.95,
            center + along * 2.30 + cross * 0.09,
            center + along * 2.58,
            center + along * 2.30 - cross * 0.09,
            TEAL,
        );
    }

    let lantern_positions = [
        v(left - 0.52, 0.0, -0.48),
        v(right + 0.52, 0.0, -0.48),
        v(left - 0.52, 0.0, back + 0.48),
        v(right + 0.52, 0.0, back + 0.48),
        v(mid_x, 0.0, -0.63),
        v(mid_x, 0.0, back + 0.63),
        v(left - 0.65, 0.0, back * 0.5),
        v(right + 0.65, 0.0, back * 0.5),
    ];
    for base in lantern_positions {
        floor.cuboid(base + v(0.0, -0.03, 0.0), v(0.94, 0.29, 0.94), DARK_STONE);
        floor.cuboid(base + v(0.0, 0.135, 0.0), v(0.81, 0.07, 0.81), FACET);
    }
    Hall {
        floor,
        lantern: make_lantern(),
        lantern_positions,
    }
}

fn ring(
    mesh: &mut Mesh,
    center: Vec3,
    radius: f32,
    width: f32,
    sides: usize,
    material: super::mesh::Material,
) {
    let point = |i: usize, radius: f32| {
        let angle = i as f32 * std::f32::consts::TAU / sides as f32;
        let (sin, cos) = angle.sin_cos();
        center + v(cos * radius, 0.0, sin * radius)
    };
    for i in 0..sides {
        mesh.quad(
            point(i, radius),
            point(i + 1, radius),
            point(i + 1, radius - width),
            point(i, radius - width),
            material,
        );
    }
}

fn make_lantern() -> Mesh {
    let mut lantern = Mesh::default();
    lantern.loft(
        &[
            (v(0.0, 0.16, 0.0), 0.43, 0.43),
            (v(0.0, 0.47, 0.0), 0.35, 0.35),
            (v(0.0, 1.96, 0.0), 0.28, 0.28),
            (v(0.0, 2.18, 0.0), 0.38, 0.38),
        ],
        8,
        STONE,
    );
    for y in [0.50, 0.62, 1.92, 2.09] {
        lantern.loft(
            &[
                (v(0.0, y, 0.0), 0.36, 0.36),
                (v(0.0, y + 0.045, 0.0), 0.36, 0.36),
            ],
            8,
            if y == 0.62 { BRONZE } else { FACET },
        );
    }
    lantern.loft(
        &[
            (v(0.0, 2.18, 0.0), 0.29, 0.29),
            (v(0.0, 2.32, 0.0), 0.37, 0.37),
            (v(0.0, 2.58, 0.0), 0.31, 0.31),
            (v(0.0, 2.71, 0.0), 0.24, 0.24),
        ],
        6,
        TEAL,
    );
    for i in 0..6 {
        let angle = i as f32 * std::f32::consts::FRAC_PI_3;
        let (sin, cos) = angle.sin_cos();
        lantern.beam(
            v(cos * 0.29, 2.16, sin * 0.29),
            v(cos * 0.27, 2.75, sin * 0.27),
            0.065,
            0.070,
            BRONZE,
        );
    }
    lantern.loft(
        &[
            (v(0.0, 2.67, 0.0), 0.37, 0.37),
            (v(0.0, 2.77, 0.0), 0.41, 0.41),
            (v(0.0, 2.91, 0.0), 0.14, 0.14),
            (v(0.0, 3.00, 0.0), 0.07, 0.07),
        ],
        6,
        DARK_STONE,
    );
    lantern
}
