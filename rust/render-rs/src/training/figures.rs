//! Original mesh silhouettes for the lantern scout and riveted training guard.

use super::mesh::{color, light, v, Material, Mesh, Vec3};

const INK: Material = color(23, 34, 42);
const LEATHER: Material = color(52, 43, 43);
const CLOTH: Material = color(21, 110, 105);
const CLOTH_LIGHT: Material = color(76, 179, 158);
const IVORY: Material = color(211, 213, 186);
const COPPER: Material = color(211, 145, 75);
const SKIN: Material = color(198, 143, 105);
const HAIR: Material = color(45, 33, 34);
const STEEL: Material = color(112, 163, 168);
const EDGE: Material = color(197, 221, 222);

pub(super) fn shadow(radius_x: f32, radius_z: f32) -> Mesh {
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

#[derive(Clone, Copy)]
pub(super) enum ScoutAttack {
    Swing(f32),
    UpSlash(f32),
}

#[derive(Clone, Copy)]
pub(super) struct ScoutAttackPose {
    elbow: Vec3,
    hand: Vec3,
    blade: Vec3,
    breadth: Vec3,
    ridge: Vec3,
    weight: f32,
}

impl ScoutAttackPose {
    fn blend(self, rest: Vec3, pose: Vec3) -> Vec3 {
        rest * (1.0 - self.weight) + pose * self.weight
    }
}

pub(super) fn scout_attack_pose(attack: Option<ScoutAttack>) -> Option<ScoutAttackPose> {
    let pose = match attack? {
        ScoutAttack::Swing(progress) => {
            let sweep = ((progress - 0.24) / 0.42).clamp(0.0, 1.0);
            let (sin, cos) = (1.26 * (1.0 - 2.0 * sweep)).sin_cos();
            ScoutAttackPose {
                elbow: v(0.43 + sin * 0.22, 1.46 + sin * 0.13, 0.11 + cos * 0.26),
                hand: v(0.23 + sin * 0.56, 1.33 + sin * 0.26, 0.18 + cos * 0.55),
                blade: v(sin, 0.07 + 0.43 * sin, cos),
                breadth: v(cos * 0.88, 0.11, -sin * 0.88),
                ridge: v(0.0, 0.055, 0.0),
                // Blend into the wind-up and back to the idle grip in recovery.
                weight: (progress / 0.17).min(1.0) * ((1.0 - progress) / 0.27).min(1.0),
            }
        }
        ScoutAttack::UpSlash(progress) => {
            // Start near the hip and raise the blade through the vertical hit arc.
            let rise = ((progress - 0.24) / 0.32).clamp(0.0, 1.0);
            let (sin, cos) = (-1.0 + 2.28 * rise).sin_cos();
            ScoutAttackPose {
                elbow: v(0.44, 1.36 + sin * 0.22, 0.17 + cos * 0.22),
                hand: v(0.36, 1.38 + sin * 0.61, 0.23 + cos * 0.49),
                blade: v(0.05, sin, cos),
                breadth: v(0.88, 0.0, 0.0),
                ridge: v(0.0, cos * 0.055, -sin * 0.055),
                weight: (progress / 0.18).min(1.0) * ((1.0 - progress) / 0.30).min(1.0),
            }
        }
    };
    Some(pose)
}

pub(super) fn scout(stride: f32, airborne: bool, attack: Option<ScoutAttack>) -> Mesh {
    let attack_pose = scout_attack_pose(attack);
    let mut mesh = Mesh::default();
    for sign in [-1.0, 1.0] {
        let foot_z = sign * stride * 0.31 + if airborne { sign * 0.13 } else { 0.0 };
        let foot_lift = if airborne {
            0.12 + sign * 0.085
        } else {
            (sign * stride).max(0.0) * 0.085
        };
        let x = sign * 0.155;
        mesh.loft(
            &[
                (v(x, foot_lift, foot_z + 0.055), 0.125, 0.20),
                (v(x, foot_lift + 0.065, foot_z + 0.055), 0.131, 0.205),
                (v(x, foot_lift + 0.20, foot_z + 0.01), 0.105, 0.126),
                (v(x, foot_lift + 0.49, foot_z * 0.61), 0.127, 0.107),
            ],
            8,
            LEATHER,
        );
        mesh.cuboid(
            v(x, foot_lift + 0.33, foot_z * 0.8 + 0.101),
            v(0.148, 0.061, 0.034),
            COPPER,
        );
        mesh.loft(
            &[
                (v(x, foot_lift + 0.37, foot_z * 0.72), 0.107, 0.10),
                (v(x, 0.65 + foot_lift * 0.5, foot_z * 0.4), 0.119, 0.13),
                (v(x, 0.99, 0.0), 0.155, 0.145),
            ],
            8,
            INK,
        );
        mesh.beam(
            v(x, foot_lift + 0.48, foot_z * 0.65 + 0.10),
            v(x, 0.68 + foot_lift * 0.5, foot_z * 0.4 + 0.13),
            0.14,
            0.039,
            STEEL,
        );
        // Separate coat panels expose the stride between them.
        let tail = v(sign * 0.24, 0.75, -0.18 - 0.14 * stride.abs());
        mesh.quad(
            v(sign * 0.19, 1.06, -0.17),
            v(sign * 0.31, 1.0, -0.07),
            tail + v(sign * 0.11, -0.08, 0.02),
            tail,
            CLOTH,
        );
        mesh.beam(
            tail,
            tail + v(sign * 0.11, -0.08, 0.02),
            0.027,
            0.025,
            CLOTH_LIGHT,
        );
    }

    mesh.loft(
        &[
            (v(0.0, 0.93, 0.0), 0.29, 0.19),
            (v(0.0, 1.17, 0.0), 0.265, 0.18),
            (v(0.0, 1.55, 0.0), 0.36, 0.22),
            (v(0.0, 1.68, 0.0), 0.23, 0.17),
        ],
        8,
        CLOTH,
    );
    mesh.loft(
        &[
            (v(0.0, 1.03, 0.0), 0.305, 0.205),
            (v(0.0, 1.13, 0.0), 0.289, 0.197),
        ],
        8,
        LEATHER,
    );
    mesh.cuboid(v(0.0, 1.085, 0.196), v(0.16, 0.112, 0.035), COPPER);
    mesh.cuboid(v(0.0, 1.085, 0.221), v(0.087, 0.057, 0.021), INK);
    mesh.beam(
        v(-0.265, 1.13, 0.108),
        v(0.225, 1.635, 0.152),
        0.106,
        0.07,
        LEATHER,
    );
    mesh.beam(
        v(-0.24, 1.16, -0.13),
        v(0.22, 1.63, -0.14),
        0.115,
        0.07,
        LEATHER,
    );
    mesh.cuboid(v(-0.155, 1.48, 0.204), v(0.14, 0.068, 0.027), COPPER);
    mesh.cuboid(v(0.16, 1.32, -0.197), v(0.21, 0.22, 0.056), LEATHER);
    mesh.cuboid(v(0.16, 1.34, -0.232), v(0.12, 0.10, 0.019), COPPER);

    let collar = [
        (v(0.0, 1.65, 0.0), 0.22, 0.17),
        (v(0.0, 1.77, 0.0), 0.18, 0.145),
    ];
    mesh.loft(&collar, 9, IVORY);
    let end = v(-0.31, 1.35 + stride * 0.14, -0.46 - stride.abs() * 0.11);
    mesh.quad(
        v(-0.12, 1.74, -0.13),
        v(-0.03, 1.69, -0.18),
        end + v(0.10, -0.06, 0.0),
        end,
        IVORY,
    );
    mesh.quad(
        end,
        end + v(0.10, -0.06, 0.0),
        end + v(0.04, -0.17, -0.13),
        end + v(-0.02, -0.12, -0.11),
        color(179, 138, 91),
    );

    scout_head(&mut mesh);
    for sign in [-1.0, 1.0] {
        let shoulder = v(sign * 0.34, 1.57, -0.013);
        let mut elbow = v(sign * 0.455, 1.32, -sign * stride * 0.09);
        let blade_sweep = attack_pose.filter(|_| sign > 0.0);
        let hand = scout_hand(sign, stride, airborne, blade_sweep);
        if let Some(pose) = blade_sweep {
            elbow = pose.blend(elbow, pose.elbow);
        }
        mesh.beam(shoulder, elbow, 0.205, 0.196, CLOTH);
        mesh.beam(
            elbow + v(0.0, 0.03, 0.0),
            hand + v(0.0, 0.06, 0.0),
            0.155,
            0.14,
            LEATHER,
        );
        mesh.cuboid(hand, v(0.12, 0.125, 0.123), SKIN);
        mesh.cuboid(
            hand + v(-sign * 0.045, -0.026, 0.018),
            v(0.072, 0.070, 0.092),
            SKIN,
        );
        mesh.cuboid(hand + v(0.0, 0.061, 0.012), v(0.143, 0.052, 0.128), COPPER);
        if sign < 0.0 {
            mesh.loft(
                &[
                    (v(-0.394, 1.48, 0.0), 0.191, 0.19),
                    (v(-0.37, 1.61, 0.0), 0.195, 0.211),
                    (v(-0.32, 1.72, -0.026), 0.096, 0.144),
                ],
                7,
                STEEL,
            );
            mesh.beam(
                v(-0.524, 1.505, 0.08),
                v(-0.365, 1.53, 0.176),
                0.033,
                0.039,
                COPPER,
            );
            mesh.beam(
                elbow + v(0.0, 0.025, 0.075),
                hand + v(0.0, 0.092, 0.093),
                0.098,
                0.034,
                STEEL,
            );
        } else {
            scout_blade(&mut mesh, hand, stride, blade_sweep);
        }
    }
    mesh
}

pub(super) fn scout_hand(
    sign: f32,
    stride: f32,
    airborne: bool,
    sweep: Option<ScoutAttackPose>,
) -> Vec3 {
    let hand = v(
        sign * 0.46,
        1.07 + if airborne { 0.17 } else { 0.0 },
        0.067 - sign * stride * 0.19,
    );
    sweep.map_or(hand, |pose| pose.blend(hand, pose.hand))
}

fn scout_head(mesh: &mut Mesh) {
    mesh.loft(
        &[
            (v(0.0, 1.755, 0.045), 0.10, 0.097),
            (v(0.0, 1.835, 0.02), 0.16, 0.146),
            (v(0.0, 1.99, 0.012), 0.183, 0.159),
            (v(0.0, 2.09, -0.012), 0.161, 0.126),
            (v(0.0, 2.125, -0.019), 0.114, 0.10),
        ],
        9,
        SKIN,
    );
    mesh.loft(
        &[
            (v(0.0, 1.965, -0.071), 0.183, 0.107),
            (v(0.0, 2.065, -0.022), 0.194, 0.173),
            (v(-0.021, 2.16, -0.027), 0.143, 0.12),
            (v(-0.053, 2.196, -0.069), 0.06, 0.07),
        ],
        9,
        HAIR,
    );
    mesh.triangle(
        v(-0.162, 2.085, 0.09),
        v(0.111, 2.112, 0.145),
        v(-0.082, 1.959, 0.153),
        HAIR,
    );
    for sign in [-1.0, 1.0] {
        mesh.cuboid(v(sign * 0.164, 1.926, 0.016), v(0.052, 0.079, 0.064), SKIN);
        let eye = v(sign * 0.067, 1.968, 0.165);
        mesh.cuboid(eye, v(0.052, 0.019, 0.018), INK);
        mesh.cuboid(eye + v(0.005, 0.002, 0.012), v(0.014, 0.012, 0.011), IVORY);
    }
    mesh.triangle(
        v(-0.033, 1.898, 0.151),
        v(0.0, 1.963, 0.190),
        v(0.037, 1.90, 0.155),
        SKIN,
    );
    mesh.cuboid(
        v(0.01, 1.86, 0.154),
        v(0.065, 0.012, 0.013),
        color(103, 54, 54),
    );
}

pub(super) fn scout_blade_direction(stride: f32, sweep: Option<ScoutAttackPose>) -> Vec3 {
    let direction = v(0.34, -0.81, -0.34 - stride * 0.12);
    sweep.map_or(direction, |pose| pose.blend(direction, pose.blade))
}

fn scout_blade(mesh: &mut Mesh, hand: Vec3, stride: f32, sweep: Option<ScoutAttackPose>) {
    let direction = scout_blade_direction(stride, sweep);
    let mut breadth = v(0.88, 0.13, 0.18);
    let mut ridge = v(0.02, 0.0, 0.055);
    if let Some(pose) = sweep {
        breadth = pose.blend(breadth, pose.breadth);
        ridge = pose.blend(ridge, pose.ridge);
    }
    let guard = hand + direction * 0.16;
    mesh.beam(hand - direction * 0.11, guard, 0.066, 0.072, INK);
    mesh.beam(
        guard - breadth * 0.18,
        guard + breadth * 0.18,
        0.063,
        0.084,
        COPPER,
    );
    mesh.cuboid(hand - direction * 0.12, v(0.096, 0.085, 0.083), COPPER);

    let edge = guard + direction * 0.06;
    let tip = guard + direction * 1.11;
    let root_left = edge - breadth * 0.11;
    let root_right = edge + breadth * 0.11;
    let taper_left = tip - direction * 0.22 - breadth * 0.052;
    let taper_right = tip - direction * 0.29 + breadth * 0.078;
    for side in [-1.0, 1.0] {
        let spine = edge + ridge * side;
        let mid = tip - direction * 0.25 + ridge * side;
        mesh.quad(root_left, spine, mid, taper_left, STEEL);
        mesh.quad(spine, root_right, taper_right, mid, EDGE);
        mesh.triangle(taper_left, mid, tip, STEEL);
        mesh.triangle(mid, taper_right, tip, EDGE);
        mesh.triangle(root_left, root_right, spine, COPPER);
        mesh.beam(
            spine + direction * 0.12,
            spine + direction * 0.53,
            0.021,
            0.024,
            light(98, 211, 182),
        );
    }
}

pub(super) fn guard(hit: bool) -> Mesh {
    let mut mesh = Mesh::default();
    let shell = if hit {
        light(248, 170, 106)
    } else {
        color(98, 116, 122)
    };
    let shield = color(67, 98, 109);
    for sign in [-1.0, 1.0] {
        let x = sign * 0.224;
        mesh.loft(
            &[
                (v(x, 0.0, 0.06), 0.171, 0.215),
                (v(x, 0.15, 0.06), 0.193, 0.222),
                (v(x, 0.32, 0.0), 0.145, 0.135),
                (v(x, 0.81, 0.0), 0.153, 0.144),
            ],
            7,
            INK,
        );
        mesh.loft(
            &[
                (v(x, 0.24, 0.0), 0.163, 0.153),
                (v(x, 0.53, 0.028), 0.182, 0.158),
                (v(x, 0.59, 0.01), 0.151, 0.146),
            ],
            6,
            shell,
        );
        mesh.cuboid(v(x, 0.51, 0.175), v(0.097, 0.085, 0.046), COPPER);
    }
    mesh.loft(
        &[
            (v(0.0, 0.68, 0.0), 0.387, 0.233),
            (v(0.0, 1.13, 0.0), 0.494, 0.302),
            (v(0.0, 1.44, 0.0), 0.576, 0.293),
            (v(0.0, 1.64, 0.0), 0.335, 0.211),
        ],
        8,
        shell,
    );
    mesh.cuboid(v(0.0, 0.83, 0.236), v(0.51, 0.081, 0.057), COPPER);
    mesh.cuboid(v(0.0, 1.24, 0.286), v(0.37, 0.24, 0.046), INK);
    mesh.cuboid(
        v(0.0, 1.23, 0.315),
        v(0.20, 0.056, 0.022),
        light(245, 142, 57),
    );
    mesh.loft(
        &[
            (v(0.0, 1.51, 0.012), 0.233, 0.214),
            (v(0.0, 1.66, 0.028), 0.255, 0.227),
            (v(0.0, 1.86, -0.02), 0.234, 0.211),
            (v(0.0, 1.97, -0.043), 0.136, 0.145),
        ],
        8,
        shield,
    );
    mesh.cuboid(v(0.0, 1.735, 0.202), v(0.38, 0.106, 0.078), INK);
    mesh.cuboid(
        v(0.0, 1.748, 0.251),
        v(0.302, 0.036, 0.021),
        light(255, 136, 57),
    );
    mesh.cuboid(v(0.0, 1.747, 0.267), v(0.052, 0.052, 0.025), INK);
    for sign in [-1.0, 1.0] {
        mesh.beam(
            v(sign * 0.47, 1.47, 0.0),
            v(sign * 0.59, 0.97, 0.0),
            0.26,
            0.29,
            INK,
        );
        mesh.loft(
            &[
                (v(sign * 0.51, 1.36, 0.0), 0.214, 0.218),
                (v(sign * 0.52, 1.51, 0.0), 0.247, 0.22),
                (v(sign * 0.46, 1.67, 0.0), 0.16, 0.169),
            ],
            6,
            shell,
        );
        let hand = v(sign * 0.60, 0.89, 0.10);
        mesh.cuboid(hand, v(0.25, 0.26, 0.24), shell);
        mesh.cuboid(hand + v(0.0, -0.045, 0.123), v(0.205, 0.048, 0.04), COPPER);
    }
    // Hammer-like left forearm armor leaves the guard's back unarmored and easy to spot.
    mesh.loft(
        &[
            (v(-0.60, 0.73, 0.21), 0.16, 0.129),
            (v(-0.62, 0.91, 0.22), 0.31, 0.17),
            (v(-0.60, 1.24, 0.21), 0.295, 0.16),
            (v(-0.59, 1.38, 0.19), 0.16, 0.131),
        ],
        6,
        shield,
    );
    for y in [0.91, 1.24] {
        mesh.cuboid(v(-0.61, y, 0.37), v(0.33, 0.052, 0.047), COPPER);
    }
    mesh.cuboid(v(0.0, 1.25, -0.27), v(0.36, 0.33, 0.095), INK);
    mesh.cuboid(
        v(0.0, 1.265, -0.325),
        v(0.21, 0.071, 0.02),
        light(226, 105, 59),
    );
    mesh
}
