//! Rendering and camera state for the original 3D training room.

mod actor_mesh;
mod figures;
mod forest;
mod inspection;
pub use inspection::{draw_character_inspection, CharacterInspection, InspectionFocus};
mod mesh;
mod pickups;
mod room;
mod side_view;

pub(crate) use side_view::draw_side_view;

use crate::{Canvas, Rgba, TextAlign};
use core_rs::constants::{ARENA_GROUND_Y, VIEW_LEFT, VIEW_WIDTH};
use core_rs::training::TrainingArena;
use core_rs::TABLES;
use std::cell::RefCell;
use std::f64::consts::FRAC_PI_2;
use std::sync::OnceLock;

use figures::ScoutAttack;
use mesh::{v, Mesh, Pose, Rasterizer, Vec3, View};

const WORLD_SCALE: f32 = 1.0 / 75.0;

thread_local! {
    static DEPTH: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
}
use core_rs::types::{Enemy, State};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrainingCamera {
    pub yaw: f64,
    pub pitch: f64,
    pub distance: f64,
}

impl Default for TrainingCamera {
    fn default() -> Self {
        Self {
            yaw: 0.58,
            pitch: 0.54,
            distance: 6.0,
        }
    }
}

impl TrainingCamera {
    pub fn orbit(&mut self, yaw: f64, pitch: f64, distance: f64) {
        self.yaw = (self.yaw + yaw).rem_euclid(std::f64::consts::TAU);
        self.pitch = (self.pitch + pitch).clamp(0.14, 1.21);
        self.distance = (self.distance + distance).clamp(2.65, 10.5);
    }
}

const TRAINING_ENTRIES: [(TrainingArena, f32, &str); 2] = [
    (TrainingArena::Graylamp, 503.0, "灰灯训练房   F5"),
    (TrainingArena::Forest, 467.0, "林地试战   F6"),
];

pub fn training_entry_at(x: f32, y: f32) -> Option<TrainingArena> {
    TRAINING_ENTRIES
        .into_iter()
        .find(|&(_, top, _)| (642.0..813.0).contains(&x) && (top..top + 30.0).contains(&y))
        .map(|(arena, _, _)| arena)
}

pub fn draw_training_entries(canvas: &mut Canvas<'_>, hovered: Option<TrainingArena>) {
    for (arena, y, label) in TRAINING_ENTRIES {
        let edge = if hovered == Some(arena) {
            Rgba::new(184, 245, 223, 255)
        } else {
            Rgba::new(92, 162, 146, 255)
        };
        canvas.fill_round_rect(642.0, y, 171.0, 30.0, 4.0, Rgba::new(17, 35, 38, 247));
        canvas.stroke_round_rect(642.0, y, 171.0, 30.0, 4.0, edge, 1.0);
        canvas.fill_text(label, 727.5, y + 20.0, 14.0, edge, TextAlign::Center, None);
    }
}

fn world(x: f64, y: f64, z: f64) -> Vec3 {
    v(
        x as f32 * WORLD_SCALE,
        (ARENA_GROUND_Y - y) as f32 * WORLD_SCALE,
        z as f32 * WORLD_SCALE,
    )
}

fn scout_pose(state: &State) -> (f32, bool, Option<ScoutAttack>) {
    let player = &state.player;
    let stride = if player.on_ground && player.vx.hypot(player.vz) > 1.0 {
        (state.time as f32 * 12.0).sin()
    } else {
        0.0
    };
    let progress =
        |remaining: f64, duration: f64| (1.0 - remaining / duration).clamp(0.0, 1.0) as f32;
    let attack = if player.skill_timer > 0.0 && player.skill_id.as_deref() == Some("upSlash") {
        let duration = TABLES.skills["upSlash"].duration;
        Some(ScoutAttack::UpSlash(progress(player.skill_timer, duration)))
    } else if player.attack_timer > 0.0 {
        Some(ScoutAttack::Swing(progress(
            player.attack_timer,
            player.attack_duration,
        )))
    } else {
        None
    };
    (stride, !player.on_ground, attack)
}

