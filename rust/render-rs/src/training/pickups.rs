//! Small world-space markers for the battle's ground drops.

use super::mesh::{color, light, v, Mesh, Pose, Rasterizer};
use super::world;
use core_rs::constants::ARENA_GROUND_Y;
use core_rs::State;
use std::sync::OnceLock;

pub(super) fn draw_ground_pickups(raster: &mut Rasterizer<'_>, state: &State) {
    static LOOT: OnceLock<Mesh> = OnceLock::new();
    static GOLD: OnceLock<Mesh> = OnceLock::new();
    for pickup in &state.pickups {
        let mesh = match pickup.kind.as_str() {
            "loot" => LOOT.get_or_init(build_loot),
            "gold" => GOLD.get_or_init(build_gold),
            _ => continue,
        };
        let position = world(pickup.x, ARENA_GROUND_Y, pickup.z);
        raster.render(mesh, Pose::at(position, 0.0));
    }
}

fn build_loot() -> Mesh {
    let mut mesh = Mesh::default();
    let dark = color(37, 82, 80);
    let bright = light(111, 210, 177);
    mesh.cuboid(v(0.0, 0.135, 0.0), v(0.32, 0.25, 0.22), dark);
    mesh.cuboid(v(0.0, 0.26, 0.0), v(0.34, 0.06, 0.24), bright);
    mesh.cuboid(v(0.0, 0.135, 0.0), v(0.055, 0.26, 0.235), bright);
    mesh
}

fn build_gold() -> Mesh {
    let mut mesh = Mesh::default();
    let amber = color(153, 98, 39);
    let gold = light(243, 189, 83);
    mesh.cuboid(v(0.0, 0.05, 0.0), v(0.27, 0.08, 0.23), amber);
    mesh.cuboid(v(0.0, 0.11, 0.0), v(0.25, 0.04, 0.22), gold);
    mesh.cuboid(v(-0.07, 0.16, 0.0), v(0.13, 0.06, 0.15), gold);
    mesh
}
