//! Side-scrolling view of the Graylamp hall with the classic combat sprites.

use super::{draw_controls, draw_status, draw_view_hint};
use crate::{screen_shake_offset, world, Canvas, Rgba, SpriteStore};
use core_rs::constants::{ARENA_GROUND_Y, ARENA_HEIGHT, CAMERA_ZOOM, VIEW_LEFT, VIEW_WIDTH};
use core_rs::dungeon::{room_left, room_right, room_width};
use core_rs::State;

pub(crate) fn draw_side_view(canvas: &mut Canvas<'_>, state: &State, sprites: &SpriteStore) {
    canvas.clear(Rgba::new(16, 25, 33, 255));
    canvas.save();
    canvas.set_clip_rect(
        VIEW_LEFT as f32,
        0.0,
        VIEW_WIDTH as f32,
        ARENA_HEIGHT as f32,
    );
    canvas.translate(VIEW_LEFT as f32, ARENA_GROUND_Y as f32);
    canvas.scale(CAMERA_ZOOM as f32, CAMERA_ZOOM as f32);
    let (shake_x, shake_y) = screen_shake_offset(state);
    canvas.translate(
        -(state.camera_x as f32) + shake_x,
        -((ARENA_GROUND_Y + state.camera_y) as f32) + shake_y,
    );

    draw_hall(canvas, state);
    world::draw_world(canvas, state, sprites);
    for effect in &state.effects {
        world::draw_effect(canvas, state, effect, sprites);
    }
    canvas.restore();

    draw_status(canvas, state, None);
    draw_view_hint(canvas, "2D  ·  Tab 切换 3D");
    draw_controls(
        canvas,
        "方向键 移动 / 走位   ·   C / 空格 跳跃   ·   X 普攻   ·   Z / ASDFGH 技能   ·   Esc 返回",
    );
}

fn draw_hall(canvas: &mut Canvas<'_>, state: &State) {
    let back = state.band_back_y as f32;
    let front = ARENA_GROUND_Y as f32;
    let left = room_left(state) as f32;
    let right = room_right(state) as f32;
    let width = right - left;
    let stone = Rgba::new(54, 74, 80, 255);
    let grout = Rgba::new(42, 59, 65, 255);
    let brass = Rgba::new(129, 97, 65, 255);
    let mint = Rgba::new(106, 188, 161, 255);

    canvas.fill_rect(0.0, back - 8.0, room_width(state) as f32, 8.0, grout);
    canvas.fill_rect(left, back, width, front - back, stone);
    canvas.fill_rect(left, front, width, 8.0, grout);
    let tile_w = width / 10.0;
    let tile_h = (front - back) / 8.0;
    for row in 0..8 {
        let y = back + row as f32 * tile_h;
        canvas.fill_rect(left, y, width, 1.0, grout);
        for column in 0..10 {
            let x = left + (column as f32 + (row % 2) as f32 * 0.5) * tile_w;
            canvas.fill_rect(x, y, 1.0, tile_h, grout);
        }
    }
    for y in [back, front] {
        canvas.fill_rect(left, y, width, 1.0, brass);
    }
    for x in [left, right] {
        canvas.fill_rect(x, back, 1.0, front - back, brass);
    }
    let mid = (left + right) * 0.5;
    let center = (back + front) * 0.5;
    canvas.stroke_ellipse(mid, center, 126.0, 28.0, brass, 1.5);
    canvas.stroke_ellipse(mid, center, 116.0, 24.0, mint, 0.8);

    for x in [left + 12.0, mid, right - 12.0] {
        canvas.fill_rect(x - 6.0, back - 92.0, 12.0, 89.0, grout);
        canvas.fill_ellipse(x, back - 86.0, 27.0, 27.0, mint.with_alpha(0.15));
        canvas.fill_rect(x - 7.0, back - 95.0, 14.0, 19.0, brass);
        canvas.fill_rect(x - 5.0, back - 93.0, 10.0, 15.0, mint);
    }
}
