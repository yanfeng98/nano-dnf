//! Independent orbit camera for paused character inspection.

use super::mesh::{v, Pose, Rasterizer, View};
use super::{figures, scout_pose, TrainingCamera, DEPTH};
use crate::{Canvas, Rgba, TextAlign};
use core_rs::constants::{VIEW_HEIGHT, VIEW_LEFT, VIEW_WIDTH};
use core_rs::types::State;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectionFocus {
    Whole,
    Face,
    FreeHand,
    WeaponHand,
    Weapon,
    Armor,
    Boots,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CharacterInspection {
    pub camera: TrainingCamera,
    pub focus: InspectionFocus,
    pub pan: [f64; 3],
}

impl Default for CharacterInspection {
    fn default() -> Self {
        Self {
            camera: TrainingCamera {
                yaw: std::f64::consts::PI + 0.24,
                pitch: 0.13,
                distance: 3.85,
            },
            focus: InspectionFocus::Whole,
            pan: [0.0; 3],
        }
    }
}

impl CharacterInspection {
    pub fn frame(&mut self, focus: InspectionFocus) {
        self.focus = focus;
        self.pan = [0.0; 3];
        self.camera.distance = match focus {
            InspectionFocus::Whole => 3.85,
            InspectionFocus::Face => 1.06,
            InspectionFocus::FreeHand | InspectionFocus::WeaponHand => 1.12,
            InspectionFocus::Weapon => 2.05,
            InspectionFocus::Armor => 1.68,
            InspectionFocus::Boots => 1.36,
        };
    }

    pub fn orbit(&mut self, yaw: f64, pitch: f64, distance: f64) {
        let camera = &mut self.camera;
        camera.yaw = (camera.yaw + yaw).rem_euclid(std::f64::consts::TAU);
        camera.pitch = (camera.pitch + pitch).clamp(-0.74, 1.21);
        camera.distance = (camera.distance + distance).clamp(0.66, 7.0);
    }

    pub fn pan(&mut self, right: f64, up: f64) {
        let (sin, cos) = self.camera.yaw.sin_cos();
        let speed = self.camera.distance * 0.55;
        self.pan[0] = (self.pan[0] + right * cos * speed).clamp(-1.6, 1.6);
        self.pan[1] = (self.pan[1] + up * speed).clamp(-2.1, 2.1);
        self.pan[2] = (self.pan[2] - right * sin * speed).clamp(-1.6, 1.6);
    }
}

pub fn draw_character_inspection(
    canvas: &mut Canvas<'_>,
    state: &State,
    inspection: &CharacterInspection,
) {
    let (stride, airborne, swing) = scout_pose(state);
    let scout = figures::scout(stride, airborne, swing);
    let sweep = figures::scout_attack_pose(swing);
    let focus = match inspection.focus {
        InspectionFocus::Whole => v(0.0, 1.11, 0.0),
        InspectionFocus::Face => v(0.0, 1.98, 0.13),
        InspectionFocus::FreeHand => figures::scout_hand(-1.0, stride, airborne, None),
        InspectionFocus::WeaponHand => figures::scout_hand(1.0, stride, airborne, sweep),
        InspectionFocus::Weapon => {
            figures::scout_hand(1.0, stride, airborne, sweep)
                + figures::scout_blade_direction(stride, sweep) * 0.71
        }
        InspectionFocus::Armor => v(0.0, 1.41, 0.0),
        InspectionFocus::Boots => v(0.0, if airborne { 0.32 } else { 0.20 }, 0.036),
    };
    let [x, y, z] = inspection.pan.map(|coordinate| coordinate as f32);
    let camera = inspection.camera;
    let view = View::orbit(
        focus + v(x, y, z),
        camera.yaw as f32,
        camera.pitch as f32,
        camera.distance as f32,
    );
    DEPTH.with_borrow_mut(|depth| {
        depth.resize(
            canvas.pixmap.width() as usize * canvas.pixmap.height() as usize,
            0.0,
        );
        let mut raster = Rasterizer::new(canvas.pixmap, depth, view);
        raster.render(&scout, Pose::at(v(0.0, 0.0, 0.0), 0.0));
    });

    draw_controls(canvas, inspection.focus);
}

fn draw_controls(canvas: &mut Canvas<'_>, focus: InspectionFocus) {
    let view_left = VIEW_LEFT as f32;
    let view_width = VIEW_WIDTH as f32;
    let right = view_left + view_width;
    let center = view_left + view_width * 0.5;
    let paper = Rgba::new(226, 238, 235, 255);
    let mint = Rgba::new(155, 230, 198, 255);
    let muted = Rgba::new(173, 194, 196, 255);
    let panel = Rgba::new(13, 27, 34, 239);
    let border = Rgba::new(90, 135, 131, 170);

    canvas.fill_text(
        "巡灯人 · 角色检视",
        view_left + 24.0,
        38.0,
        23.0,
        paper,
        TextAlign::Left,
        None,
    );
    canvas.fill_text(
        "战斗已暂停",
        view_left + 24.0,
        60.0,
        13.0,
        mint,
        TextAlign::Left,
        None,
    );
    canvas.fill_text(
        "I / Esc  继续战斗",
        right - 24.0,
        38.0,
        14.0,
        paper,
        TextAlign::Right,
        None,
    );

    let button_width = 96.0;
    let gap = 6.0;
    let buttons_width = 6.0 * button_width + 5.0 * gap;
    let left = center - buttons_width * 0.5;
    let y = VIEW_HEIGHT as f32 - 59.0;
    let hands_label = match focus {
        InspectionFocus::FreeHand => "3  左手",
        InspectionFocus::WeaponHand => "3  右手",
        _ => "3  双手",
    };
    let choices = [
        ("1  全身", focus == InspectionFocus::Whole),
        ("2  脸部", focus == InspectionFocus::Face),
        (
            hands_label,
            matches!(
                focus,
                InspectionFocus::FreeHand | InspectionFocus::WeaponHand
            ),
        ),
        ("4  武器", focus == InspectionFocus::Weapon),
        ("5  衣甲", focus == InspectionFocus::Armor),
        ("6  靴子", focus == InspectionFocus::Boots),
    ];
    for (index, (label, selected)) in choices.into_iter().enumerate() {
        let x = left + index as f32 * (button_width + gap);
        let tone = if selected { mint } else { muted };
        let outline = if selected { mint } else { border };
        canvas.fill_round_rect(x, y, button_width, 26.0, 5.0, panel);
        canvas.stroke_round_rect(x, y, button_width, 26.0, 5.0, outline, 0.8);
        canvas.fill_text(
            label,
            x + button_width * 0.5,
            y + 18.0,
            14.0,
            tone,
            TextAlign::Center,
            None,
        );
    }
    canvas.fill_round_rect(center - 235.0, y + 31.0, 470.0, 22.0, 5.0, panel);
    canvas.fill_text(
        "方向键  环绕 / 俯仰     Q / E  缩放     WASD  移动焦点     3  切换左右手",
        center,
        y + 46.0,
        13.0,
        paper,
        TextAlign::Center,
        None,
    );
}
