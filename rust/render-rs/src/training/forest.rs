//! The original forest arena and its two authored combatants.

use super::actor_mesh::actors;
use super::mesh::{color, light, v, Mesh, Pose, Rasterizer, Vec3};
use super::motion::{goblin_pose, player_pose, PlayerClip};
use super::{world, MotionCycles, WORLD_SCALE};
use core_rs::constants::{band_depth, ARENA_GROUND_Y, BAND_DEFAULT_BACK_Y};
use core_rs::training::{LEFT_WALL, RIGHT_WALL};
use core_rs::State;
use std::f32::consts::FRAC_PI_2;
use std::sync::OnceLock;

struct Forest {
    ground: Mesh,
    tree: Mesh,
    trees: Vec<Vec3>,
    shadow: Mesh,
    hit: Mesh,
}

pub(super) fn draw(
    raster: &mut Rasterizer<'_>,
    state: &State,
    target: Vec3,
    motion: MotionCycles,
    side_view: bool,
) {
    static FOREST: OnceLock<Forest> = OnceLock::new();
    let forest = FOREST.get_or_init(build);
    let (swordsman, goblin) = actors();
    raster.render(&forest.ground, Pose::at(v(0.0, 0.0, 0.0), 0.0));
    let player_depth = raster.distance(target);
    for (index, &position) in forest.trees.iter().enumerate() {
        if raster.distance(position) > player_depth + 0.65 {
            raster.render(&forest.tree, Pose::at(position, index as f32 * 0.73));
        }
    }

    for enemy in &state.enemies {
        if enemy.gone {
            continue;
        }
        let position = world(enemy.x, enemy.y, enemy.z);
        let yaw = enemy.facing as f32 * FRAC_PI_2;
        let (clip, phase) = goblin_pose(enemy, state.time, motion);
        raster.render(
            &forest.shadow,
            Pose::at(world(enemy.x, ARENA_GROUND_Y, enemy.z), yaw),
        );
        goblin.draw(
            raster,
            Pose::at(position, yaw),
            clip as usize,
            phase,
            enemy.hit_flash_timer > 0.0,
            None,
        );
        if enemy.hit_flash_timer > 0.0 {
            raster.render(&forest.hit, Pose::at(position + v(0.0, 0.97, 0.0), yaw));
        }
    }

    let player = &state.player;
    let (clip, phase, heading) = player_pose(player, state.time, motion);
    raster.render(
        &forest.shadow,
        Pose::at(world(player.x, ARENA_GROUND_Y, player.z), heading),
    );
    let pose = Pose::at(
        world(player.x, player.y, player.z),
        player_model_heading(heading, clip, side_view),
    );
    let (clip, phase, blend) =
        if matches!(clip, PlayerClip::Idle | PlayerClip::Walk) && player.skill_timer <= 0.0 {
            let (idle, walk, weight) = motion.walking_blend(state.time);
            if weight >= 1.0 {
                (PlayerClip::Walk, walk, None)
            } else {
                let blend = (weight > 0.0).then_some((PlayerClip::Walk as usize, walk, weight));
                (PlayerClip::Idle, idle, blend)
            }
        } else {
            (clip, phase, None)
        };
    swordsman.draw(
        raster,
        pose,
        clip as usize,
        clip.sample(phase),
        player.hurt_timer > 0.0,
        blend,
    );
    swordsman.sword_trail(raster, pose, clip, phase);
}

fn player_model_heading(heading: f32, clip: PlayerClip, side_view: bool) -> f32 {
    if side_view && matches!(clip, PlayerClip::Idle | PlayerClip::Walk) {
        // Show the front of the torso in both horizontal directions while
        // keeping movement, camera orientation and attack headings in world space.
        heading + 0.41 * heading.sin()
    } else {
        heading
    }
}