pub fn draw_training(
    canvas: &mut Canvas<'_>,
    state: &State,
    camera: TrainingCamera,
    locked_enemy: Option<&Enemy>,
    arena: TrainingArena,
    paused: bool,
) {
    let player = &state.player;
    let player_position = world(player.x, player.y, player.z);
    let target = match arena {
        TrainingArena::Graylamp => player_position + v(0.0, 1.10, 0.0),
        TrainingArena::Forest => world(player.x, ARENA_GROUND_Y, player.z) + v(0.86, 1.06, 0.0),
    };
    let view = View::orbit(
        target,
        camera.yaw as f32,
        camera.pitch as f32,
        camera.distance as f32,
    );
    let (stride, airborne, attack) = scout_pose(state);
    let heading = match attack {
        Some(ScoutAttack::Swing(_)) => player.swing_direction.heading_3d().unwrap_or_else(|| {
            f64::from(player.swing_direction.horizontal(player.facing)) * FRAC_PI_2
        }),
        Some(ScoutAttack::UpSlash(_)) => f64::from(player.facing) * FRAC_PI_2,
        None => player.heading,
    } as f32;
    static GUARD: OnceLock<Mesh> = OnceLock::new();
    static GUARD_HIT: OnceLock<Mesh> = OnceLock::new();
    static PLAYER_SHADOW: OnceLock<Mesh> = OnceLock::new();
    static ENEMY_SHADOW: OnceLock<Mesh> = OnceLock::new();

    DEPTH.with_borrow_mut(|depth| {
        depth.resize(
            canvas.pixmap.width() as usize * canvas.pixmap.height() as usize,
            0.0,
        );
        let mut raster = Rasterizer::new(canvas.pixmap, depth, view);
        if arena == TrainingArena::Forest {
            forest::draw(&mut raster, state, target, player_position, heading, attack);
            return;
        }
        let hall = room::hall();
        raster.render(&hall.floor, Pose::at(v(0.0, 0.0, 0.0), 0.0));
        // The bases remain visible when the foreground pillars are omitted,
        // keeping the free camera from hiding the player behind architecture.
        let target_depth = raster.distance(target);
        for position in hall.lantern_positions {
            if raster.distance(position) > target_depth + 0.30 {
                raster.render(&hall.lantern, Pose::at(position, 0.0));
            }
        }
        pickups::draw_ground_pickups(&mut raster, state);
        for enemy in &state.enemies {
            if enemy.gone || enemy.dead {
                continue;
            }
            let heading = enemy.facing as f32 * std::f32::consts::FRAC_PI_2;
            raster.render(
                ENEMY_SHADOW.get_or_init(|| figures::shadow(0.60, 0.49)),
                Pose::at(world(enemy.x, ARENA_GROUND_Y, enemy.z), heading),
            );
            let body = if enemy.hit_flash_timer > 0.0 {
                GUARD_HIT.get_or_init(|| figures::guard(true))
            } else {
                GUARD.get_or_init(|| figures::guard(false))
            };
            raster.render(body, Pose::at(world(enemy.x, enemy.y, enemy.z), heading));
        }
        raster.render(
            PLAYER_SHADOW.get_or_init(|| figures::shadow(0.45, 0.39)),
            Pose::at(world(player.x, ARENA_GROUND_Y, player.z), heading),
        );
        let scout = figures::scout(stride, airborne, attack);
        raster.render(&scout, Pose::at(player_position, heading));
    });
    match arena {
        TrainingArena::Graylamp => {
            draw_hud(canvas, state, locked_enemy);
            draw_view_hint(canvas, "3D  ·  Tab 切换 2D");
        }
        TrainingArena::Forest => {
            draw_status(canvas, state, None);
            let status = if paused {
                Some("暂停 · P 继续")
            } else if state.defeat {
                Some("战败 · F6 重试")
            } else if state.room.as_ref().is_some_and(|room| room.cleared) {
                Some("试战完成 · F6 重试")
            } else {
                None
            };
            if let Some(status) = status {
                draw_view_hint(canvas, status);
            }
            draw_controls(
                canvas,
                "方向键 走位 · X 普攻 · C / 空格 跳跃 · Z 上挑 · P 暂停 · F6 重试 · Esc 返回",
            );
            let middle = (VIEW_LEFT + VIEW_WIDTH * 0.5) as f32;
            canvas.fill_round_rect(
                middle - 113.0,
                476.0,
                226.0,
                22.0,
                4.0,
                Rgba::new(14, 28, 35, 231),
            );
            canvas.fill_text(
                "ASDFGH / QWERTY 技能 · V 觉醒",
                middle,
                492.0,
                12.0,
                Rgba::new(222, 235, 232, 255),
                TextAlign::Center,
                None,
            );
        }
    }
}

fn draw_hud(canvas: &mut Canvas<'_>, state: &State, locked_enemy: Option<&Enemy>) {
    draw_status(canvas, state, locked_enemy);
    let right = (VIEW_LEFT + VIEW_WIDTH) as f32;
    let (lock_hint, lock_tone) = if locked_enemy.is_some() {
        ("已锁定  ·  R 解除", Rgba::new(243, 173, 99, 255))
    } else {
        ("R  锁定目标", Rgba::new(139, 226, 190, 255))
    };
    let middle = (VIEW_LEFT + VIEW_WIDTH * 0.5) as f32;
    let panel = Rgba::new(14, 28, 35, 231);
    let border = Rgba::new(109, 160, 153, 170);
    let mint = Rgba::new(139, 226, 190, 255);
    canvas.fill_round_rect(right - 190.0, 84.0, 170.0, 24.0, 5.0, panel);
    canvas.stroke_round_rect(right - 190.0, 84.0, 170.0, 24.0, 5.0, lock_tone, 0.8);
    canvas.fill_text(
        lock_hint,
        right - 105.0,
        101.0,
        13.0,
        lock_tone,
        TextAlign::Center,
        None,
    );
    canvas.fill_round_rect(middle + 185.0, 472.0, 118.0, 24.0, 5.0, panel);
    canvas.stroke_round_rect(middle + 185.0, 472.0, 118.0, 24.0, 5.0, border, 0.8);
    canvas.fill_text(
        "I  角色检视",
        middle + 244.0,
        489.0,
        13.0,
        mint,
        TextAlign::Center,
        None,
    );
    draw_controls(
        canvas,
        "WASD 移动   ·   X 挥砍   ·   空格 跳跃   ·   方向键 环绕   ·   Q / E 缩放   ·   Esc 返回",
    );
}

