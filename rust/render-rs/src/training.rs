//! Rendering for the original forest duel.

mod actor_mesh;
mod forest;
mod mesh;
mod motion;

pub use motion::MotionCycles;

use crate::{Canvas, Rgba, TextAlign};
use core_rs::constants::{ARENA_GROUND_Y, VIEW_LEFT, VIEW_WIDTH};
use core_rs::State;
use mesh::{v, Rasterizer, Vec3, View};
use std::cell::RefCell;

const WORLD_SCALE: f32 = 1.0 / 75.0;
const ENTRY: (f32, f32, f32, f32) = (642.0, 467.0, 171.0, 30.0);

thread_local! {
    static DEPTH: RefCell<Vec<f32>> = const { RefCell::new(Vec::new()) };
}

pub fn hit_test_training_entry(x: f32, y: f32) -> bool {
    let (left, top, width, height) = ENTRY;
    (left..left + width).contains(&x) && (top..top + height).contains(&y)
}

pub fn draw_training_entry(canvas: &mut Canvas<'_>, hovered: bool) {
    let (x, y, width, height) = ENTRY;
    let edge = if hovered {
        Rgba::new(184, 245, 223, 255)
    } else {
        Rgba::new(92, 162, 146, 255)
    };
    canvas.fill_round_rect(x, y, width, height, 4.0, Rgba::new(17, 35, 38, 247));
    canvas.stroke_round_rect(x, y, width, height, 4.0, edge, 1.0);
    canvas.fill_text(
        "林地试战   F6",
        x + width * 0.5,
        y + 20.0,
        14.0,
        edge,
        TextAlign::Center,
        None,
    );
}

/// The forest camera follows the player and stores viewing choices separately from combat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrainingCamera {
    side_view: bool,
    yaw: f32,
    pitch: f32,
    distance: f32,
}

impl Default for TrainingCamera {
    fn default() -> Self {
        Self {
            side_view: false,
            yaw: -0.75,
            pitch: 0.44,
            distance: 5.6,
        }
    }
}

impl TrainingCamera {
    pub fn toggle_side_view(&mut self) {
        *self = if self.side_view {
            Self::default()
        } else {
            Self {
                side_view: true,
                yaw: 0.0,
                pitch: 0.30,
                distance: 6.4,
            }
        };
    }

    pub fn orbit(&mut self, dx: f32, dy: f32) {
        self.yaw = (self.yaw - dx * 0.009).rem_euclid(std::f32::consts::TAU);
        self.pitch = (self.pitch + dy * 0.007).clamp(0.04, 1.18);
    }

    pub fn zoom(&mut self, wheel_steps: f32) {
        self.distance = (self.distance * (-0.14 * wheel_steps).exp()).clamp(3.2, 14.0);
    }

    fn view(self, player_ground: Vec3) -> (Vec3, View) {
        let center = player_ground + v(if self.side_view { 0.0 } else { 0.86 }, 1.06, 0.0);
        let view = if self.side_view {
            View::orthographic(center, self.yaw, self.pitch, self.distance)
        } else {
            View::orbit(center, self.yaw, self.pitch, self.distance)
        };
        (center, view)
    }
}

fn world(x: f64, y: f64, z: f64) -> Vec3 {
    v(
        x as f32 * WORLD_SCALE,
        (ARENA_GROUND_Y - y) as f32 * WORLD_SCALE,
        z as f32 * WORLD_SCALE,
    )
}

pub fn draw_training(
    canvas: &mut Canvas<'_>,
    state: &State,
    motion: MotionCycles,
    camera: TrainingCamera,
    paused: bool,
) {
    let player = &state.player;
    let (target, view) = camera.view(world(player.x, ARENA_GROUND_Y, player.z));
    DEPTH.with_borrow_mut(|depth| {
        depth.resize(
            canvas.pixmap.width() as usize * canvas.pixmap.height() as usize,
            0.0,
        );
        let mut raster = Rasterizer::new(canvas.pixmap, depth, view);
        forest::draw(&mut raster, state, target, motion, camera.side_view);
    });

    draw_status(canvas, state);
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
    let camera_label = if camera.side_view {
        "2D 侧视 · F7 返回原镜头 · 右键拖动 · 滚轮缩放"
    } else {
        "F7 切到 2D 侧视 · 右键拖动 · 滚轮缩放"
    };
    canvas.fill_round_rect(
        middle - 180.0,
        450.0,
        360.0,
        22.0,
        4.0,
        Rgba::new(14, 28, 35, 231),
    );
    canvas.fill_text(
        camera_label,
        middle,
        466.0,
        12.0,
        Rgba::new(222, 235, 232, 255),
        TextAlign::Center,
        None,
    );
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

fn draw_status(canvas: &mut Canvas<'_>, state: &State) {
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
    canvas.stroke_round_rect(right - 190.0, 19.0, 170.0, 59.0, 7.0, border, 0.8);
    let enemy = state.enemies.iter().find(|enemy| !enemy.dead);
    let (name, enemy_hp) = enemy.map_or(("试战完成", 0.0), |enemy| {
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

fn draw_view_hint(canvas: &mut Canvas<'_>, hint: &str) {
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