fn build() -> Forest {
    let left = LEFT_WALL as f32 * WORLD_SCALE;
    let right = RIGHT_WALL as f32 * WORLD_SCALE;
    let back = band_depth(BAND_DEFAULT_BACK_Y) as f32 * WORLD_SCALE;
    let mut ground = Mesh::default();
    let mut trees = Vec::new();
    ground.cuboid(
        v((left + right) * 0.5, -0.24, back * 0.5),
        v(right - left + 18.0, 0.44, back + 20.0),
        color(46, 75, 55),
    );
    for x in 0..24 {
        for z in 0..16 {
            let x = x as f32;
            let z = z as f32;
            let piece = |x: f32, z: f32| {
                let offset = (x * 21.3 + z * 13.7).sin() * 0.17;
                v(
                    left + (x - 4.0) * 0.84 + offset,
                    0.0,
                    (z - 4.0) * 0.78 - offset,
                )
            };
            let a = piece(x, z);
            let b = piece(x + 1.0, z);
            let c = piece(x + 1.0, z + 1.0);
            let d = piece(x, z + 1.0);
            let tone = ((x * 27.0 + z * 46.0).sin() * 8.0 + 9.0) as u8;
            let path = (a.z - back * 0.50 - (a.x * 0.55).sin() * 0.54).abs() < 1.08;
            let base = if path { [115, 100, 68] } else { [62, 86, 57] };
            let [r, g, b_color] = base.map(|channel| channel + tone);
            ground.triangle(a, b, c, color(r, g, b_color));
            ground.triangle(a, c, d, color(r - 6, g - 4, b_color - 3));
            if !path && (x as usize).is_multiple_of(2) && (z as usize).is_multiple_of(2) {
                let pos = (a + c) * 0.5;
                for i in 0..3 {
                    let angle = i as f32 * 2.4 + x;
                    let (sin, cos) = angle.sin_cos();
                    let side = v(cos, 0.0, -sin) * 0.055;
                    let tip = pos + v(sin, 0.86 + tone as f32 * 0.035, cos) * 0.22;
                    ground.triangle(pos - side, pos + side, tip, color(88, 120, 57));
                }
            }
        }
    }
    for i in 0..11 {
        let x = left - 2.2 + i as f32 * 1.55;
        trees.push(v(x, 0.0, back + 0.8 + (i as f32 * 2.7).sin() * 0.60));
        trees.push(v(x + 0.65, 0.0, back + 3.2 + (i as f32 * 3.8).sin() * 0.82));
    }
    for x in [left - 1.9, right + 1.4] {
        trees.push(v(x, 0.0, back * 0.36));
        trees.push(v(x + 0.35, 0.0, back * 0.69));
    }

    let mut tree = Mesh::default();
    tree.loft(
        &[
            (v(0.0, 0.0, 0.0), 0.28, 0.24),
            (v(0.08, 1.28, 0.03), 0.15, 0.13),
            (v(-0.04, 2.86, 0.10), 0.10, 0.09),
            (v(-0.17, 4.13, 0.04), 0.04, 0.03),
        ],
        7,
        color(80, 66, 48),
    );
    for (x, height, z, spread) in [
        (-0.70, 2.91, 0.08, 0.89),
        (0.64, 3.32, 0.24, 0.81),
        (0.12, 3.84, -0.42, 0.97),
        (-0.28, 4.29, 0.13, 0.88),
    ] {
        tree.beam(
            v(0.0, height - 1.05, 0.0),
            v(x, height + 0.15, z),
            0.12,
            0.12,
            color(78, 64, 48),
        );
        tree.loft(
            &[
                (v(x, height - 0.35, z), spread * 0.25, spread * 0.30),
                (v(x, height, z), spread, spread * 0.74),
                (
                    v(x - 0.08, height + 0.34, z + 0.08),
                    spread * 0.70,
                    spread * 0.60,
                ),
                (v(x - 0.18, height + 0.64, z), 0.09, 0.09),
            ],
            7,
            color(58, 106, 65),
        );
    }

    let mut hit = Mesh::default();
    let white = light(255, 236, 157);
    for axis in [v(1.0, 0.1, 0.0), v(-0.2, 1.0, 0.1), v(0.1, 0.4, 1.0)] {
        hit.beam(axis * -0.23, axis * 0.26, 0.045, 0.045, white);
    }
    Forest {
        ground,
        tree,
        trees,
        shadow: shadow(0.40, 0.31),
        hit,
    }
}

fn shadow(radius_x: f32, radius_z: f32) -> Mesh {
    let mut mesh = Mesh::default();
    // Broken into two coplanar rings with a darker core for a visible contact shadow.
    for i in 0..20 {
        let angle = |j: usize| j as f32 * std::f32::consts::TAU / 20.0;
        let at = |j, t| {
            v(
                angle(j).cos() * radius_x * t,
                0.024,
                angle(j).sin() * radius_z * t,
            )
        };
        mesh.quad(
            at(i, 0.74),
            at(i, 1.0),
            at(i + 1, 1.0),
            at(i + 1, 0.74),
            color(41, 56, 63),
        );
        mesh.triangle(
            v(0.0, 0.024, 0.0),
            at(i, 0.74),
            at(i + 1, 0.74),
            color(27, 42, 49),
        );
    }
    mesh
}