fn draw_status(canvas: &mut Canvas<'_>, state: &State, locked_enemy: Option<&Enemy>) {
    let left = VIEW_LEFT as f32;
    let right = (VIEW_LEFT + VIEW_WIDTH) as f32;
    let paper = Rgba::new(222, 235, 232, 255);
    let mint = Rgba::new(139, 226, 190, 255);
    let ember = Rgba::new(243, 173, 99, 255);
    let border = Rgba::new(109, 160, 153, 170);
    let panel = Rgba::new(14, 28, 35, 231);

    canvas.fill_round_rect(left + 20.0, 19.0, 196.0, 82.0, 7.0, panel);
    canvas.stroke_round_rect(left + 20.0, 19.0, 196.0, 82.0, 7.0, border, 0.8);
    canvas.fill_text(
        state
            .room
            .as_ref()
            .map_or("训练房", |room| room.name.as_str()),
        left + 33.0,
        47.0,
        23.0,
        paper,
        TextAlign::Left,
        None,
    );
    canvas.fill_text(
        state.player.name.as_deref().unwrap_or("玩家"),
        left + 33.0,
        72.0,
        13.0,
        mint,
        TextAlign::Left,
        None,
    );
    let player_hp = (state.player.hp / state.player.max_hp).clamp(0.0, 1.0) as f32;
    health_bar(canvas, left + 33.0, 83.0, 170.0, player_hp, mint);
    canvas.fill_round_rect(right - 190.0, 19.0, 170.0, 59.0, 7.0, panel);
    let enemy_border = if locked_enemy.is_some() {
        ember
    } else {
        border
    };
    canvas.stroke_round_rect(right - 190.0, 19.0, 170.0, 59.0, 7.0, enemy_border, 0.8);
    let enemy = locked_enemy.or_else(|| state.enemies.iter().find(|enemy| !enemy.dead));
    let (name, enemy_hp) = enemy.map_or(("训练完成", 0.0), |enemy| {
        (
            enemy.label.as_str(),
            (enemy.hp / enemy.max_hp).clamp(0.0, 1.0) as f32,
        )
    });
    canvas.fill_text(
        name,
        right - 177.0,
        43.0,
        14.0,
        ember,
        TextAlign::Left,
        None,
    );
    health_bar(canvas, right - 177.0, 56.0, 144.0, enemy_hp, ember);
}

pub(crate) fn draw_view_hint(canvas: &mut Canvas<'_>, hint: &str) {
    let middle = (VIEW_LEFT + VIEW_WIDTH * 0.5) as f32;
    canvas.fill_round_rect(
        middle - 73.0,
        19.0,
        146.0,
        27.0,
        6.0,
        Rgba::new(14, 28, 35, 231),
    );
    canvas.fill_text(
        hint,
        middle,
        37.0,
        13.0,
        Rgba::new(222, 235, 232, 255),
        TextAlign::Center,
        None,
    );
}

fn draw_controls(canvas: &mut Canvas<'_>, controls: &str) {
    let middle = (VIEW_LEFT + VIEW_WIDTH * 0.5) as f32;
    canvas.fill_round_rect(
        middle - 303.0,
        504.0,
        606.0,
        26.0,
        6.0,
        Rgba::new(14, 28, 35, 231),
    );
    canvas.fill_text(
        controls,
        middle,
        522.0,
        13.0,
        Rgba::new(222, 235, 232, 255),
        TextAlign::Center,
        None,
    );
}

fn health_bar(canvas: &mut Canvas<'_>, x: f32, y: f32, width: f32, ratio: f32, tone: Rgba) {
    canvas.fill_rect(x, y, width, 5.0, Rgba::new(66, 84, 88, 255));
    canvas.fill_rect(x, y, width * ratio, 5.0, tone);
}

#[cfg(test)]
mod tests {
    use super::{figures, scout_pose};
    use core_rs::{training::create_training_state, TABLES};

    #[test]
    fn training_upslash_moves_the_3d_blade_from_below_to_above_the_grip() {
        let mut state = create_training_state();
        let spec = &TABLES.skills["upSlash"];
        state.player.skill_id = Some(spec.id.clone());
        let mut blade_y_at = |progress| {
            state.player.skill_timer = spec.duration * (1.0 - progress);
            let (stride, _, attack) = scout_pose(&state);
            figures::scout_blade_direction(stride, figures::scout_attack_pose(attack)).y
        };
        assert!(blade_y_at(0.22) < -0.4);
        assert!(blade_y_at(0.58) > 0.6);
    }
}
