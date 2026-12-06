//! World, backdrop, rain, gates, props, enemies, player, and effects rendering (`src/render.js`).

use crate::canvas::{Canvas, Rgba, TextAlign};
use crate::sprites::SpriteStore;
use crate::tables::{rect_at, RENDER_TABLES};
use core_rs::constants::*;
use core_rs::dungeon::{current_cell, exit_mode, prop_scale, room_width, ExitMode, MINIMAP_DIRS};
use core_rs::types::*;

pub fn floor_y(z: f64) -> f32 {
    (ARENA_GROUND_Y - depth_lift(z)) as f32
}

pub fn feet_y_player(p: &Player) -> f32 {
    (p.y - depth_lift(p.z)) as f32
}

pub fn feet_y_enemy(e: &Enemy) -> f32 {
    (e.y - depth_lift(e.z)) as f32
}

pub fn camera_x(state: &State) -> f32 {
    state.camera_x as f32
}

/// World-space foot position `(dx, dy)` of the post-clear boss-room Delilah NPC (`修理商德利拉`).
pub fn post_clear_delilah_world_pos(state: &State) -> (f32, f32) {
    let (dx, cz) = state.post_clear_camp_pos.unwrap_or_else(|| {
        (
            (state.player.x - 78.0).clamp(110.0, (core_rs::room_width(state) - 180.0).max(110.0)),
            state.player.z + 6.0,
        )
    });
    (dx as f32, floor_y(cz))
}

/// View/arena-space bounding rect for clicking `修理商德利拉` in a `post_clear` boss room.
/// Matches the exact camera transform applied in `render()` and sprite bounds in `draw_world()`.
pub fn post_clear_delilah_screen_rect(state: &State) -> Option<crate::hud::MapRect> {
    if !state.post_clear {
        return None;
    }
    let (dx, dy) = post_clear_delilah_world_pos(state);
    let zoom = CAMERA_ZOOM as f32;
    let ground_y = ARENA_GROUND_Y as f32;
    let wx0 = dx - 48.0;
    let wy0 = dy - 122.0;
    let ax = VIEW_LEFT as f32 + (wx0 - state.camera_x as f32) * zoom;
    let ay = ground_y + (wy0 - state.camera_y as f32 - ground_y) * zoom;
    Some(crate::hud::MapRect {
        x: ax,
        y: ay,
        w: 96.0 * zoom,
        h: 128.0 * zoom,
    })
}

/// Returns `true` if arena/view pointer `(ax, ay)` hits the rendered post-clear Delilah NPC sprite.
pub fn hit_test_post_clear_delilah(state: &State, ax: f32, ay: f32) -> bool {
    let Some(r) = post_clear_delilah_screen_rect(state) else {
        return false;
    };
    ax >= r.x && ax <= r.x + r.w && ay >= r.y && ay <= r.y + r.h
}

pub fn scatter_hash(seed: u32, index: usize) -> f64 {
    let mut x = seed.wrapping_add((index as u32).wrapping_mul(0x9e37_79b1));
    x = (x ^ (x >> 15)).wrapping_mul(0x85eb_ca6b);
    x = (x ^ (x >> 13)).wrapping_mul(0xc2b2_ae35);
    x ^= x >> 16;
    f64::from(x) / 4_294_967_296.0
}

/// Map monster species id to its distinct row in `assets/monster-gibs.png` (8 rows x 4 chunks).
///
/// - row 0: green goblin (`grunt`, `coward`, default)
/// - row 1: crimson-red goblin (`goblinRed`, `cursedRed`)
/// - row 2: blue frost goblin (`goblinBlue`)
/// - row 3: charcoal elite goblin (`elite`, `throwerElite`, `deepElite`)
/// - row 4: pale caster goblin (`caster`, `burningThrower`)
/// - row 5: orange cat / lugaru (`cat`)
/// - row 6: dark-violet cursed lugaru boss (`lugaruBoss`, `deepBoss`)
/// - row 7: ochre-brown brute / tau (`brute`, `boss`)
pub fn monster_gib_row(enemy_type: &str) -> u32 {
    match enemy_type {
        "goblinRed" | "cursedRed" => 1,
        "goblinBlue" | "frostGoblin" | "frostGoblinChampion" => 2,
        "elite" | "throwerElite" | "deepElite" | "kinolBoss" => 3,
        "caster" | "burningThrower" => 4,
        "cat" | "sirogaru" | "lugaru" => 5,
        "lugaruBoss" | "deepBoss" | "kurogaru" | "kurogaruChampion" | "penrilBoss" => 6,
        "brute" | "boss" | "tauVanguard" => 7,
        _ => 0,
    }
}

/// Compute `(dx, height, rot_time)` for a death gib with initial parabolic flight,
/// one brief damped ground bounce, and final settled rest on the grass (no infinite sliding).
pub fn gib_bounce_state(t: f64, h0: f64, vx: f64, vy: f64, gravity: f64) -> (f64, f64, f64) {
    let g = gravity.max(1.0);
    let h0 = h0.max(0.0);
    let t = t.max(0.0);
    let v_imp = (vy * vy + 2.0 * g * h0).sqrt();
    let t_land = (vy + v_imp) / g;
    if t <= t_land {
        let h = (h0 + vy * t - 0.5 * g * t * t).max(0.0);
        return (vx * t, h, t);
    }
    let vy1 = v_imp * 0.28;
    let vx1 = vx * 0.32;
    let t_b1 = 2.0 * vy1 / g;
    let t_after = t - t_land;
    if t_after < t_b1 {
        let h = (vy1 * t_after - 0.5 * g * t_after * t_after).max(0.0);
        (vx * t_land + vx1 * t_after, h, t_land + t_after * 0.35)
    } else {
        (vx * t_land + vx1 * t_b1, 0.0, t_land + t_b1 * 0.35)
    }
}

#[inline]
fn is_set03_stage(stage_id: &str) -> bool {
    matches!(stage_id, "sunderland" | "sunderlandpoison")
}

fn scene_sheet_key(state: &State) -> &'static str {
    if is_set03_stage(&state.stage_id) {
        "sunderlandScene"
    } else if state.stage_id == "mirkwooddeep" {
        "forestDeep"
    } else {
        "forest"
    }
}

fn scene_piece_rect(state: &State, piece: &str) -> Option<[u32; 4]> {
    if is_set03_stage(&state.stage_id) {
        if let Some(r) = rect_at(&["SUNDERLAND_SCENE", "pieces", piece]) {
            return Some(r);
        }
    }
    rect_at(&["SCENE", "pieces", piece])
}

fn combat_vfx_rect(group: &str, frame_idx: usize) -> Option<[u32; 4]> {
    let arr = RENDER_TABLES.get("COMBAT_VFX")?.get(group)?.as_array()?;
    if arr.is_empty() {
        return None;
    }
    let r = arr[frame_idx % arr.len()].as_array()?;
    if r.len() < 4 {
        return None;
    }
    Some([
        r[0].as_u64()? as u32,
        r[1].as_u64()? as u32,
        r[2].as_u64()? as u32,
        r[3].as_u64()? as u32,
    ])
}

pub fn draw_backdrop(c: &mut Canvas<'_>, state: &State, sprites: &SpriteStore) {
    let deep = state.stage_id == "mirkwooddeep";
    let sheet_key = scene_sheet_key(state);
    let rw = room_width(state) as f32;
    let cam_x = camera_x(state);

    // Sky / background base
    c.fill_rect(
        0.0,
        0.0,
        rw,
        ARENA_HEIGHT as f32,
        Rgba::new(14, 20, 32, 255),
    );

    if let Some(sheet) = sprites.get(sheet_key) {
        let back_y = state.band_visual_back_y.unwrap_or(state.band_back_y) as f32;
        if let Some([sx, sy, sw, sh]) = scene_piece_rect(state, "far") {
            let mut x = -(cam_x * 0.3).rem_euclid(sw as f32);
            while x < rw {
                c.draw_image(
                    sheet, sx, sy, sw, sh, x, 0.0, sw as f32, back_y, false, 1.0, 0.0,
                );
                x += sw as f32;
            }
        }
        if let Some([sx, sy, sw, sh]) = scene_piece_rect(state, "mid") {
            let mut x = -(cam_x * 0.15).rem_euclid(sw as f32);
            while x < rw {
                c.draw_image(
                    sheet,
                    sx,
                    sy,
                    sw,
                    sh,
                    x,
                    (back_y - sh as f32).max(0.0),
                    sw as f32,
                    sh as f32,
                    false,
                    1.0,
                    0.0,
                );
                x += sw as f32;
            }
        }
        if deep {
            let cb_key = state.dungeon.as_ref().and_then(|d| {
                if state.cell == d.entry {
                    Some("deepEntryCloseback")
                } else if state.cell == d.boss {
                    Some("deepBossCloseback")
                } else {
                    d.cells
                        .get(state.cell)
                        .and_then(|cell| match (cell.col + 1, cell.row + 1) {
                            (1, 3) => Some("deepRoom13Closeback"),
                            (1, 4) => Some("deepRoom14Closeback"),
                            (2, 3) => Some("deepRoom23Closeback"),
                            (2, 4) => Some("deepRoom24Closeback"),
                            (3, 3) => Some("deepRoom33Closeback"),
                            (4, 2) => Some("deepRoom42Closeback"),
                            (4, 3) => Some("deepRoom43Closeback"),
                            _ => None,
                        })
                }
            });
            if let Some(cb) = cb_key.and_then(|k| sprites.get(k)) {
                c.draw_image(
                    cb,
                    0,
                    0,
                    cb.width(),
                    cb.height(),
                    0.0,
                    0.0,
                    rw,
                    back_y,
                    false,
                    1.0,
                    0.0,
                );
            }
        }
        if is_set03_stage(&state.stage_id) {
            let tile_scale = NATIVE_SCALE as f32;
            if state.stage_id == "sunderlandpoison" {
                // Script_70.pvf Set 03 adjacency: `tile0` (low-low, 203px) & `tile2` (high-low, 233px)
                // connect on the right to `tile0` or `tile1` (low-high, 233px); `tile1` & `tile3`
                // (high-high, 235px) connect on the right to `tile2` or `tile3`. All patterns are
                // cyclically valid and bottom-aligned at a uniform vertical scale so the upper
                // grass silhouette rolls smoothly with zero vertical step at tile seams.
                const POISON_TILE_PATTERNS: [[&str; 6]; 4] = [
                    ["tile0", "tile1", "tile3", "tile2", "tile0", "tile0"],
                    ["tile3", "tile2", "tile0", "tile1", "tile2", "tile1"],
                    ["tile1", "tile2", "tile0", "tile1", "tile3", "tile2"],
                    ["tile0", "tile1", "tile2", "tile1", "tile3", "tile2"],
                ];
                let pat = &POISON_TILE_PATTERNS[state.cell % POISON_TILE_PATTERNS.len()];
                let base_h = scene_piece_rect(state, "tile0")
                    .map(|r| r[3] as f32)
                    .unwrap_or(203.0);
                let base_ground_h = (ARENA_HEIGHT as f32 - back_y).max(base_h * tile_scale);
                let v_scale = base_ground_h / base_h;
                let ground_bottom = back_y + base_ground_h;
                let mut x = 0.0f32;
                let mut idx = 0usize;
                while x < rw {
                    let piece = pat[idx % pat.len()];
                    let rect =
                        scene_piece_rect(state, piece).or_else(|| scene_piece_rect(state, "tile0"));
                    if let Some([sx, sy, sw, sh]) = rect {
                        let dw = sw as f32 * tile_scale;
                        let dh = sh as f32 * v_scale;
                        let dy = ground_bottom - dh;
                        c.draw_image(sheet, sx, sy, sw, sh, x, dy, dw, dh, false, 1.0, 0.0);
                        x += dw;
                    } else {
                        break;
                    }
                    idx += 1;
                }
            } else {
                // 00005-雷鸣废墟.mp4 & Script_70.pvf Set 03: cycle ForestOver/Under/OverUnder/UnderOver
                // (`tile0..3`) per room cell so grass & winding forest dirt paths vary authentically.
                const TILE_PATTERNS: [[&str; 6]; 4] = [
                    ["tile0", "tile2", "tile3", "tile0", "tile2", "tile1"],
                    ["tile3", "tile0", "tile0", "tile0", "tile2", "tile1"],
                    ["tile0", "tile0", "tile2", "tile1", "tile3", "tile0"],
                    ["tile2", "tile3", "tile0", "tile2", "tile3", "tile1"],
                ];
                let pat = &TILE_PATTERNS[state.cell % TILE_PATTERNS.len()];
                let mut x = 0.0f32;
                let mut idx = 0usize;
                while x < rw {
                    let piece = pat[idx % pat.len()];
                    let rect =
                        scene_piece_rect(state, piece).or_else(|| scene_piece_rect(state, "tile0"));
                    if let Some([sx, sy, sw, sh]) = rect {
                        let dw = sw as f32 * tile_scale;
                        let ground_h = (ARENA_HEIGHT as f32 - back_y).max(sh as f32 * tile_scale);
                        c.draw_image(
                            sheet, sx, sy, sw, sh, x, back_y, dw, ground_h, false, 1.0, 0.0,
                        );
                        x += dw;
                    } else {
                        break;
                    }
                    idx += 1;
                }
            }
            // Native client ground mist (`sprite/map/fog.img`, from `../CommonAnimation/fog.ani`
            // for `sunderland`, or `pfog.ani` tinted `RGBA(120, 0, 150, 255)` for `sunderlandpoison`).
            if let Some([fx, fy, fw, fh]) = scene_piece_rect(state, "fog") {
                let dw = fw as f32 * tile_scale;
                let dh = fh as f32 * tile_scale;
                let is_poison = state.stage_id == "sunderlandpoison";
                let speed = if is_poison { 16.0 * tile_scale } else { 14.0 };
                let drift = ((state.time * speed as f64) as f32).rem_euclid(dw);
                let fog_y = back_y - dh * 0.24;
                let mut x = -drift;
                while x < rw + dw {
                    if is_poison {
                        c.draw_image_modulated(
                            sheet,
                            fx,
                            fy,
                            fw,
                            fh,
                            x,
                            fog_y,
                            dw,
                            dh,
                            false,
                            0.72,
                            [120, 0, 150],
                        );
                    } else {
                        c.draw_image(sheet, fx, fy, fw, fh, x, fog_y, dw, dh, false, 0.42, 0.0);
                    }
                    x += dw;
                }
            }
        } else if let Some([sx, sy, sw, sh]) = scene_piece_rect(state, "tile0") {
            let mut x = 0.0f32;
            let ground_h = (ARENA_HEIGHT as f32 - back_y).max(sh as f32);
            while x < rw {
                c.draw_image(
                    sheet, sx, sy, sw, sh, x, back_y, sw as f32, ground_h, false, 1.0, 0.0,
                );
                x += sw as f32;
            }
        } else {
            c.fill_rect(
                0.0,
                back_y,
                rw,
                ARENA_HEIGHT as f32 - back_y,
                if deep {
                    Rgba::new(26, 46, 42, 255)
                } else {
                    Rgba::new(36, 52, 34, 255)
                },
            );
        }
    } else {
        let back_y = state.band_visual_back_y.unwrap_or(state.band_back_y) as f32;
        c.fill_rect(0.0, 0.0, rw, back_y, Rgba::new(17, 23, 38, 255));
        c.fill_rect(
            0.0,
            back_y,
            rw,
            ARENA_HEIGHT as f32 - back_y,
            Rgba::new(44, 42, 68, 255),
        );
    }
}

pub fn draw_rain_splashes(c: &mut Canvas<'_>, state: &State, sprites: &SpriteStore) {
    if state.stage_id == "mirkwooddeep" || is_set03_stage(&state.stage_id) {
        return;
    }
    let Some(sheet) = sprites.get("weather") else {
        return;
    };
    let Some(ref room) = state.room else {
        return;
    };
    let Some(frames) = RENDER_TABLES
        .pointer("/WEATHER/raindrop")
        .and_then(|v| v.as_array())
    else {
        return;
    };
    if frames.is_empty() {
        return;
    }
    let left = room.left_wall;
    let right = room.right_wall;
    let depth = band_depth(state.band_back_y);
    let seed = state.seed.wrapping_add((state.cell as u32 + 1) * 7919 + 31);
    for i in 0..14usize {
        let phase = scatter_hash(seed, i * 5 + 1) * 1.2;
        let age = (state.time + phase) % 1.2;
        if age >= 0.35 {
            continue;
        }
        let x = (left + scatter_hash(seed, i * 5 + 2) * (right - left)) as f32;
        let z = scatter_hash(seed, i * 5 + 3) * depth;
        let f_idx = ((age / 0.35) * frames.len() as f64).floor() as usize;
        let f_idx = f_idx.min(frames.len() - 1);
        if let Some(arr) = frames[f_idx].as_array() {
            let sx = arr[0].as_u64().unwrap_or(0) as u32;
            let sy = arr[1].as_u64().unwrap_or(0) as u32;
            let sw = arr[2].as_u64().unwrap_or(0) as u32;
            let sh = arr[3].as_u64().unwrap_or(0) as u32;
            let w = sw as f32 * 0.9;
            let h = sh as f32 * 0.9;
            let alpha = (0.38 * (1.0 - age / 0.35)) as f32;
            c.draw_image(
                sheet,
                sx,
                sy,
                sw,
                sh,
                x - w * 0.5,
                floor_y(z) - h,
                w,
                h,
                false,
                alpha,
                0.0,
            );
        }
    }
}

pub fn draw_rain(c: &mut Canvas<'_>, state: &State, sprites: &SpriteStore, overlay_open: bool) {
    if state.stage_id == "mirkwooddeep"
        || is_set03_stage(&state.stage_id)
        || state.room.is_none()
        || state.intro_t.is_some()
    {
        return;
    }
    if (state.victory && !state.post_clear) || state.defeat || overlay_open {
        return;
    }
    let Some(sheet) = sprites.get("weather") else {
        return;
    };
    let left = VIEW_LEFT as f32;
    let width = VIEW_WIDTH;
    let height = ARENA_HEIGHT;
    let seed = state.seed.wrapping_add((state.cell as u32 + 1) * 7919);

    c.save();
    c.set_clip_rect(left, 0.0, width as f32, height as f32);
    let layers: [(usize, f64, f64, f64, f32); 2] = [
        (55, 0.95, 430.0, -76.0, 0.16),
        (40, 1.65, 760.0, -134.0, 0.25),
    ];
    let rain_rects: [(u32, u32, u32, u32); 2] = [(0, 0, 5, 43), (6, 0, 5, 22)];
    for (li, (count, scale_base, speed, wind, alpha)) in layers.into_iter().enumerate() {
        for i in 0..count {
            let h1 = scatter_hash(seed.wrapping_add(li as u32 * 997), i * 11 + 1);
            let h2 = scatter_hash(seed.wrapping_add(li as u32 * 997), i * 11 + 2);
            let h3 = scatter_hash(seed.wrapping_add(li as u32 * 997), i * 11 + 3);
            let sc = (scale_base * (0.8 + h3 * 0.45)) as f32;
            let (rx, ry, rw, rh) = rain_rects[(i + li) % rain_rects.len()];
            let w = rw as f32 * sc;
            let h = rh as f32 * sc;
            let span = height + f64::from(h);
            let drift = h1 * width + state.time * wind;
            let x = left + drift.rem_euclid(width) as f32;
            let y = ((state.time * speed + h2 * span) % span) as f32 - h;
            c.draw_image(
                sheet,
                rx,
                ry,
                rw,
                rh,
                x - w * 0.5,
                y,
                w,
                h,
                false,
                alpha,
                0.18,
            );
        }
    }
    c.restore();
}

fn draw_native_gate_part(
    c: &mut Canvas<'_>,
    sh: &tiny_skia::Pixmap,
    gx: f64,
    gz: f64,
    rect: [f64; 4],
    offset: [f64; 2],
    alpha: f32,
) {
    let scale = NATIVE_SCALE as f32;
    let dx = gx as f32 + offset[0] as f32 * scale;
    let dy = floor_y(gz) + offset[1] as f32 * scale;
    let dw = rect[2] as f32 * scale;
    let dh = rect[3] as f32 * scale;
    c.draw_image(
        sh,
        rect[0] as u32,
        rect[1] as u32,
        rect[2] as u32,
        rect[3] as u32,
        dx,
        dy,
        dw,
        dh,
        false,
        alpha,
        0.0,
    );
}

fn parse_gate_part(v: &serde_json::Value) -> Option<([f64; 4], [f64; 2])> {
    let r = v.get("rect")?.as_array()?;
    let o = v.get("offset")?.as_array()?;
    if r.len() < 4 || o.len() < 2 {
        return None;
    }
    Some((
        [
            r[0].as_f64()?,
            r[1].as_f64()?,
            r[2].as_f64()?,
            r[3].as_f64()?,
        ],
        [o[0].as_f64()?, o[1].as_f64()?],
    ))
}

pub fn draw_gates(c: &mut Canvas<'_>, state: &State, sprites: &SpriteStore) {
    for dir in MINIMAP_DIRS {
        draw_single_gate(c, state, sprites, dir);
    }
}

/// Depth (`z`) at which a room gate sorts against world props and actors (ADR 0069).
pub(crate) fn gate_depth_z(state: &State, sprites: &SpriteStore, dir: &str) -> Option<f64> {
    let cell = current_cell(state)?;
    if exit_mode(state, dir) == ExitMode::None {
        return None;
    }
    let room_spec = core_rs::TABLES
        .stages
        .get(&state.stage_id)
        .and_then(|s| s.rooms.get(cell.room));
    if let Some(native) = room_spec
        .and_then(|rs| rs.native_path_gates.as_ref())
        .and_then(|m| m.get(dir))
    {
        let sprite_key = native.sprite.as_deref().unwrap_or("nativePathGate");
        if sprites.get(sprite_key).is_some() {
            return Some(native.z);
        }
    }
    let bdepth = band_depth(state.band_back_y);
    if sprites.get("granflorisGates").is_some() {
        return Some(match dir {
            "W" | "E" => bdepth * 0.42,
            "N" => bdepth * 0.94,
            _ => 2.0,
        });
    }
    Some(match dir {
        "W" | "E" => bdepth * 0.42,
        "N" => ((ARENA_GROUND_Y - core_rs::dungeon::gate_art_rect(state, cell, "N").bottom)
            / DEPTH_SCALE)
            .max(0.0),
        _ => 0.0,
    })
}

fn draw_single_gate(c: &mut Canvas<'_>, state: &State, sprites: &SpriteStore, dir: &str) {
    let Some(cell) = current_cell(state) else {
        return;
    };
    let mode = exit_mode(state, dir);
    if mode == ExitMode::None {
        return;
    }
    let open = mode == ExitMode::Open;
    let sheet_key = scene_sheet_key(state);
    let sheet = sprites.get(sheet_key);
    let room_spec = core_rs::TABLES
        .stages
        .get(&state.stage_id)
        .and_then(|s| s.rooms.get(cell.room));

    if let Some(native) = room_spec
        .and_then(|rs| rs.native_path_gates.as_ref())
        .and_then(|m| m.get(dir))
    {
        let sprite_key = native.sprite.as_deref().unwrap_or("nativePathGate");
        if let Some(sh) = sprites.get(sprite_key) {
            if let Some(v) = native.parts.extra.get("under") {
                if let Some((r, o)) = parse_gate_part(v) {
                    draw_native_gate_part(c, sh, native.x, native.z, r, o, 1.0);
                }
            }
            draw_native_gate_part(
                c,
                sh,
                native.x,
                native.z,
                native.parts.frame.rect,
                native.parts.frame.offset,
                1.0,
            );
            let opened_at = state.room.as_ref().and_then(|r| r.native_gate_opened_at);
            let leaf_alpha = if !cell.cleared {
                1.0f32
            } else if let Some(t0) = opened_at {
                (1.0 - (state.time - t0) / 0.5).clamp(0.0, 1.0) as f32
            } else {
                0.0
            };
            if leaf_alpha > 0.0 {
                if let Some(v) = native.parts.extra.get("door") {
                    if let Some((r, o)) = parse_gate_part(v) {
                        draw_native_gate_part(c, sh, native.x, native.z, r, o, leaf_alpha);
                    }
                }
            }
            if open && cell.cleared {
                if let Some(v) = native.parts.extra.get("light") {
                    if let Some((r, o)) = parse_gate_part(v) {
                        let pulse = (0.62 + 0.2 * (0.5 + 0.5 * (state.time * 3.2).sin())) as f32;
                        let scale = NATIVE_SCALE as f32;
                        let dx = native.x as f32 + o[0] as f32 * scale;
                        let dy = floor_y(native.z) + o[1] as f32 * scale;
                        c.draw_image_additive(
                            sh,
                            r[0] as u32,
                            r[1] as u32,
                            r[2] as u32,
                            r[3] as u32,
                            dx,
                            dy,
                            r[2] as f32 * scale,
                            r[3] as f32 * scale,
                            false,
                            pulse,
                            0.0,
                        );
                    }
                }
            }
            if let Some(v) = native.parts.extra.get("over") {
                if let Some((r, o)) = parse_gate_part(v) {
                    draw_native_gate_part(c, sh, native.x, native.z, r, o, 1.0);
                }
            }
            return;
        }
    }

    let is_boss_door = state.dungeon.as_ref().is_some_and(|d| {
        let (dc, dr): (i32, i32) = match dir {
            "W" => (-1, 0),
            "E" => (1, 0),
            "N" => (0, -1),
            "S" => (0, 1),
            _ => (0, 0),
        };
        let target = d.cells.iter().position(|c| {
            c.col as i32 == cell.col as i32 + dc && c.row as i32 == cell.row as i32 + dr
        });
        target == Some(d.boss) || state.cell == d.boss
    });
    let variant = match (is_set03_stage(&state.stage_id), is_boss_door) {
        (true, true) => "set03_boss",
        (true, false) => "set03_normal",
        (false, true) => "set02_boss",
        (false, false) => "set02_normal",
    };

    if let (Some(sh), Some(dir_table)) = (
        sprites.get("granflorisGates"),
        RENDER_TABLES
            .get("GRANFLORIS_GATES")
            .and_then(|g| g.get(variant))
            .and_then(|v| v.get(dir)),
    ) {
        let bdepth = band_depth(state.band_back_y);
        let (gx, gz) = match dir {
            "W" => (36.0, bdepth * 0.42),
            "E" => (room_width(state) - 10.0, bdepth * 0.42),
            "N" => (core_rs::door_x(state, cell, "N"), bdepth * 0.94),
            _ => (core_rs::door_x(state, cell, "S"), 2.0),
        };
        if dir != "N" || state.stage_id == "sunderlandpoison" {
            if let Some(v) = dir_table.get("under") {
                if let Some((r, o)) = parse_gate_part(v) {
                    draw_native_gate_part(c, sh, gx, gz, r, o, 1.0);
                }
            }
        }
        if let Some(v) = dir_table.get("frame") {
            if let Some((r, o)) = parse_gate_part(v) {
                draw_native_gate_part(c, sh, gx, gz, r, o, 1.0);
            }
        }
        let opened_at = state.room.as_ref().and_then(|r| r.native_gate_opened_at);
        let leaf_alpha = if !cell.cleared {
            1.0f32
        } else if let Some(t0) = opened_at {
            (1.0 - (state.time - t0) / 0.5).clamp(0.0, 1.0) as f32
        } else {
            0.0
        };
        if leaf_alpha > 0.0 {
            if let Some(v) = dir_table.get("door") {
                if let Some((r, o)) = parse_gate_part(v) {
                    draw_native_gate_part(c, sh, gx, gz, r, o, leaf_alpha);
                }
            }
        }
        if open && cell.cleared {
            if let Some(v) = dir_table.get("light") {
                if let Some((r, o)) = parse_gate_part(v) {
                    let pulse = (0.62 + 0.2 * (0.5 + 0.5 * (state.time * 3.2).sin())) as f32;
                    let scale = NATIVE_SCALE as f32;
                    let dx = gx as f32 + o[0] as f32 * scale;
                    let dy = floor_y(gz) + o[1] as f32 * scale;
                    c.draw_image_additive(
                        sh,
                        r[0] as u32,
                        r[1] as u32,
                        r[2] as u32,
                        r[3] as u32,
                        dx,
                        dy,
                        r[2] as f32 * scale,
                        r[3] as f32 * scale,
                        false,
                        pulse,
                        0.0,
                    );
                }
            }
        }
        if let Some(v) = dir_table.get("over") {
            if let Some((r, o)) = parse_gate_part(v) {
                draw_native_gate_part(c, sh, gx, gz, r, o, 1.0);
            }
        }
        return;
    }

    let (spot_x, spot_bottom) = match dir {
        "E" => (room_width(state) as f32 - 34.0, ARENA_GROUND_Y as f32 + 4.0),
        "W" => (34.0, ARENA_GROUND_Y as f32 + 4.0),
        "S" => (
            core_rs::door_x(state, cell, "S") as f32,
            GATE_DOWN_BOTTOM as f32,
        ),
        _ => (
            core_rs::door_x(state, cell, "N") as f32,
            core_rs::dungeon::gate_art_rect(state, cell, "N").bottom as f32,
        ),
    };

    let (piece, door_piece) = match dir {
        "N" => ("gateUp", "doorUp"),
        "S" => ("gateDown", "doorDown"),
        _ => ("gate", "door"),
    };

    if let Some(sh) = sheet {
        if let Some([sx, sy, sw, sh_h]) = scene_piece_rect(state, piece) {
            let sc = prop_scale(piece);
            let gw = sw as f32 * sc[0] as f32;
            let gh = sh_h as f32 * sc[1] as f32;
            let mirror = dir == "W";
            let gate_alpha = 1.0;
            c.draw_image(
                sh,
                sx,
                sy,
                sw,
                sh_h,
                spot_x - gw * 0.5,
                spot_bottom - gh,
                gw,
                gh,
                mirror,
                gate_alpha,
                0.0,
            );
            if !open {
                if let Some([dsx, dsy, dsw, dsh]) = scene_piece_rect(state, door_piece) {
                    let dw = dsw as f32 * sc[0] as f32;
                    let dh = dsh as f32 * sc[1] as f32;
                    c.draw_image(
                        sh,
                        dsx,
                        dsy,
                        dsw,
                        dsh,
                        spot_x - dw * 0.5,
                        spot_bottom - dh,
                        dw,
                        dh,
                        mirror,
                        0.85,
                        0.0,
                    );
                }
            }
        }
    } else {
        let gw = 52.0f32;
        let gh = 82.0f32;
        c.fill_round_rect(
            spot_x - gw * 0.5,
            spot_bottom - gh,
            gw,
            gh,
            8.0,
            if open {
                Rgba::new(40, 85, 65, 220)
            } else {
                Rgba::new(42, 34, 48, 220)
            },
        );
    }
}

const POISON_SWAMP_LARGE_RECTS: [[u32; 4]; 8] = [
    [0, 0, 279, 71],
    [279, 0, 279, 71],
    [558, 0, 279, 71],
    [0, 71, 279, 71],
    [279, 71, 279, 71],
    [558, 71, 279, 71],
    [0, 142, 279, 71],
    [279, 142, 279, 71],
];

const POISON_SWAMP_MEDIUM_RECTS: [[u32; 4]; 8] = [
    [558, 142, 197, 50],
    [755, 142, 197, 50],
    [0, 213, 197, 50],
    [197, 213, 197, 50],
    [394, 213, 197, 50],
    [591, 213, 197, 50],
    [788, 213, 197, 50],
    [0, 263, 197, 50],
];

const POISON_SWAMP_SMALL_RECTS: [[u32; 4]; 8] = [
    [197, 263, 136, 37],
    [333, 263, 136, 37],
    [469, 263, 136, 37],
    [605, 263, 136, 37],
    [741, 263, 136, 37],
    [877, 263, 136, 37],
    [0, 313, 136, 37],
    [136, 313, 136, 37],
];

const POISON_GRASS_RECTS: [[u32; 4]; 8] = [
    [272, 313, 30, 18],
    [302, 313, 45, 20],
    [347, 313, 62, 22],
    [409, 313, 46, 32],
    [455, 313, 20, 21],
    [475, 313, 45, 37],
    [520, 313, 62, 40],
    [582, 313, 46, 34],
];

const POISON_SPOUT_BIG_RECTS: [[u32; 4]; 7] = [
    [628, 313, 20, 24],
    [648, 313, 25, 33],
    [673, 313, 26, 31],
    [699, 313, 24, 30],
    [723, 313, 18, 24],
    [741, 313, 23, 22],
    [764, 313, 21, 11],
];

const POISON_SPOUT_SMALL_RECTS: [[u32; 4]; 7] = [
    [785, 313, 17, 18],
    [802, 313, 19, 24],
    [821, 313, 20, 23],
    [841, 313, 18, 22],
    [859, 313, 15, 18],
    [874, 313, 19, 18],
    [893, 313, 17, 5],
];

const POISON_VFX_RECTS: [[u32; 4]; 10] = [
    [0, 0, 8, 8],    // poison1_0
    [8, 0, 5, 5],    // poison1_1
    [13, 0, 8, 9],   // poison1_2
    [21, 0, 8, 8],   // poison1_3
    [29, 0, 37, 17], // poison1_4 (wide puff)
    [66, 0, 30, 14], // poison1_5 (wide puff)
    [96, 0, 8, 8],   // poison2_0
    [104, 0, 5, 5],  // poison2_1
    [109, 0, 8, 9],  // poison2_2
    [117, 0, 8, 8],  // poison2_3
];

fn draw_prop(c: &mut Canvas<'_>, state: &State, prop: &Prop, sprites: &SpriteStore) {
    if prop.gone {
        return;
    }
    let x = prop.x as f32;
    let y = floor_y(prop.z);
    let sheet_key = scene_sheet_key(state);

    // Native `.NPK` poison swamps (`poisonswamp1/2/3.img`) & pink poison grass (`poisongrass.img`)
    if matches!(
        prop.piece.as_str(),
        "poisonSwampLarge" | "poisonSwampMedium" | "poisonSwampSmall" | "poisonGrass"
    ) {
        if let Some(sh) = sprites.get("poisonTraps") {
            let sc = prop.scale.unwrap_or([0.7132, 0.7132]);
            let phase = (prop.x.abs() as usize / 17).wrapping_add(prop.z.abs() as usize / 13);
            if prop.piece == "poisonGrass" {
                let [sx, sy, sw, sh_h] = POISON_GRASS_RECTS[phase % POISON_GRASS_RECTS.len()];
                let w = sw as f32 * sc[0] as f32;
                let h = sh_h as f32 * sc[1] as f32;
                c.draw_image(
                    sh,
                    sx,
                    sy,
                    sw,
                    sh_h,
                    x - w * 0.5,
                    y - h,
                    w,
                    h,
                    false,
                    1.0,
                    0.0,
                );
                return;
            }
            let rects = match prop.piece.as_str() {
                "poisonSwampLarge" => &POISON_SWAMP_LARGE_RECTS,
                "poisonSwampMedium" => &POISON_SWAMP_MEDIUM_RECTS,
                _ => &POISON_SWAMP_SMALL_RECTS,
            };
            let fi = (((state.time * 6.5) as usize) + phase) % rects.len();
            let [sx, sy, sw, sh_h] = rects[fi];
            let w = sw as f32 * sc[0] as f32;
            let h = sh_h as f32 * sc[1] as f32;
            c.draw_image(
                sh,
                sx,
                sy,
                sw,
                sh_h,
                x - w * 0.5,
                y - h * 0.62,
                w,
                h,
                false,
                0.96,
                0.0,
            );
            // Bubbling native poison spout accent on Large/Medium swamps
            if prop.piece != "poisonSwampSmall" {
                let spout_rects = if prop.piece == "poisonSwampLarge" {
                    &POISON_SPOUT_BIG_RECTS
                } else {
                    &POISON_SPOUT_SMALL_RECTS
                };
                let sfi = (((state.time * 7.0) as usize) + phase * 3) % spout_rects.len();
                let [bsx, bsy, bsw, bsh] = spout_rects[sfi];
                let bw = bsw as f32 * sc[0] as f32;
                let bh = bsh as f32 * sc[1] as f32;
                let bx = x + (((phase % 5) as f32 - 2.0) * w * 0.12);
                c.draw_image(
                    sh,
                    bsx,
                    bsy,
                    bsw,
                    bsh,
                    bx - bw * 0.5,
                    y - bh - h * 0.12,
                    bw,
                    bh,
                    false,
                    0.88,
                    0.0,
                );
            }
            return;
        }
    }

    if (prop.piece == "pillar" && !is_set03_stage(&state.stage_id))
        || prop.piece == "pillarPale"
        || prop.piece == "pillarDecor"
        || prop.piece == "pillarDamagedDecor"
    {
        if let Some(sh) = sprites.get("pillarPale") {
            let sc = prop.scale.unwrap_or_else(|| prop_scale(&prop.piece));
            let damaged = prop.piece == "pillarDamagedDecor";
            let (sx, sy, sw, sh_h) = if damaged {
                (
                    44u32,
                    0u32,
                    44u32.min(sh.width().saturating_sub(44)),
                    111u32.min(sh.height()),
                )
            } else {
                (0u32, 0u32, 44u32.min(sh.width()), 133u32.min(sh.height()))
            };
            let w = sw as f32 * sc[0] as f32;
            let h = sh_h as f32 * sc[1] as f32;
            let shake_x = if prop.hit_t > 0.0 {
                let amp = (prop.hit_t / 0.22).clamp(0.0, 1.0) as f32 * 3.5;
                ((prop.hit_t * 95.0).sin() as f32) * amp
            } else {
                0.0
            };
            c.draw_image(
                sh,
                sx,
                sy,
                sw,
                sh_h,
                x + shake_x - w * 0.5,
                y - h,
                w,
                h,
                false,
                1.0,
                0.0,
            );
            return;
        }
    }

    if prop.piece == "nativeFlora" {
        if let (Some(sh), Some(dec)) = (sprites.get("nativeFlora"), prop.native_decoration.as_ref())
        {
            if let Some(frames) = dec.extra.get("frames").and_then(|v| v.as_array()) {
                if !frames.is_empty() {
                    let frame_idx = if frames.len() == 1 {
                        0
                    } else {
                        let started = prop.native_animation_started_at;
                        let elapsed_ms = ((state.time - started).max(0.0) * 1000.0) as u64;
                        let total_ms: u64 = frames
                            .iter()
                            .map(|f| {
                                f.get("delay")
                                    .and_then(|d| d.as_u64())
                                    .unwrap_or(100)
                                    .max(1)
                            })
                            .sum::<u64>()
                            .max(1);
                        let mut rem = elapsed_ms % total_ms;
                        let mut chosen = 0;
                        for (i, f) in frames.iter().enumerate() {
                            let d = f
                                .get("delay")
                                .and_then(|v| v.as_u64())
                                .unwrap_or(100)
                                .max(1);
                            if rem < d {
                                chosen = i;
                                break;
                            }
                            rem -= d;
                        }
                        chosen
                    };
                    if let Some(frame) = frames.get(frame_idx) {
                        if let Some(rect) = frame.get("rect").and_then(|v| v.as_array()) {
                            if rect.len() == 4 {
                                let sx = rect[0].as_u64().unwrap_or(0) as u32;
                                let sy = rect[1].as_u64().unwrap_or(0) as u32;
                                let sw = rect[2].as_u64().unwrap_or(0) as u32;
                                let sh_h = rect[3].as_u64().unwrap_or(0) as u32;
                                let off = frame.get("offset").and_then(|v| v.as_array());
                                let ox = off
                                    .and_then(|a| a.first())
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0) as f32;
                                let oy = off
                                    .and_then(|a| a.get(1))
                                    .and_then(|v| v.as_f64())
                                    .unwrap_or(0.0) as f32;
                                let sc = prop.scale.unwrap_or([0.7132, 0.7132]);
                                let w = sw as f32 * sc[0] as f32;
                                let h = sh_h as f32 * sc[1] as f32;
                                if sw > 0 && sh_h > 0 {
                                    c.draw_image(
                                        sh,
                                        sx,
                                        sy,
                                        sw,
                                        sh_h,
                                        x + ox * sc[0] as f32,
                                        y + oy * sc[1] as f32,
                                        w,
                                        h,
                                        false,
                                        1.0,
                                        0.0,
                                    );
                                }
                            }
                        }
                    }
                    return;
                }
            }
        }
    }

    let dedicated = match prop.piece.as_str() {
        "treeReference" => sprites
            .get("treeReference")
            .map(|sh| (sh, 0u32, 0u32, 153u32, 203u32)),
        "treeBossFruit" => sprites
            .get("treeFruitReference")
            .map(|sh| (sh, 0, 0, 153, 203)),
        "goblinBunker" => sprites.get("goblinBunker").map(|sh| (sh, 0, 0, 142, 138)),
        _ => None,
    };
    if let Some((sh, sx, sy, sw, sh_h)) = dedicated {
        let sc = prop.scale.unwrap_or_else(|| prop_scale(&prop.piece));
        let w = sw as f32 * sc[0] as f32;
        let h = sh_h as f32 * sc[1] as f32;
        let eff_z = prop.sort_z.unwrap_or(prop.z);
        let alpha = if prop.broken {
            let age = (state.time - prop.broken_at).max(0.0);
            if age >= BREAK_ANIM {
                return;
            }
            (1.0 - age / BREAK_ANIM).clamp(0.0, 1.0) as f32
        } else if prop_occludes_player(state, &prop.piece, eff_z, x, y, w, h) {
            0.50
        } else {
            1.0
        };
        let shake_x = if prop.hit_t > 0.0 {
            let amp = (prop.hit_t / 0.22).clamp(0.0, 1.0) as f32 * 4.0;
            ((prop.hit_t * 95.0).sin() as f32) * amp
        } else {
            0.0
        };
        c.draw_image(
            sh,
            sx,
            sy,
            sw,
            sh_h,
            x + shake_x - w * 0.5,
            y - h,
            w,
            h,
            false,
            alpha,
            0.0,
        );
        return;
    }

    if let Some(sh) = sprites.get(sheet_key) {
        if let Some([sx, sy, sw, sh_h]) = scene_piece_rect(state, &prop.piece) {
            let sc = prop.scale.unwrap_or_else(|| prop_scale(&prop.piece));
            let w = sw as f32 * sc[0] as f32;
            let h = sh_h as f32 * sc[1] as f32;
            if prop.broken {
                let age = (state.time - prop.broken_at).max(0.0);
                if age >= BREAK_ANIM {
                    return;
                }
                let alpha = (1.0 - age / BREAK_ANIM).clamp(0.0, 1.0) as f32;
                let left = x - w * 0.5;
                let top = y - h;
                if prop.piece == "barrel" {
                    const BARREL_BREAK: [(&str, f32, f32); 12] = [
                        ("barrel1", 19.0, 28.0),
                        ("barrel2", 11.0, 32.0),
                        ("barrel3", 17.0, 34.0),
                        ("barrel4", 15.0, 32.0),
                        ("barrel5", 23.0, 26.0),
                        ("barrel6", 16.0, 27.0),
                        ("barrel7", 12.0, 31.0),
                        ("barrel8", 19.0, 34.0),
                        ("barrel9", 8.0, 28.0),
                        ("barrel10", 9.0, 28.0),
                        ("barrel11", 17.0, 28.0),
                        ("barrel12", 10.0, 31.0),
                    ];
                    let shown = ((age / BREAK_ANIM) * BARREL_BREAK.len() as f64) as usize;
                    for (idx, (chip, cx_off, cy_off)) in BARREL_BREAK.iter().enumerate() {
                        if idx > shown {
                            break;
                        }
                        if let Some([csx, csy, csw, csh]) = scene_piece_rect(state, chip) {
                            let cw = csw as f32 * sc[0] as f32;
                            let ch = csh as f32 * sc[1] as f32;
                            c.draw_image(
                                sh,
                                csx,
                                csy,
                                csw,
                                csh,
                                left + cx_off * sc[0] as f32,
                                top + cy_off * sc[1] as f32,
                                cw,
                                ch,
                                false,
                                alpha,
                                0.0,
                            );
                        }
                    }
                    return;
                }
                c.draw_image(sh, sx, sy, sw, sh_h, left, top, w, h, false, alpha, 0.0);
                return;
            }
            let shake_x = if prop.hit_t > 0.0 {
                let amp = (prop.hit_t / 0.22).clamp(0.0, 1.0) as f32 * 3.5;
                ((prop.hit_t * 95.0).sin() as f32) * amp
            } else {
                0.0
            };
            let eff_z = prop.sort_z.unwrap_or(prop.z);
            let prop_alpha = if prop_occludes_player(state, &prop.piece, eff_z, x, y, w, h) {
                0.50
            } else {
                1.0
            };
            c.draw_image(
                sh,
                sx,
                sy,
                sw,
                sh_h,
                x + shake_x - w * 0.5,
                y - h,
                w,
                h,
                false,
                prop_alpha,
                0.0,
            );
            return;
        }
    }

    if prop.solid {
        c.fill_round_rect(
            x - 18.0,
            y - 36.0,
            36.0,
            36.0,
            5.0,
            Rgba::new(112, 82, 52, 230),
        );
    }
}

/// Returns true when a foreground/midground tree or foliage prop stands in front of the player
/// (`eff_z < player.z`) and its screen-space bounding box overlaps the player silhouette.
fn prop_occludes_player(
    state: &State,
    piece: &str,
    eff_z: f64,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) -> bool {
    let is_occluding_tree = matches!(
        piece,
        "trunkTall"
            | "trunkBent"
            | "trunkMossy"
            | "treeLeafy"
            | "appleTree"
            | "treeDead"
            | "treeDeadTall"
            | "trunkHollow"
            | "snagTall"
            | "snagShort"
            | "snagStub"
            | "stumpBroken"
            | "fallenTrunk"
            | "fgBush"
            | "treeReference"
            | "treeBossFruit"
    );
    if !is_occluding_tree || eff_z >= state.player.z {
        return false;
    }
    let px = state.player.x as f32;
    let py_feet = floor_y(state.player.z) - state.player.y as f32;
    let py_top = py_feet - 84.0;
    let horiz = (px - x).abs() < w * 0.48 + 16.0;
    let vert = py_feet > (y - h) && py_top < y;
    horiz && vert
}

/// Draw classic 60/70 DNF white speech-bubble with black directional arrow (`↑`/`↓`/`←`/`→`)
/// above the player's top-right shoulder while dwelling at a doorway (`00005-雷鸣废墟.mp4` 2:41).
fn draw_door_dwell_bubble(c: &mut Canvas<'_>, cx: f32, cy: f32, dir: &str, time: f64, scale: f32) {
    let bob = ((time * 9.0).sin() as f32) * 1.0 * scale;
    let bx = cx;
    let by = cy + bob;
    let rx = 10.5 * scale;
    let ry = 8.0 * scale;

    // Small downward-left speech tail behind the oval
    let tail_x = bx - rx * 0.52;
    let tail_y = by + ry * 0.62;
    c.fill_ellipse(
        tail_x,
        tail_y,
        3.2 * scale,
        2.4 * scale,
        Rgba::new(28, 30, 36, 235),
    );
    c.fill_ellipse(
        tail_x - 1.6 * scale,
        tail_y + 2.2 * scale,
        1.8 * scale,
        1.4 * scale,
        Rgba::new(28, 30, 36, 225),
    );
    c.fill_ellipse(
        tail_x + 0.2 * scale,
        tail_y - 0.2 * scale,
        2.4 * scale,
        1.8 * scale,
        Rgba::new(252, 252, 252, 250),
    );
    c.fill_ellipse(
        tail_x - 1.5 * scale,
        tail_y + 2.0 * scale,
        1.2 * scale,
        0.9 * scale,
        Rgba::new(252, 252, 252, 245),
    );

    // Main white rounded oval bubble + crisp dark rim
    c.fill_ellipse(bx, by, rx, ry, Rgba::new(252, 252, 252, 252));
    c.stroke_ellipse(bx, by, rx, ry, Rgba::new(34, 38, 46, 235), 1.2 * scale);

    // Bold black directional arrow inside the bubble
    let ink = Rgba::new(18, 20, 24, 255);
    let sw = 2.6 * scale;
    match dir {
        "S" => {
            c.fill_rect(bx - sw * 0.5, by - 4.6 * scale, sw, 5.2 * scale, ink);
            for step in 0..4 {
                let half = (4.2 - step as f32 * 1.15) * scale;
                let y = by + (0.2 + step as f32 * 1.05) * scale;
                c.fill_rect(bx - half, y, half * 2.0, 1.25 * scale, ink);
            }
        }
        "N" => {
            c.fill_rect(bx - sw * 0.5, by - 0.6 * scale, sw, 5.2 * scale, ink);
            for step in 0..4 {
                let half = (4.2 - step as f32 * 1.15) * scale;
                let y = by - (1.4 + step as f32 * 1.05) * scale;
                c.fill_rect(bx - half, y, half * 2.0, 1.25 * scale, ink);
            }
        }
        "E" => {
            c.fill_rect(bx - 4.8 * scale, by - sw * 0.5, 5.4 * scale, sw, ink);
            for step in 0..4 {
                let half = (4.2 - step as f32 * 1.15) * scale;
                let x = bx + (0.2 + step as f32 * 1.05) * scale;
                c.fill_rect(x, by - half, 1.25 * scale, half * 2.0, ink);
            }
        }
        "W" => {
            c.fill_rect(bx - 0.6 * scale, by - sw * 0.5, 5.4 * scale, sw, ink);
            for step in 0..4 {
                let half = (4.2 - step as f32 * 1.15) * scale;
                let x = bx - (1.4 + step as f32 * 1.05) * scale;
                c.fill_rect(x, by - half, 1.25 * scale, half * 2.0, ink);
            }
        }
        _ => {}
    }
}

pub fn draw_player(c: &mut Canvas<'_>, state: &State, sprites: &SpriteStore) {
    let p = &state.player;
    if p.dead {
        return;
    }
    let facing = if p.attack_timer > 0.0 {
        p.swing_direction.horizontal(p.facing)
    } else {
        p.facing
    };
    let px = p.x as f32;
    let py = feet_y_player(p);
    let ground_y = floor_y(p.z);

    // Shadow
    c.fill_ellipse(
        px,
        ground_y + 3.0,
        (p.width * 0.75) as f32,
        6.0,
        Rgba::new(0, 0, 0, 86),
    );

    // Foot mark (bright neon-green oval ring on ground, always visible in all live states)
    if let Some(ui) = sprites.get("ui") {
        let fw = 130.0 / (265.0 / 84.0);
        let fh = 43.0 / (265.0 / 84.0);
        for _ in 0..4 {
            c.draw_image_additive(
                ui,
                1175,
                2901,
                81,
                28,
                px - fw * 0.5,
                ground_y - fh * 0.35,
                fw,
                fh,
                false,
                0.85,
                0.0,
            );
        }
    } else {
        c.fill_ellipse(px, ground_y, 20.0, 6.5, Rgba::new(140, 245, 50, 85));
        c.stroke_ellipse(px, ground_y, 20.0, 6.5, Rgba::new(198, 249, 68, 240), 2.2);
    }

    // Level-up golden light ring & particles
    let lvl_rem = state.xp_gauge_flash_until - state.time;
    if lvl_rem > 0.0 {
        let progress = (1.0 - lvl_rem / PROG_LEVEL_UP_FLASH_DURATION).clamp(0.0, 1.0) as f32;
        let radius = p.width as f32 * (0.6 + progress * 0.8);
        let opacity = 1.0 - progress;
        c.stroke_ellipse(
            px,
            ground_y,
            radius,
            radius * 0.18,
            Rgba::new(255, 203, 105, 255).with_alpha(opacity * 0.8),
            2.0,
        );
        for i in 0..6 {
            let angle =
                i as f32 * std::f32::consts::FRAC_PI_3 + progress * std::f32::consts::FRAC_PI_2;
            let sx = px + angle.cos() * radius;
            let sy =
                ground_y + angle.sin() * radius * 0.18 - progress * (44.0 + (i % 3) as f32 * 22.0);
            c.fill_rect(
                sx - 1.0,
                sy - 2.0,
                2.0,
                4.0,
                Rgba::new(255, 230, 165, 255).with_alpha(opacity * 0.85),
            );
        }
    }

    // Blood sword on back when hellbenter is active (not during hellbenterSlam)
    if p.skill_id.as_deref() != Some("hellbenterSlam")
        && p.buffs.get("hellbenter").copied().unwrap_or(0.0) > 0.0
    {
        if let Some(eff) = sprites.get("effects") {
            let tier = p.hellbenter_tier.clamp(1, 8);
            let sword_row = core_rs::TABLES.skill_order.len() as u32 + 10;
            let col = (tier - 1).min((eff.width() / 128).saturating_sub(1));
            let size = 112.0f32;
            let back_x = px - facing as f32 * 8.0;
            let centre_y = py - 1.325 * 84.0 + (0.5 - 0.18) * size;
            c.draw_image(
                eff,
                col * 128,
                sword_row * 128,
                128,
                128,
                back_x - size * 0.5,
                centre_y - size * 0.5,
                size,
                size,
                facing < 0,
                0.95,
                0.0,
            );
        } else {
            let tier = p.hellbenter_tier.max(1) as f32;
            let len = 36.0 + tier * 5.0;
            let back_x = px - facing as f32 * 10.0;
            c.draw_line(
                back_x,
                py - 28.0,
                back_x - facing as f32 * 12.0,
                py - 28.0 - len,
                Rgba::new(210, 28, 42, 230),
                4.0 + tier * 0.5,
            );
        }
    }

    let raging = p.buffs.get("bloodRage").copied().unwrap_or(0.0) > 0.0
        || p.skill_id.as_deref() == Some("hellbenterSlam");
    let sheet = sprites.slayer_sheet(&p.weapon_kind, raging);

    if let Some(sh) = sheet {
        let cell_w = 208u32;
        let cell_h = 176u32;
        let anchor_x = 88.0f32;
        let anchor_y = 156.0f32;
        let (row, col) = player_sprite_frame(state, p);
        let sx = (col % 64) * cell_w;
        let sy = (row * cell_h).min(sh.height().saturating_sub(cell_h));
        let dw = cell_w as f32;
        let dh = cell_h as f32;
        let flip = facing < 0;
        let draw_x = if flip {
            px - (dw - anchor_x)
        } else {
            px - anchor_x
        };
        let draw_y = py - anchor_y;

        // Mountain Breaker apex yellow flare behind him
        if p.skill_timer > 0.0 && p.skill_id.as_deref() == Some("mountainBreaker") {
            let dur = core_rs::TABLES
                .skills
                .get("mountainBreaker")
                .map(|s| s.duration.max(0.001))
                .unwrap_or(1.3);
            let prog = 1.0 - p.skill_timer / dur;
            if (0.325..=0.35).contains(&prog) {
                let scale = 1.45f32;
                let fw = dw * scale;
                let fh = dh * scale;
                let fx = if flip {
                    px - (fw - anchor_x * scale)
                } else {
                    px - anchor_x * scale
                };
                let fy = py - anchor_y * scale;
                let flare_sy = (8 * cell_h).min(sh.height().saturating_sub(cell_h));
                c.draw_image_additive(
                    sh, sx, flare_sy, cell_w, cell_h, fx, fy, fw, fh, flip, 0.9, 0.0,
                );
            }
        }

        let mut drawn_custom_body = false;
        if p.skill_timer > 0.0 && p.skill_id.as_deref() == Some("waveWheelSlasher") {
            if let Some(ww_body) = sprites.get("waveWheelBody") {
                let ww_col: u32 = if p.wave_wheel_phase == 1 {
                    let grab_prog = (p.wave_wheel_elapsed
                        / core_rs::player::WAVE_WHEEL_GRAB_DURATION)
                        .clamp(0.0, 0.999);
                    5 + ((grab_prog * 6.0) as u32).min(5)
                } else {
                    let dur = core_rs::TABLES
                        .skills
                        .get("waveWheelSlasher")
                        .map(|s| s.duration.max(0.001))
                        .unwrap_or(0.35);
                    let try_prog = (1.0 - p.skill_timer / dur).clamp(0.0, 0.999);
                    ((try_prog * 5.0) as u32).min(4)
                };
                let ww_sx = (ww_col * cell_w).min(ww_body.width().saturating_sub(cell_w));
                if p.wave_wheel_phase == 1 {
                    // Subtle golden-white invincibility shimmer during grab-spin-launch
                    c.draw_image_tinted(
                        ww_body,
                        ww_sx,
                        0,
                        cell_w,
                        cell_h,
                        draw_x - 2.0,
                        draw_y - 2.0,
                        dw + 4.0,
                        dh + 4.0,
                        flip,
                        0.32,
                        [255, 240, 180],
                    );
                }
                c.draw_image(
                    ww_body, ww_sx, 0, cell_w, cell_h, draw_x, draw_y, dw, dh, flip, 1.0, 0.0,
                );
                drawn_custom_body = true;
            }
        }
        if !drawn_custom_body {
            c.draw_image(
                sh, sx, sy, cell_w, cell_h, draw_x, draw_y, dw, dh, flip, 1.0, 0.0,
            );
        }

        // Purple-green poison tint overlay when player has active `poison` status
        if p.poison_timer > 0.0 {
            let pulse = ((state.time * 5.0).sin() * 0.5 + 0.5) as f32;
            let tint_rgb = [
                (126.0 + pulse * 30.0) as u8,
                (196.0 - pulse * 52.0) as u8,
                (132.0 + pulse * 84.0) as u8,
            ];
            c.draw_image_tinted(
                sh, sx, sy, cell_w, cell_h, draw_x, draw_y, dw, dh, flip, 0.38, tint_rgb,
            );
        }

        // BloodRage front cream crescent arc over the swing
        if p.on_ground
            && p.skill_timer <= 0.0
            && p.attack_timer > 0.0
            && p.buffs.get("bloodRage").copied().unwrap_or(0.0) > 0.0
        {
            let arc_prog = if p.attack_duration > 0.0 {
                (1.0 - p.attack_timer / p.attack_duration).clamp(0.0, 0.999)
            } else {
                0.0
            };
            let arc_col = ((arc_prog * 22.0) as u32).min(21);
            let arc_sx = arc_col * cell_w;
            let arc_sy = (10 * cell_h).min(sh.height().saturating_sub(cell_h));
            let arc_scale = 0.84f32;
            let arc_w = dw * arc_scale;
            let arc_h = dh * arc_scale;
            c.draw_image_additive(
                sh,
                arc_sx,
                arc_sy,
                cell_w,
                cell_h,
                draw_x + (dw - arc_w) * 0.5 + facing as f32 * 5.0,
                draw_y + (dh - arc_h) * 0.5 + 4.0,
                arc_w,
                arc_h,
                flip,
                0.82,
                0.0,
            );
        }

        // Subtle pulsing crimson ground aura when buffed by 刀魂之卡赞 (`kazan`)
        if p.buffs.get("kazan").copied().unwrap_or(0.0) > 0.0 {
            let kpulse = ((state.time * 7.5).sin() * 0.5 + 0.5) as f32;
            let foot_y = ARENA_GROUND_Y as f32 - p.z as f32 * DEPTH_SCALE as f32;
            c.stroke_ellipse(
                px,
                foot_y,
                26.0 + kpulse * 4.0,
                9.0 + kpulse * 1.5,
                Rgba::new(255, 76, 48, (145.0 + kpulse * 75.0) as u8),
                1.8,
            );
        }

        // Classic 60/70 DNF doorway dwell speech-bubble arrow above top-right shoulder
        if let Some(dir) = state.door_dwell_dir {
            draw_door_dwell_bubble(c, px + 18.0, py - 74.0, dir, state.time, 0.86);
        }

        // Native `.NPK` TripleSlash slash arcs (`sprite_character_swordman_effect_tripleslash.NPK`)
        if p.skill_timer > 0.0 && p.skill_id.as_deref() == Some("tripleSlash") {
            if let Some(vfx) = sprites.get("sunderlandVfx") {
                const CELL: u32 = 256;
                let dur = core_rs::TABLES
                    .skills
                    .get("tripleSlash")
                    .map(|s| s.duration.max(0.001))
                    .unwrap_or(0.28);
                let prog = (1.0 - p.skill_timer / dur).clamp(0.0, 0.999);
                let stage_row: u32 = match p.triple_slash_stage {
                    1 => 0,
                    2 => 1,
                    _ => 2,
                };
                let col = ((prog * 4.0) as u32).min(3);
                let arc_w = 216.0f32;
                let arc_h = 168.0f32;
                let cx = px + facing as f32 * 26.0;
                let cy = py - 58.0;
                let arc_alpha = (1.0 - prog * 0.35).clamp(0.35, 1.0) as f32;
                c.draw_image_additive(
                    vfx,
                    col * CELL,
                    stage_row * CELL,
                    CELL,
                    CELL,
                    cx - arc_w * 0.5,
                    cy - arc_h * 0.5,
                    arc_w,
                    arc_h,
                    flip,
                    arc_alpha,
                    0.0,
                );
            }
        }

        // Native `.NPK` Wave Wheel Slasher (`裂波斩`) slash arcs & rotating wave wheel (`vaneslash.NPK`)
        if p.skill_timer > 0.0 && p.skill_id.as_deref() == Some("waveWheelSlasher") {
            if let Some(vfx) = sprites.get("waveWheelVfx") {
                const CELL: u32 = 256;
                if p.wave_wheel_phase == 0 {
                    // Forward grab slash (`vaneslash/up.img` row 0 cols 0..5)
                    let dur = core_rs::TABLES
                        .skills
                        .get("waveWheelSlasher")
                        .map(|s| s.duration.max(0.001))
                        .unwrap_or(0.35);
                    let prog = (1.0 - p.skill_timer / dur).clamp(0.0, 0.999);
                    let col = ((prog * 5.0) as u32).min(4);
                    let size = 192.0f32;
                    let cx = px + p.facing as f32 * 42.0;
                    let cy = py - 58.0;
                    c.draw_image_additive(
                        vfx,
                        col * CELL,
                        0,
                        CELL,
                        CELL,
                        cx - size * 0.5,
                        cy - size * 0.5,
                        size,
                        size,
                        flip,
                        0.92,
                        0.0,
                    );
                } else {
                    // Rotating wave wheel (`vaneslash/lighting.img` 19 frames across rows 1..2)
                    let grab_prog = (p.wave_wheel_elapsed
                        / core_rs::player::WAVE_WHEEL_GRAB_DURATION)
                        .clamp(0.0, 0.999);
                    let frame = ((grab_prog * 19.0) as u32).min(18);
                    let r = 1 + (frame / 10);
                    let col = frame % 10;
                    let wheel_w = 286.0f32;
                    let wheel_h = 204.0f32;
                    let cx = px + p.facing as f32 * 48.0;
                    let cy = py - 46.0;
                    c.draw_image_additive(
                        vfx,
                        col * CELL,
                        r * CELL,
                        CELL,
                        CELL,
                        cx - wheel_w * 0.5,
                        cy - wheel_h * 0.5,
                        wheel_w,
                        wheel_h,
                        flip,
                        0.95,
                        0.0,
                    );
                    // Finisher downward launch slash (`vaneslash/down.img` row 0 cols 5..10)
                    if p.wave_wheel_elapsed >= 0.44 {
                        let fin_prog = ((p.wave_wheel_elapsed - 0.44)
                            / (core_rs::player::WAVE_WHEEL_GRAB_DURATION - 0.44).max(0.01))
                        .clamp(0.0, 0.999);
                        let dcol = 5 + ((fin_prog * 5.0) as u32).min(4);
                        let dsize = 216.0f32;
                        c.draw_image_additive(
                            vfx,
                            dcol * CELL,
                            0,
                            CELL,
                            CELL,
                            cx - dsize * 0.5,
                            cy - dsize * 0.5 - 12.0,
                            dsize,
                            dsize,
                            flip,
                            0.90,
                            0.0,
                        );
                    }
                }
            }
        }

        // Note: basic attack slash streaks (`slashlarge1/2/3.img`) are hit effects
        // rendered only via `"hitFlash"` when an attack actually connects with a target.
    } else {
        c.fill_round_rect(
            px - 15.0,
            py - 64.0,
            30.0,
            64.0,
            6.0,
            Rgba::new(220, 72, 68, 255),
        );
    }

    let label = player_overhead_label(p);
    c.fill_text(
        &label,
        px,
        py - 92.0,
        10.5,
        Rgba::new(240, 244, 252, 255),
        TextAlign::Center,
        Some(Rgba::new(16, 12, 24, 240)),
    );

    if p.freeze_timer > 0.0 {
        if let Some(sv) = sprites.get("statusVfx") {
            // Authentic DNF `freeze.img` ice crystal wrapping the player
            let fw = 165.0 * 0.52;
            let fh = 195.0 * 0.56;
            c.draw_image(
                sv,
                165,
                0,
                165,
                195,
                px - fw * 0.5,
                py - fh + 6.0,
                fw,
                fh,
                false,
                0.86,
                0.0,
            );
        } else {
            c.fill_round_rect(
                px - 28.0,
                py - 90.0,
                56.0,
                94.0,
                8.0,
                Rgba::new(118, 210, 255, 118),
            );
        }
        c.fill_text(
            "冰冻",
            px,
            py - 112.0,
            12.0,
            Rgba::new(165, 234, 255, 255),
            TextAlign::Center,
            Some(Rgba::new(12, 28, 56, 240)),
        );
    }

    if p.poison_timer > 0.0 {
        if let Some(pv) = sprites.get("poisonVfx") {
            // Animated native `poison1.img` / `poison2.img` bubbles rising over the player
            for b in 0..5usize {
                let cycle = (state.time * 1.35 + b as f64 * 0.23).fract() as f32;
                let rect_idx = match b {
                    0 => 4 + (((state.time * 5.0) as usize) % 2), // wide poison puff
                    1 => (((state.time * 8.0) as usize) + b) % 4,
                    2 => 6 + ((((state.time * 8.0) as usize) + b) % 4),
                    3 => (((state.time * 7.0) as usize) + b + 1) % 4,
                    _ => 6 + ((((state.time * 7.0) as usize) + b + 2) % 4),
                };
                let [sx, sy, sw, sh] = POISON_VFX_RECTS[rect_idx];
                let scale = if rect_idx == 4 || rect_idx == 5 {
                    0.95
                } else {
                    1.35
                };
                let bw = sw as f32 * scale;
                let bh = sh as f32 * scale;
                let bx = px
                    + ((b as f32 - 2.0) * 11.0)
                    + ((state.time * 3.8 + b as f64 * 1.7).sin() as f32) * 4.5;
                let by = py - 18.0 - cycle * 58.0;
                let alpha = (1.0 - (cycle - 0.65).max(0.0) / 0.35).clamp(0.25, 0.94);
                c.draw_image(
                    pv,
                    sx,
                    sy,
                    sw,
                    sh,
                    bx - bw * 0.5,
                    by - bh * 0.5,
                    bw,
                    bh,
                    false,
                    alpha,
                    0.0,
                );
            }
        }
        let tag_y = if p.freeze_timer > 0.0 {
            py - 128.0
        } else {
            py - 112.0
        };
        c.fill_text(
            "中毒",
            px,
            tag_y,
            12.0,
            Rgba::new(196, 245, 138, 255),
            TextAlign::Center,
            Some(Rgba::new(38, 12, 52, 240)),
        );
    }

    if p.stun_timer > 0.0 {
        if let Some(cv) = sprites.get("combatVfx") {
            let fi = ((state.time * 8.0) as usize) % 4;
            if let Some([sx, sy, sw, sh]) = combat_vfx_rect("stun", fi) {
                let dw = sw as f32 * 0.72;
                let dh = sh as f32 * 0.72;
                c.draw_image(
                    cv,
                    sx,
                    sy,
                    sw,
                    sh,
                    px - dw * 0.5,
                    py - 98.0 - dh * 0.5,
                    dw,
                    dh,
                    false,
                    0.95,
                    0.0,
                );
            }
        }
        c.fill_text(
            "眩晕",
            px,
            py - 116.0,
            12.0,
            Rgba::new(255, 232, 120, 255),
            TextAlign::Center,
            Some(Rgba::new(24, 16, 8, 240)),
        );
    }

    if p.curse_timer > 0.0 {
        let bob = ((state.time * 5.0).sin() * 2.5) as f32;
        if let Some(cv) = sprites.get("curseVfx") {
            let sw = cv.width();
            let sh = cv.height();
            let dw = (sw as f32 * 2.4).max(20.0);
            let dh = (sh as f32 * 2.4).max(22.0);
            let alpha = (0.82 + 0.16 * (state.time * 6.0).sin()) as f32;
            c.draw_image(
                cv,
                0,
                0,
                sw,
                sh,
                px - dw * 0.5,
                py - 134.0 + bob,
                dw,
                dh,
                false,
                alpha,
                0.0,
            );
        }
        c.fill_text(
            "诅咒",
            px,
            py - 104.0 + bob * 0.5,
            11.0,
            Rgba::new(196, 132, 255, 255),
            TextAlign::Center,
            Some(Rgba::new(18, 8, 28, 240)),
        );
    }

    if p.grabbed_timer > 0.0 {
        let pulse = (0.72 + 0.28 * (state.time * 18.0).sin()) as f32;
        if let Some(pv) = sprites.get("poisonVfx") {
            let puff_idx = 4 + (((state.time * 12.0) as usize) % 2);
            let [sx, sy, sw, sh] = POISON_VFX_RECTS[puff_idx];
            let scale = 1.25 + 0.18 * pulse;
            let dw = sw as f32 * scale;
            let dh = sh as f32 * scale;
            c.draw_image(
                pv,
                sx,
                sy,
                sw,
                sh,
                px - dw * 0.5,
                py - 34.0 - dh * 0.5,
                dw,
                dh,
                false,
                0.88 * pulse,
                0.0,
            );
            for b in 0..4usize {
                let angle = state.time * 7.5 + b as f64 * std::f64::consts::FRAC_PI_2;
                let bx = px + (angle.cos() as f32) * 22.0;
                let by = py - 34.0 + (angle.sin() as f32) * 16.0;
                let ridx = (((state.time * 10.0) as usize) + b) % 4;
                let [bsx, bsy, bsw, bsh] = POISON_VFX_RECTS[ridx];
                let bdw = bsw as f32 * 1.45;
                let bdh = bsh as f32 * 1.45;
                c.draw_image(
                    pv,
                    bsx,
                    bsy,
                    bsw,
                    bsh,
                    bx - bdw * 0.5,
                    by - bdh * 0.5,
                    bdw,
                    bdh,
                    false,
                    0.92,
                    0.0,
                );
            }
        }
        if let Some(cv) = sprites.get("combatVfx") {
            let fi = ((state.time * 10.0) as usize) % 4;
            if let Some([esx, esy, esw, esh]) = combat_vfx_rect("exclamation", fi) {
                let ew = esw as f32 * 0.72;
                let eh = esh as f32 * 0.72;
                c.draw_image(
                    cv,
                    esx,
                    esy,
                    esw,
                    esh,
                    px - ew * 0.5,
                    py - 144.0 - eh * 0.5,
                    ew,
                    eh,
                    false,
                    0.95,
                    0.0,
                );
            }
        }
        c.fill_text(
            "扑咬定身！连按挣脱",
            px,
            py - 126.0,
            12.0,
            Rgba::new(255, 136, 220, 255),
            TextAlign::Center,
            Some(Rgba::new(24, 4, 28, 245)),
        );
    }
}

pub fn player_overhead_label(p: &Player) -> String {
    let pname = p
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("阿努纳奇");
    format!("Lv.{} {}", p.level, pname)
}

struct SkillBeat {
    frames: u32,
    from: f64,
    until: f64,
    blood: bool,
}

fn eval_skill_beats(prog: f64, default_row: u32, first: u32, beats: &[SkillBeat]) -> (u32, u32) {
    let mut consumed = 0u32;
    for b in beats {
        let span = (b.until - b.from).max(0.0001);
        let local = ((prog - b.from) / span).clamp(0.0, 1.0);
        let step = consumed + ((local * b.frames as f64) as u32).min(b.frames.saturating_sub(1));
        consumed += b.frames;
        if prog <= b.until {
            let row = if b.blood { 7 } else { default_row };
            return (row, first + step);
        }
    }
    let last_blood = beats.last().is_some_and(|b| b.blood);
    let total: u32 = beats.iter().map(|b| b.frames).sum();
    (
        if last_blood { 7 } else { default_row },
        first + total.saturating_sub(1),
    )
}

fn player_sprite_frame(state: &State, p: &Player) -> (u32, u32) {
    if p.dead {
        return (4, 1);
    }
    if p.hurt_timer > 0.0 {
        return (4, 0);
    }
    if p.skill_timer > 0.0 {
        let sk_id = p.skill_id.as_deref().unwrap_or("");
        let dur = core_rs::TABLES
            .skills
            .get(sk_id)
            .map(|s| s.duration.max(0.001))
            .unwrap_or(0.5);
        let prog = (1.0 - p.skill_timer / dur).clamp(0.0, 1.0);
        return match sk_id {
            "upSlash" => (3, 6 + ((prog * 9.0) as u32).min(8)),
            "ghostSlash" => (13, ((prog * 18.0) as u32).min(17)),
            "normalWave" => (14, ((prog * 9.0) as u32).min(8)),
            "mountainBreaker" => eval_skill_beats(
                prog,
                5,
                0,
                &[
                    SkillBeat {
                        frames: 3,
                        from: 0.0,
                        until: 0.29,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 2,
                        from: 0.29,
                        until: 0.35,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 2,
                        from: 0.35,
                        until: 0.51,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 2,
                        from: 0.51,
                        until: 0.78,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 2,
                        from: 0.78,
                        until: 0.89,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 1,
                        from: 0.89,
                        until: 1.0,
                        blood: false,
                    },
                ],
            ),
            "rageBurst" => eval_skill_beats(
                prog,
                5,
                12,
                &[
                    SkillBeat {
                        frames: 1,
                        from: 0.0,
                        until: 0.04,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 3,
                        from: 0.04,
                        until: 0.5,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 4,
                        from: 0.5,
                        until: 0.7,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 2,
                        from: 0.7,
                        until: 1.0,
                        blood: false,
                    },
                ],
            ),
            "crossSlash" => {
                if p.cross_slash_stage >= 2 {
                    let p2 = (1.0 - p.skill_timer / core_rs::player::CROSS_SLASH_PUSH_DURATION)
                        .clamp(0.0, 0.999);
                    (5, 36 + ((p2 * 6.0) as u32).min(5))
                } else {
                    (5, 22 + ((prog * 14.0) as u32).min(13))
                }
            }
            "silverFall" => {
                if !p.silver_fall_landed {
                    // Immediately snap into forward-leaning downward-angled blade plunge
                    // (row 6, cols 8..11; skips upright windup col 7 so short hops never stall upright).
                    let elapsed = (0.65 - p.skill_timer).max(0.0);
                    let col = if elapsed < 0.04 {
                        8
                    } else if elapsed < 0.08 {
                        9
                    } else if elapsed < 0.14 {
                        10
                    } else {
                        11
                    };
                    (6, col)
                } else {
                    // Landed ground impact & sword pull-out recovery (row 6, cols 12..14)
                    let rec_p = (1.0 - p.skill_timer / core_rs::player::SILVER_FALL_LAND_RECOVERY)
                        .clamp(0.0, 0.999);
                    (6, 12 + ((rec_p * 3.0) as u32).min(2))
                }
            }
            "frenzy" => eval_skill_beats(
                prog,
                5,
                42,
                &[
                    SkillBeat {
                        frames: 6,
                        from: 0.0,
                        until: 0.52,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 8,
                        from: 0.52,
                        until: 0.85,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 3,
                        from: 0.85,
                        until: 1.0,
                        blood: false,
                    },
                ],
            ),
            "mountainRift" => eval_skill_beats(
                prog,
                6,
                0,
                &[
                    SkillBeat {
                        frames: 2,
                        from: 0.0,
                        until: 0.135,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 2,
                        from: 0.135,
                        until: 0.285,
                        blood: true,
                    },
                    SkillBeat {
                        frames: 2,
                        from: 0.285,
                        until: 0.6,
                        blood: true,
                    },
                    SkillBeat {
                        frames: 1,
                        from: 0.6,
                        until: 1.0,
                        blood: false,
                    },
                ],
            ),
            "graspHead" => eval_skill_beats(
                prog,
                6,
                21,
                &[
                    SkillBeat {
                        frames: 4,
                        from: 0.0,
                        until: 0.0968,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 3,
                        from: 0.0968,
                        until: 0.1935,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 8,
                        from: 0.1935,
                        until: 0.6774,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 2,
                        from: 0.6774,
                        until: 1.0,
                        blood: false,
                    },
                ],
            ),
            "berserk" => eval_skill_beats(
                prog,
                6,
                38,
                &[
                    SkillBeat {
                        frames: 4,
                        from: 0.0,
                        until: 0.35,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 6,
                        from: 0.35,
                        until: 1.0,
                        blood: false,
                    },
                ],
            ),
            "bloodyRave" => eval_skill_beats(
                prog,
                6,
                48,
                &[
                    SkillBeat {
                        frames: 3,
                        from: 0.0,
                        until: 0.056,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 2,
                        from: 0.056,
                        until: 0.182,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 3,
                        from: 0.182,
                        until: 0.839,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 5,
                        from: 0.839,
                        until: 1.0,
                        blood: false,
                    },
                ],
            ),
            "hellbenter" => eval_skill_beats(
                prog,
                11,
                0,
                &[SkillBeat {
                    frames: 15,
                    from: 0.0,
                    until: 0.5,
                    blood: false,
                }],
            ),
            "hellbenterSlam" => eval_skill_beats(
                prog,
                11,
                15,
                &[
                    SkillBeat {
                        frames: 2,
                        from: 0.0,
                        until: 0.22 / 5.4,
                        blood: false,
                    },
                    SkillBeat {
                        frames: 12,
                        from: 0.22 / 5.4,
                        until: 0.6 / 5.4,
                        blood: false,
                    },
                ],
            ),
            "backstep" => (6, 15 + ((prog * 6.0) as u32).min(5)),
            "tripleSlash" => {
                let (first, frames) = match p.triple_slash_stage {
                    1 => (0u32, 7u32),
                    2 => (7, 9),
                    _ => (16, 7),
                };
                (2, first + ((prog * frames as f64) as u32).min(frames - 1))
            }
            "kazan" => (11, ((prog * 15.0) as u32).min(14)),
            _ => (3, ((prog * 6.0) as u32).min(5)),
        };
    }
    if !p.on_ground && p.attack_timer > 0.0 {
        let elapsed = p.attack_duration - p.attack_timer;
        let prog = if p.attack_duration > 0.0 {
            (elapsed / p.attack_duration).clamp(0.0, 0.99)
        } else {
            0.0
        };
        return (2, 23 + ((prog * 4.0) as u32).min(3));
    }
    if p.attack_timer > 0.0 {
        let elapsed = p.attack_duration - p.attack_timer;
        let prog = if p.attack_duration > 0.0 {
            (elapsed / p.attack_duration).clamp(0.0, 0.99)
        } else {
            0.0
        };
        let (first, frames) = match p.combo_index {
            0 => (0, 7),
            1 => (7, 9),
            _ => (16, 7),
        };
        let col = first + ((prog * frames as f64) as u32).min(frames - 1);
        return (2, col);
    }
    if !p.on_ground {
        return (4, if p.vy < 0.0 { 2 } else { 3 });
    }
    if p.vx.abs() > 5.0 || p.vz.abs() > 5.0 {
        if p.dashing {
            let col = ((state.time * 10.5) as u32) % 8;
            return (1, col);
        }
        let col = ((state.time * 10.0) as u32) % 8;
        return (12, col);
    }
    let col = ((state.time * 6.0) as u32) % 4;
    (0, col)
}

fn enemy_frame(state: &State, enemy: &Enemy) -> u32 {
    let (idle, walk, attack, sweep, down) = match enemy.kind.as_str() {
        "caster" | "burningThrower" => ([0u32, 0], [1, 6], [7, 11], [7, 11], [12, 16]),
        "brute" | "boss" | "tauVanguard" => ([0, 1], [20, 27], [2, 6], [2, 6], [9, 12]),
        "cat" | "lugaruBoss" | "penrilBoss" | "sirogaru" | "kurogaru" | "kurogaruChampion"
        | "lugaru" => ([0, 0], [20, 28], [1, 4], [8, 11], [16, 19]),
        _ => ([0, 0], [11, 16], [0, 4], [0, 4], [5, 9]),
    };
    if enemy.dead || enemy.knockdown > 0.0 {
        return down[1];
    }
    if enemy.attack_timer > 0.0 {
        let range = if matches!(
            enemy.attack_kind.as_str(),
            "sweep" | "penril_jump1" | "penril_jump2" | "penril_try_bite"
        ) {
            sweep
        } else {
            attack
        };
        let dur = enemy.attack_duration.max(0.001);
        let prog = (1.0 - enemy.attack_timer / dur).clamp(0.0, 0.999);
        let span = range[1] - range[0];
        return range[0] + ((prog * (span + 1) as f64) as u32).min(span);
    }
    if enemy.vx.abs() > 1.0 || enemy.vz.abs() > 1.0 {
        let span = walk[1] - walk[0] + 1;
        return walk[0] + ((state.time * 10.0) as u32) % span;
    }
    let span = idle[1] - idle[0] + 1;
    idle[0] + ((state.time * 3.2) as u32) % span
}

pub fn champion_affix(enemy: &Enemy) -> Option<&'static str> {
    let champ = enemy.champion.as_deref()?;
    if champ == "fire" || champ == "champfire" {
        Some("火焰爆炸")
    } else if champ == "curse" {
        Some("诅咒")
    } else {
        Some("无法浮空")
    }
}

fn draw_champion_aura(
    c: &mut Canvas<'_>,
    state: &State,
    enemy: &Enemy,
    sprites: &SpriteStore,
    back: bool,
) {
    if enemy.dead {
        return;
    }
    let Some(ref champ) = enemy.champion else {
        return;
    };
    let is_fire = champ == "fire" || champ == "champfire";
    let ui_key = match (is_fire, back) {
        (true, true) => "champfireback",
        (true, false) => "champfire",
        (false, true) => "champdarkback",
        (false, false) => "champdark",
    };
    let ex = enemy.x as f32;
    let ey = feet_y_enemy(enemy);
    let ground_y = floor_y(enemy.z);
    let frames = RENDER_TABLES
        .get("UI")
        .and_then(|u| u.get(ui_key))
        .and_then(|v| v.get("frames"))
        .and_then(|f| f.as_array());

    if let (Some(ui), Some(frames)) = (sprites.get("ui"), frames) {
        if !frames.is_empty() {
            const UI_SCALE: f32 = (1.6 * 84.0) / 265.0;
            const AURA_FPS: f64 = 12.0;
            let idx = ((state.time.max(0.0) * AURA_FPS) as usize) % frames.len();
            if let Some(arr) = frames[idx].as_array() {
                if arr.len() >= 4 {
                    let fx = arr[0].as_u64().unwrap_or(0) as u32;
                    let fy = arr[1].as_u64().unwrap_or(0) as u32;
                    let fw = arr[2].as_u64().unwrap_or(0) as u32;
                    let fh = arr[3].as_u64().unwrap_or(0) as u32;
                    let dw = fw as f32 * UI_SCALE * CAMERA_ZOOM as f32;
                    let dh = fh as f32 * UI_SCALE * CAMERA_ZOOM as f32;
                    if back {
                        c.draw_image(
                            ui,
                            fx,
                            fy,
                            fw,
                            fh,
                            ex - dw * 0.5,
                            ey - dh * 0.82,
                            dw,
                            dh,
                            false,
                            0.85,
                            0.0,
                        );
                    } else {
                        c.draw_image_additive(
                            ui,
                            fx,
                            fy,
                            fw,
                            fh,
                            ex - dw * 0.5,
                            ey - dh * 0.82,
                            dw,
                            dh,
                            false,
                            0.85,
                            0.0,
                        );
                    }
                    return;
                }
            }
        }
    }

    // Animated procedural flame fallback when ui.png is unavailable
    let phase = (state.time * 8.0) as f32;
    let pulse = 0.85 + 0.15 * phase.sin();
    let (outer, inner) = if is_fire {
        (Rgba::new(255, 108, 32, 130), Rgba::new(255, 210, 90, 150))
    } else {
        (Rgba::new(178, 56, 238, 135), Rgba::new(236, 140, 255, 160))
    };
    let rx = (enemy.width as f32 * 0.95).max(26.0) * pulse;
    if back {
        c.fill_ellipse(ex, ground_y - 2.0, rx, 10.0 * pulse, outer);
        for i in 0..5 {
            let a = phase + i as f32 * 1.25;
            let fx = ex + (a * 0.7).sin() * (rx * 0.55);
            let fh = 16.0 + (a * 1.3).cos().abs() * 14.0;
            c.fill_ellipse(fx, ground_y - fh * 0.5, 8.0, fh * 0.55, outer);
        }
    } else {
        c.fill_ellipse(ex, ground_y, rx * 0.65, 6.5 * pulse, inner);
    }
}

pub fn draw_enemy(c: &mut Canvas<'_>, state: &State, enemy: &Enemy, sprites: &SpriteStore) {
    let jitter_x = if !enemy.dead && (enemy.hit_flash_timer > 0.0 || enemy.hurt_timer > 0.04) {
        let active_t = enemy.hit_flash_timer.max(enemy.hurt_timer * 0.65);
        let amp = (active_t / 0.12).clamp(0.0, 1.0) as f32 * 2.6;
        amp * ((state.time * 95.0 + f64::from(enemy.id) * 1.7).sin() as f32)
    } else {
        0.0
    };
    let ex = enemy.x as f32 + jitter_x;
    let ey = feet_y_enemy(enemy);
    let ground_y = floor_y(enemy.z);
    let w = enemy.width as f32;
    let h = enemy.height as f32;
    let is_boss = enemy.behavior == "boss";

    if !is_boss {
        c.fill_ellipse(
            ex,
            ground_y,
            (w * 0.55).max(14.0),
            5.0,
            Rgba::new(0, 0, 0, 100),
        );
    }

    draw_champion_aura(c, state, enemy, sprites, true);

    let custom_sheet = match enemy.kind.as_str() {
        "grunt" | "bomberGoblin" => sprites.get("goblinReference").map(|sh| (sh, 0u32, 76.0f32)),
        "caster" | "burningThrower" => sprites.get("casterReference").map(|sh| (sh, 0u32, 80.0f32)),
        "throwerElite" => sprites
            .get("throwerReference")
            .map(|sh| (sh, 0u32, 86.0f32)),
        "kinolBoss" => sprites
            .get("sunderlandMonsters")
            .map(|sh| (sh, 0u32, 86.0f32)),
        "tauVanguard" => sprites
            .get("sunderlandMonsters")
            .map(|sh| (sh, 1u32, 164.0f32)),
        "frostGoblin" | "frostGoblinChampion" => sprites
            .get("sunderlandMonsters")
            .map(|sh| (sh, 2u32, 76.0f32)),
        "sirogaru" => sprites.get("lugaruMonsters").map(|sh| (sh, 0u32, 74.0f32)),
        "kurogaru" | "kurogaruChampion" => {
            sprites.get("lugaruMonsters").map(|sh| (sh, 1u32, 74.0f32))
        }
        "lugaru" => sprites.get("lugaruMonsters").map(|sh| (sh, 2u32, 74.0f32)),
        "penrilBoss" => sprites.get("lugaruMonsters").map(|sh| (sh, 3u32, 74.0f32)),
        _ => None,
    };
    let sheet_and_row = custom_sheet.or_else(|| {
        sprites.get("monsters").map(|sh| {
            let (row, stand_h) = match enemy.kind.as_str() {
                "grunt" => (0, 76.0f32),
                "coward" => (1, 76.0),
                "caster" | "burningThrower" => (2, 80.0),
                "brute" | "tauVanguard" => (3, 164.0),
                "elite" | "throwerElite" | "kinolBoss" => (4, 86.0),
                "boss" => (5, 164.0),
                "goblinBlue" | "frostGoblinChampion" => (6, 76.0),
                "goblinRed" | "cursedRed" => (7, 76.0),
                "cat" => (8, 74.0),
                "deepElite" => (9, 75.0),
                "lugaruBoss" => (10, 74.0),
                _ => (0, 76.0),
            };
            (sh, row, stand_h)
        })
    });
    let drawn = if let Some((sh, row, stand_h)) = sheet_and_row {
        let cell_w = 360u32;
        let cell_h = 420u32;
        let anchor_x = 180.0f32;
        let anchor_y = 260.0f32;
        let max_col = (sh.width() / cell_w).saturating_sub(1);
        let col = enemy_frame(state, enemy).min(max_col);
        let sx = col * cell_w;
        let sy = (row * cell_h).min(sh.height().saturating_sub(cell_h));
        let scale = h / stand_h;
        let dw = cell_w as f32 * scale;
        let dh = cell_h as f32 * scale;
        let flip = enemy.facing < 0;
        let draw_x = if flip {
            ex - (cell_w as f32 - anchor_x) * scale
        } else {
            ex - anchor_x * scale
        };
        let draw_y = ey - anchor_y * scale;
        if enemy.silhouette {
            c.draw_image_white_silhouette(
                sh, sx, sy, cell_w, cell_h, draw_x, draw_y, dw, dh, flip, 1.0,
            );
        } else {
            if is_boss && !enemy.dead {
                c.draw_image_outline(
                    sh,
                    sx,
                    sy,
                    cell_w,
                    cell_h,
                    draw_x,
                    draw_y,
                    dw,
                    dh,
                    flip,
                    Rgba::new(156, 14, 28, 245),
                    1.6,
                );
            }
            c.draw_image(
                sh,
                sx,
                sy,
                cell_w,
                cell_h,
                draw_x,
                draw_y,
                dw,
                dh,
                flip,
                if enemy.dead { 0.45 } else { 1.0 },
                0.0,
            );
            if !enemy.dead && enemy.hit_flash_timer > 0.0 {
                let flash_alpha = ((enemy.hit_flash_timer / 0.12).clamp(0.0, 1.0) as f32) * 0.65;
                c.draw_image_white_silhouette(
                    sh,
                    sx,
                    sy,
                    cell_w,
                    cell_h,
                    draw_x,
                    draw_y,
                    dw,
                    dh,
                    flip,
                    flash_alpha,
                );
            }
            // Yellow self-destructing goblin flash + native `!` exclamation icon (00005-雷鸣废墟.mp4)
            if !enemy.dead && enemy.bomb_fuse > 0.0 {
                let blink_hz = if enemy.bomb_fuse < 0.6 { 26.0 } else { 14.0 };
                let pulse = ((state.time * blink_hz).sin() * 0.5 + 0.5) as f32;
                let glow_a = 0.45 + pulse * 0.45;
                c.draw_image_tinted(
                    sh,
                    sx,
                    sy,
                    cell_w,
                    cell_h,
                    draw_x,
                    draw_y,
                    dw,
                    dh,
                    flip,
                    glow_a,
                    [255, 224, 52],
                );
                if let Some(cv) = sprites.get("combatVfx") {
                    let fi = ((state.time * 9.0) as usize) % 3;
                    if let Some([esx, esy, esw, esh]) = combat_vfx_rect("exclamation", fi) {
                        let ew = esw as f32 * 0.85;
                        let eh = esh as f32 * 0.85;
                        c.draw_image(
                            cv,
                            esx,
                            esy,
                            esw,
                            esh,
                            ex - ew * 0.5,
                            ey - h - eh - 6.0,
                            ew,
                            eh,
                            false,
                            0.96,
                            0.0,
                        );
                    }
                }
            }
        }
        true
    } else {
        false
    };

    if !drawn {
        let body_col = match enemy.kind.as_str() {
            "goblinRed" | "cursedRed" | "burningThrower" => Rgba::new(196, 68, 56, 255),
            "goblinBlue" | "frostGoblin" | "frostGoblinChampion" => Rgba::new(68, 126, 206, 255),
            "boss" | "lugaruBoss" => Rgba::new(146, 54, 46, 255),
            _ => Rgba::new(82, 164, 88, 255),
        };
        if is_boss && !enemy.dead {
            c.stroke_round_rect(
                ex - w * 0.5 - 1.5,
                ey - h - 1.5,
                w + 3.0,
                h + 3.0,
                6.0,
                Rgba::new(156, 14, 28, 245),
                2.5,
            );
        }
        c.fill_round_rect(ex - w * 0.5, ey - h, w, h, 5.0, body_col);
        if !enemy.dead && enemy.hit_flash_timer > 0.0 {
            let flash_alpha = ((enemy.hit_flash_timer / 0.12).clamp(0.0, 1.0) as f32) * 0.65;
            c.fill_round_rect(
                ex - w * 0.5,
                ey - h,
                w,
                h,
                5.0,
                Rgba::new(255, 255, 255, 255).with_alpha(flash_alpha),
            );
        }
    }

    draw_champion_aura(c, state, enemy, sprites, false);

    if !enemy.dead {
        if is_boss {
            let title_y = ey - h.max(54.0) - 8.0;
            c.fill_text(
                &enemy.label,
                ex,
                title_y,
                10.5,
                Rgba::new(221, 4, 195, 255),
                TextAlign::Center,
                Some(Rgba::new(24, 4, 32, 235)),
            );
        } else if let Some(affix) = champion_affix(enemy) {
            let name_y = ey - h - 10.0;
            let affix_y = name_y - 12.0;
            c.fill_text(
                affix,
                ex,
                affix_y,
                10.0,
                Rgba::new(242, 246, 255, 255),
                TextAlign::Center,
                Some(Rgba::new(16, 10, 24, 235)),
            );
            let name_col = if enemy.kind == "kurogaruChampion" {
                Rgba::new(118, 255, 134, 255)
            } else {
                Rgba::new(169, 117, 229, 255)
            };
            c.fill_text(
                &enemy.label,
                ex,
                name_y,
                10.0,
                name_col,
                TextAlign::Center,
                Some(Rgba::new(24, 4, 32, 235)),
            );
        }
    }
}

const DECAL_PIECES: [&str; 16] = [
    "grassFlower",
    "sprout",
    "flower",
    "bush",
    "grassPatch",
    "leaves",
    "leavesBroad",
    "leavesDense",
    "pebble",
    "swampLarge",
    "swampMedium",
    "swampSmall",
    "poisonSwampLarge",
    "poisonSwampMedium",
    "poisonSwampSmall",
    "poisonGrass",
];

pub fn draw_world(c: &mut Canvas<'_>, state: &State, sprites: &SpriteStore) {
    for p in &state.props {
        if !p.gone && DECAL_PIECES.contains(&p.piece.as_str()) {
            draw_prop(c, state, p, sprites);
        }
    }

    struct WorldItem {
        z: f64,
        kind: u8,
        idx: usize,
    }
    let mut items = Vec::new();
    // ADR 0069: room gates participate in unified depth sorting with props & actors.
    for (idx, dir) in MINIMAP_DIRS.iter().enumerate() {
        if let Some(gz) = gate_depth_z(state, sprites, dir) {
            items.push(WorldItem {
                z: gz,
                kind: 8,
                idx,
            });
        }
    }
    for (idx, p) in state.props.iter().enumerate() {
        if !p.gone && !DECAL_PIECES.contains(&p.piece.as_str()) {
            items.push(WorldItem {
                z: p.sort_z.unwrap_or(p.z),
                kind: 0,
                idx,
            });
        }
    }
    for (idx, e) in state.enemies.iter().enumerate() {
        if !e.gone {
            items.push(WorldItem {
                z: e.z,
                kind: 1,
                idx,
            });
        }
    }
    for (idx, p) in state.pickups.iter().enumerate() {
        items.push(WorldItem {
            z: p.z,
            kind: 2,
            idx,
        });
    }
    for (idx, f) in state.fields.iter().enumerate() {
        items.push(WorldItem {
            z: f.z,
            kind: 3,
            idx,
        });
    }
    for (idx, pr) in state.projectiles.iter().enumerate() {
        items.push(WorldItem {
            z: pr.z,
            kind: 4,
            idx,
        });
    }
    for (idx, sh) in state.shots.iter().enumerate() {
        items.push(WorldItem {
            z: sh.z,
            kind: 5,
            idx,
        });
    }
    items.push(WorldItem {
        z: state.player.z,
        kind: 6,
        idx: 0,
    });
    if state.post_clear {
        let camp_z = state
            .post_clear_camp_pos
            .map(|(_, z)| z)
            .unwrap_or(state.player.z + 6.0);
        items.push(WorldItem {
            z: camp_z,
            kind: 7,
            idx: 0,
        });
    }

    items.sort_by(|a, b| {
        let tie = |k: u8| if k == 8 { 0 } else { k + 1 };
        b.z.total_cmp(&a.z)
            .then_with(|| tie(a.kind).cmp(&tie(b.kind)))
    });

    for item in items {
        match item.kind {
            8 => draw_single_gate(c, state, sprites, MINIMAP_DIRS[item.idx]),
            0 => draw_prop(c, state, &state.props[item.idx], sprites),
            1 => draw_enemy(c, state, &state.enemies[item.idx], sprites),
            2 => {
                let drop = &state.pickups[item.idx];
                let dx = drop.x as f32;
                let dy = if drop.kind == "blood_orb" {
                    (drop.y - depth_lift(drop.z)) as f32
                } else {
                    floor_y(drop.z)
                };
                if drop.kind == "blood_orb" {
                    let pulse = (0.94 + 0.06 * (state.time * 14.0 + drop.x * 0.05).sin()) as f32;
                    let size = (2.0 * drop.radius as f32 * pulse) / 0.595;
                    let life_alpha = if drop.life < 0.25 {
                        (drop.life / 0.25).max(0.2) as f32
                    } else {
                        1.0
                    };
                    let frame = ((state.time * 14.0 + drop.x * 0.05) as u32) % 6;
                    if let Some(eff) = sprites.get("effects") {
                        for back in (1..drop.trail.len()).rev() {
                            let pt = drop.trail[back];
                            let tx = pt[0] as f32;
                            let ty = (pt[1] - depth_lift(pt[2])) as f32;
                            let ta = life_alpha
                                * 0.5
                                * (1.0 - back as f32 / (drop.trail.len() as f32 + 1.0));
                            c.draw_image(
                                eff,
                                frame * 128,
                                14 * 128,
                                128,
                                128,
                                tx - size * 0.5,
                                ty - size * 0.5,
                                size,
                                size,
                                false,
                                ta,
                                0.0,
                            );
                        }
                        let halo = drop.radius as f32 * 1.25 * pulse;
                        c.fill_ellipse(
                            dx,
                            dy,
                            halo,
                            halo,
                            Rgba::new(225, 42, 66, 110).with_alpha(life_alpha),
                        );
                        c.draw_image(
                            eff,
                            frame * 128,
                            14 * 128,
                            128,
                            128,
                            dx - size * 0.5,
                            dy - size * 0.5,
                            size,
                            size,
                            false,
                            life_alpha,
                            0.0,
                        );
                        let hot = drop.radius as f32 * 0.42 * pulse;
                        c.fill_ellipse(
                            dx,
                            dy,
                            hot,
                            hot,
                            Rgba::new(255, 255, 255, 210).with_alpha(life_alpha),
                        );
                    } else {
                        c.fill_ellipse(dx, dy, 8.0, 8.0, Rgba::new(225, 42, 54, 230));
                    }
                } else {
                    crate::combat_info::draw_loot_plate(c, state, sprites, drop, dx, dy);
                }
            }
            3 => {
                let f = &state.fields[item.idx];
                let (prog, fade) = core_rs::combat::field_progress(f);
                let fx = f.x as f32;
                let fy = floor_y(f.z);
                if f.skill_id == "kinolLightning" {
                    // Authentic native `thunderstrike/magic.img` ground lightning circle
                    let pulse = ((f.clock * 16.0).sin() * 0.5 + 0.5) as f32;
                    let prog = (f.clock / f.span.max(0.01)).clamp(0.0, 1.0) as f32;
                    if let (Some(cv), Some([sx, sy, sw, sh])) =
                        (sprites.get("combatVfx"), combat_vfx_rect("thunderMagic", 0))
                    {
                        let scale = 0.42 + prog * 0.14;
                        let dw = sw as f32 * scale;
                        let dh = sh as f32 * scale * 0.44;
                        c.draw_image_additive(
                            cv,
                            sx,
                            sy,
                            sw,
                            sh,
                            fx - dw * 0.5,
                            fy - dh * 0.5,
                            dw,
                            dh,
                            false,
                            (0.65 + pulse * 0.35).clamp(0.0, 1.0),
                            0.0,
                        );
                    } else {
                        let r_x = 24.0 + prog * 14.0;
                        let r_y = 9.5 + prog * 5.5;
                        c.fill_ellipse(
                            fx,
                            fy,
                            r_x,
                            r_y,
                            Rgba::new(72, 200, 255, (38.0 + pulse * 48.0) as u8),
                        );
                        c.stroke_ellipse(
                            fx,
                            fy,
                            r_x,
                            r_y,
                            Rgba::new(150, 238, 255, (185.0 + pulse * 65.0) as u8),
                            2.0,
                        );
                    }
                } else if f.skill_id == "kazan" {
                    let pulse = ((f.clock * 5.0).sin() * 0.5 + 0.5) as f32;
                    let fade = if f.life - f.clock < 1.0 {
                        ((f.life - f.clock).max(0.0) as f32).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    if let Some(kazan_sh) = sprites.get("sunderlandKazan") {
                        // Row 0: native .NPK crimson magic circle (`summonarea.img`, 4 x 512x128)
                        let ci = ((f.clock * 8.0) as u32) % 4;
                        let cw = 310.0f32;
                        let ch = 82.0f32;
                        c.draw_image_additive(
                            kazan_sh,
                            ci * 512,
                            0,
                            512,
                            128,
                            fx - cw * 0.5,
                            fy - ch * 0.5,
                            cw,
                            ch,
                            false,
                            (0.86 + pulse * 0.14) * fade,
                            0.0,
                        );
                        // Row 1: native .NPK Kazan ghost apparition (`ghostkhazan1/2.img`, 8 x 128x128)
                        // Positioned behind the caster slightly up-back with additive translucency (matches 00005 @ 262s).
                        let gi = ((f.clock * 10.0) as u32) % 8;
                        let hover = ((f.clock * 4.2).sin() * 4.5) as f32;
                        let gw = 104.0f32;
                        let gh = 104.0f32;
                        let gx = fx - f.facing as f32 * 16.0 - gw * 0.5;
                        let gy = fy - gh * 1.06 + hover;
                        c.draw_image_additive(
                            kazan_sh,
                            gi * 128,
                            128,
                            128,
                            128,
                            gx,
                            gy,
                            gw,
                            gh,
                            f.facing < 0,
                            0.82 * fade,
                            0.0,
                        );
                    } else {
                        let rx = 145.0f32;
                        let ry = 46.0f32;
                        c.fill_ellipse(fx, fy, rx, ry, Rgba::new(210, 32, 24, (44.0 * fade) as u8));
                        c.stroke_ellipse(
                            fx,
                            fy,
                            rx,
                            ry,
                            Rgba::new(255, 78, 42, ((195.0 + pulse * 50.0) * fade) as u8),
                            3.0,
                        );
                        c.stroke_ellipse(
                            fx,
                            fy,
                            rx * 0.78,
                            ry * 0.78,
                            Rgba::new(255, 162, 68, ((155.0 + pulse * 60.0) * fade) as u8),
                            1.8,
                        );
                        // Floating ghostly Kazan flame silhouette at circle center
                        let hover = ((f.clock * 4.2).sin() * 5.0) as f32;
                        c.fill_ellipse(
                            fx,
                            fy - 42.0 + hover,
                            18.0,
                            28.0,
                            Rgba::new(255, 138, 48, (145.0 * fade) as u8),
                        );
                        c.fill_ellipse(
                            fx,
                            fy - 46.0 + hover,
                            10.0,
                            16.0,
                            Rgba::new(255, 232, 148, (175.0 * fade) as u8),
                        );
                    }
                } else if let Some(rift) = sprites.get("rift") {
                    let size = 501.0f32;
                    let dy = fy - size * 0.25;
                    let max_col = (rift.width() / 384).saturating_sub(1);
                    let col = ((prog.clamp(0.0, 0.999) * 45.0) as u32).min(max_col);
                    let flip = f.facing < 0;
                    let rows: &[u32] = if f.skill_id == "hellbenterSlam" {
                        &[2]
                    } else {
                        &[0, 1]
                    };
                    for &row in rows {
                        c.draw_image(
                            rift,
                            col * 384,
                            row * 384,
                            384,
                            384,
                            fx - size * 0.5,
                            dy - size * 0.5,
                            size,
                            size,
                            flip,
                            fade as f32,
                            0.0,
                        );
                    }
                } else {
                    c.fill_ellipse(
                        fx,
                        fy,
                        86.0,
                        22.0,
                        Rgba::new(230, 58, 36, 255).with_alpha(0.45 * fade as f32),
                    );
                    c.stroke_ellipse(
                        fx,
                        fy,
                        86.0,
                        22.0,
                        Rgba::new(255, 175, 70, 255).with_alpha(0.75 * fade as f32),
                        2.0,
                    );
                }
            }
            4 => {
                let pr = &state.projectiles[item.idx];
                let px = pr.x as f32;
                let py = (pr.y + pr.osc_y - depth_lift(pr.z)) as f32;
                let age = (pr.max_life - pr.life).max(0.0);
                let rot = -((age / 0.15) as f32) * std::f32::consts::TAU;
                let flip = pr.vx < 0.0;
                let drawn = match pr.native_object {
                    Some(30001) => sprites.get("goblinStone").map(|sh| {
                        c.draw_image(
                            sh,
                            0,
                            0,
                            32,
                            32,
                            px - 16.0,
                            py - 16.0,
                            32.0,
                            32.0,
                            false,
                            1.0,
                            rot,
                        );
                    }),
                    Some(30021) => sprites.get("goblinBomb").map(|sh| {
                        c.draw_image(
                            sh,
                            0,
                            0,
                            32,
                            32,
                            px - 16.0,
                            py - 16.0,
                            32.0,
                            32.0,
                            false,
                            1.0,
                            rot,
                        );
                    }),
                    Some(30057) => sprites.get("goblinIce").map(|sh| {
                        let ice_scale = NATIVE_SCALE as f32;
                        let frame = (((age + 1e-7) / 0.05) as u32) % 8;
                        // Trailing icy mist/sparkle decay particles along the Z-sine path.
                        for step in 1..=4i32 {
                            let trail_dt = f64::from(step) * 0.045;
                            if age < trail_dt {
                                continue;
                            }
                            let t_age = age - trail_dt;
                            let tx = (pr.x - pr.vx * trail_dt) as f32;
                            let t_osc = if pr.z_sine_amp > 0.0 {
                                -(t_age * pr.z_sine_rad_per_sec).sin() * pr.z_sine_amp
                            } else {
                                0.0
                            };
                            let ty = (pr.y + t_osc - depth_lift(pr.z)) as f32;
                            let fade = (1.0 - (trail_dt / 0.22) as f32).clamp(0.0, 1.0);
                            let r = (5.5 - f32::from(step as u8) * 0.8) * ice_scale;
                            c.fill_ellipse(
                                tx,
                                ty,
                                r,
                                r * 0.75,
                                Rgba::new(170, 232, 255, (fade * 140.0) as u8),
                            );
                        }
                        if let Some(aura) = sprites.get("goblinIceAura") {
                            let aura_frame = (((age + 1e-7) / 0.09) as u32) % 15;
                            let aw = 192.0 * ice_scale;
                            let ah = 64.0 * ice_scale;
                            c.draw_image_additive(
                                aura,
                                aura_frame * 192,
                                0,
                                192,
                                64,
                                px - aw * 0.5,
                                py - ah * 0.5,
                                aw,
                                ah,
                                flip,
                                85.0 / 255.0,
                                0.0,
                            );
                        }
                        let iw = 64.0 * ice_scale;
                        let ih = 64.0 * ice_scale;
                        c.draw_image(
                            sh,
                            frame * 64,
                            0,
                            64,
                            64,
                            px - iw * 0.5,
                            py - ih * 0.5,
                            iw,
                            ih,
                            flip,
                            1.0,
                            0.0,
                        );
                    }),
                    Some(30047) => sprites.get("goblinFire").map(|sh| {
                        let fire_scale = NATIVE_SCALE as f32 * 0.7;
                        let emit_end = if pr.stopped { pr.stopped_at } else { age };
                        let ref_vx = if pr.stopped { pr.stop_vx } else { pr.vx };
                        let ref_vy = if pr.stopped { pr.stop_vy } else { pr.vy };
                        let ref_g = if pr.stopped {
                            pr.stop_gravity
                        } else {
                            pr.gravity
                        };
                        let fire_flip = ref_vx < 0.0;
                        let start_em = (((age - 0.35 + 1e-7) / 0.02).ceil().max(0.0)) as i32;
                        let end_em = ((emit_end + 1e-7) / 0.02).floor() as i32;
                        let base_y = pr.y - depth_lift(pr.z);
                        let sz = 128.0 * fire_scale;
                        for em in start_em..=end_em {
                            let birth_age = f64::from(em) * 0.02;
                            let particle_age = (age - birth_age).max(0.0);
                            if particle_age >= 0.35 {
                                continue;
                            }
                            let life_frac = (particle_age / 0.35) as f32;
                            let fire_frame: u32 = if particle_age < 0.23 { 0 } else { 1 };
                            let dt_ref = emit_end - birth_age;
                            let jx = ((((em * 37 + pr.id as i32 * 13).rem_euclid(9)) - 4) as f32)
                                * 0.65
                                * fire_scale;
                            let jy = ((((em * 53 + pr.id as i32 * 7).rem_euclid(9)) - 4) as f32)
                                * 0.65
                                * fire_scale;
                            let fx = (pr.x - ref_vx * dt_ref) as f32 + jx;
                            let fy = (base_y - ref_vy * dt_ref + ref_g * dt_ref * dt_ref * 0.5)
                                as f32
                                + jy;
                            let decay = (1.0 - life_frac).powf(1.25);
                            let alpha = if fire_frame == 0 {
                                (0.45 + 0.55 * decay).clamp(0.0, 1.0)
                            } else {
                                (decay * 0.55).clamp(0.0, 1.0)
                            };
                            let p_sz = sz * (0.88 + 0.18 * (1.0 - life_frac));
                            c.draw_image(
                                sh,
                                fire_frame * 128,
                                0,
                                128,
                                128,
                                fx - p_sz * 0.5,
                                fy - p_sz * 0.5,
                                p_sz,
                                p_sz,
                                fire_flip,
                                alpha,
                                -std::f32::consts::PI,
                            );
                            if particle_age < 0.08 {
                                let glow_a = (1.0 - (particle_age / 0.08) as f32) * 0.42;
                                c.draw_image_additive(
                                    sh,
                                    0,
                                    0,
                                    128,
                                    128,
                                    fx - p_sz * 0.45,
                                    fy - p_sz * 0.45,
                                    p_sz * 0.9,
                                    p_sz * 0.9,
                                    fire_flip,
                                    glow_a,
                                    -std::f32::consts::PI,
                                );
                            }
                        }
                    }),
                    _ => None,
                };
                if drawn.is_none() {
                    let r = pr.radius as f32;
                    let col = match pr.native_object {
                        Some(30021) => Rgba::new(245, 130, 42, 255),
                        Some(30047) => Rgba::new(255, 92, 36, 255),
                        _ => Rgba::new(195, 205, 220, 255),
                    };
                    c.fill_ellipse(px, py, r, r, col);
                }
            }
            5 => {
                let sh = &state.shots[item.idx];
                let sx = sh.x as f32;
                let sy = (sh.y - depth_lift(sh.z)) as f32;
                let age = (sh.max_life - sh.life).max(0.0);
                if sh.skill_id == "normalWave" {
                    let frame = (((age + 1e-7) / (1.0 / 15.0)) as u32).min(4);
                    let size = 217.6f32;
                    let drawn = if let Some(nw) = sprites.get("normalWave") {
                        c.draw_image_additive(
                            nw,
                            frame * 320,
                            320,
                            320,
                            320,
                            sx - size * 0.5,
                            sy - size * 0.5,
                            size,
                            size,
                            sh.facing < 0,
                            0.95,
                            0.0,
                        );
                        true
                    } else if let Some(eff) = sprites.get("effects") {
                        c.draw_image_additive(
                            eff,
                            frame * 128,
                            31 * 128,
                            128,
                            128,
                            sx - size * 0.5,
                            sy - size * 0.5,
                            size,
                            size,
                            sh.facing < 0,
                            0.92,
                            0.0,
                        );
                        true
                    } else {
                        false
                    };
                    if !drawn {
                        c.fill_ellipse(sx, sy - 24.0, 28.0, 18.0, Rgba::new(225, 58, 72, 200));
                    }
                } else if sh.skill_id == "crossSlash" {
                    let frac = (age / sh.max_life.max(0.01)).clamp(0.0, 0.999);
                    let size = 136.0f32;
                    if let Some(cs) = sprites.get("crossSlashVfx") {
                        let frame = ((frac * 3.0) as u32).min(2);
                        c.draw_image_additive(
                            cs,
                            frame * 256,
                            2 * 256,
                            256,
                            256,
                            sx - size * 0.5,
                            sy - size * 0.5 - 42.0,
                            size,
                            size,
                            sh.facing < 0,
                            0.96,
                            0.0,
                        );
                    } else if let Some(eff) = sprites.get("effects") {
                        let frame = ((age / 0.05) as u32) % 6;
                        c.draw_image_additive(
                            eff,
                            frame * 128,
                            4 * 128,
                            128,
                            128,
                            sx - size * 0.5,
                            sy - size * 0.5 - 32.0,
                            size,
                            size,
                            sh.facing < 0,
                            0.95,
                            0.0,
                        );
                    } else {
                        c.fill_ellipse(sx, sy - 32.0, 32.0, 20.0, Rgba::new(235, 54, 68, 220));
                    }
                } else {
                    c.fill_ellipse(sx, sy - 24.0, 22.0, 14.0, Rgba::new(225, 92, 92, 200));
                }
            }
            6 => {
                draw_player(c, state, sprites);
            }
            7 => {
                let (dx, dy) = post_clear_delilah_world_pos(state);

                // Fixed post-clear 修理商德利拉
                if let Some(npc_sh) = sprites.get("sunderlandNpcs") {
                    let col = (((state.time * 4.0) as u32) % 4) * 96;
                    c.draw_image(
                        npc_sh,
                        col,
                        0,
                        96,
                        128,
                        dx - 48.0,
                        dy - 122.0,
                        96.0,
                        128.0,
                        false,
                        1.0,
                        0.0,
                    );
                } else if let Some(npc_sh) = sprites.get("npc") {
                    let f = KANNA_FRAMES[((state.time * 4.0) as usize) % KANNA_FRAMES.len()];
                    let dw = f[2] as f32 * 0.96;
                    let dh = f[3] as f32 * 0.96;
                    c.draw_image(
                        npc_sh,
                        f[0],
                        f[1],
                        f[2],
                        f[3],
                        dx - dw * 0.5,
                        dy - dh,
                        dw,
                        dh,
                        false,
                        1.0,
                        0.0,
                    );
                }
                c.fill_text(
                    "修理商德利拉",
                    dx,
                    dy - 108.0,
                    11.0,
                    Rgba::new(255, 224, 128, 255),
                    TextAlign::Center,
                    Some(Rgba::new(0, 0, 0, 235)),
                );
                c.fill_text(
                    "[U]/点击 商店 / 修理",
                    dx,
                    dy - 122.0,
                    9.5,
                    Rgba::new(165, 240, 175, 240),
                    TextAlign::Center,
                    Some(Rgba::new(0, 0, 0, 230)),
                );

                // Native `.NPK` post-clear campfire (`sprite/map/campfire.img`, 17 frames) right of Delilah
                let fx = dx + 76.0;
                let fy = dy + 4.0;
                let pulse = 0.85 + 0.15 * (state.time * 11.0).sin() as f32;
                // Subtle warm ground glow under the firewood pile
                c.fill_ellipse(
                    fx,
                    fy - 6.0,
                    38.0 * pulse,
                    13.0 * pulse,
                    Rgba::new(255, 168, 56, 52),
                );
                if let Some(fire_sh) = sprites.get("campfire") {
                    const CELL_W: u32 = 128;
                    const CELL_H: u32 = 208;
                    let scale = NATIVE_SCALE as f32;
                    let dw = CELL_W as f32 * scale;
                    let dh = CELL_H as f32 * scale;
                    let draw_x = fx - dw * 0.5;
                    let draw_y = fy - dh + 6.0;
                    // Col 16: firewood pile base
                    c.draw_image(
                        fire_sh,
                        16 * CELL_W,
                        0,
                        CELL_W,
                        CELL_H,
                        draw_x,
                        draw_y,
                        dw,
                        dh,
                        false,
                        1.0,
                        0.0,
                    );
                    // Cols 0..15: animated flame (14 FPS, additive glow)
                    let flame_col = ((state.time * 14.0) as u32) % 16;
                    c.draw_image_additive(
                        fire_sh,
                        flame_col * CELL_W,
                        0,
                        CELL_W,
                        CELL_H,
                        draw_x,
                        draw_y,
                        dw,
                        dh,
                        false,
                        0.96,
                        0.0,
                    );
                }
            }
            _ => {}
        }
    }

    // Active skill / rage slash visual
    let flip = state.player.facing < 0;
    if state.player.skill_timer > 0.0 {
        if let Some(sk_id) = state.player.skill_id.as_deref() {
            let dur = core_rs::TABLES
                .skills
                .get(sk_id)
                .map(|sk| sk.duration.max(0.1))
                .unwrap_or(0.5);
            let prog = (1.0 - (state.player.skill_timer / dur)).clamp(0.0, 0.999);
            let feet = feet_y_player(&state.player);
            let facing_f = state.player.facing as f32;

            if sk_id == "mountainRift" {
                if let Some(rift) = sprites.get("rift") {
                    let max_col = (rift.width() / 384).saturating_sub(1);
                    let frame = ((prog * 45.0) as u32).min(max_col);
                    let size = 501.0f32;
                    let px = state.player.x as f32;
                    let py = floor_y(state.player.z) - 125.0;
                    for row in [0u32, 1u32] {
                        c.draw_image(
                            rift,
                            frame * 384,
                            row * 384,
                            384,
                            384,
                            px - size * 0.5,
                            py - size * 0.5,
                            size,
                            size,
                            flip,
                            0.95,
                            0.0,
                        );
                    }
                }
            } else if sk_id == "normalWave" {
                if let Some(nw) = sprites.get("normalWave") {
                    let max_col = (nw.width() / 320).saturating_sub(1);
                    let frame = ((prog * 5.0) as u32).min(max_col);
                    let size = 217.6f32;
                    let px = state.player.x as f32 + facing_f * 21.76;
                    let py = feet - 21.76;
                    c.draw_image(
                        nw,
                        frame * 320,
                        0,
                        320,
                        320,
                        px - size * 0.5,
                        py - size * 0.5,
                        size,
                        size,
                        flip,
                        0.95,
                        0.0,
                    );
                }
            } else if sk_id == "crossSlash" {
                // Native `.NPK` `gorecross_slash.img` + `gorecross_cross.img` crisp bright red blood cross
                if state.player.cross_slash_stage <= 1 {
                    if let Some(cs) = sprites.get("crossSlashVfx") {
                        // Horizontal slash (cols 0..4) followed by vertical crescent slash (cols 4..8)
                        if (0.06..=0.84).contains(&prog) {
                            let slash_p = ((prog - 0.06) / 0.78).clamp(0.0, 0.999);
                            let col = ((slash_p * 8.0) as u32).min(7);
                            let sz = 158.0f32;
                            let sx = state.player.x as f32 + facing_f * 42.0;
                            let sy = feet - 52.0;
                            c.draw_image_additive(
                                cs,
                                col * 256,
                                0,
                                256,
                                256,
                                sx - sz * 0.5,
                                sy - sz * 0.5,
                                sz,
                                sz,
                                flip,
                                0.94,
                                0.0,
                            );
                        }
                        // Crisp bright red blood cross carved in front of the player
                        if prog >= 0.14 {
                            let cross_p = ((prog - 0.14) / 0.84).clamp(0.0, 0.999);
                            let col = ((cross_p * 11.0) as u32).min(10);
                            let sz = 142.0f32;
                            let cx = state.player.x as f32 + facing_f * 58.0;
                            let cy = feet - 56.0;
                            c.draw_image_additive(
                                cs,
                                col * 256,
                                256,
                                256,
                                256,
                                cx - sz * 0.5,
                                cy - sz * 0.5,
                                sz,
                                sz,
                                flip,
                                0.96,
                                0.0,
                            );
                        }
                    }
                }
            } else if sk_id == "silverFall" {
                // Native `.NPK` aerial downward-angled blade plunge streak (`jumpattackhold.img`),
                // aligned along the forward-leaning downward blade trajectory.
                if !state.player.silver_fall_landed {
                    if let Some(sf) = sprites.get("silverFallVfx") {
                        let sw = 118.0f32;
                        let sh = 136.0f32;
                        let sx = state.player.x as f32 + facing_f * 20.0;
                        let sy = feet - 32.0;
                        c.draw_image_additive(
                            sf,
                            0,
                            0,
                            256,
                            256,
                            sx - sw * 0.5,
                            sy - sh * 0.5,
                            sw,
                            sh,
                            flip,
                            0.92,
                            0.0,
                        );
                    }
                }
            } else if matches!(
                sk_id,
                "backstep" | "tripleSlash" | "kazan" | "waveWheelSlasher"
            ) {
                // `backstep` has no body overlay; `tripleSlash` uses `sunderlandVfx`;
                // `kazan` renders its native circle & ghost via `state.fields` (`sunderlandKazan`);
                // `waveWheelSlasher` renders its native `vaneslash` arcs & wheel via `waveWheelVfx`.
                // Skipping `effects.png` prevents indexing into EXTRA_ROWS (14=bloodOrb, 15=diveSlash, 16=rageSlash).
            } else if let (Some(row), Some(eff)) = (
                core_rs::TABLES
                    .skill_order
                    .iter()
                    .position(|id| id == sk_id)
                    .map(|i| i as u32),
                sprites.get("effects"),
            ) {
                let (from, to, frames, dx, dy, size) = match sk_id {
                    "upSlash" => (0.0f64, 1.0f64, 9u32, 34.0f32, -56.0f32, 156.0f32),
                    "mountainBreaker" => (0.38, 0.95, 6, 70.0, -66.0, 264.0),
                    "crossSlash" => (0.0, 1.0, 34, 75.0, -24.0, 405.0),
                    "bloodSword" => (0.0, 1.0, 27, 30.0, -32.0, 182.0),
                    "frenzy" => (0.07, 0.45, 13, 28.0, -62.0, 130.0),
                    "bloodyRave" => (0.0, 1.0, 24, 0.0, -180.0, 720.0),
                    "rageBurst" => (0.0, 0.99, 36, 0.0, -79.0, 317.0),
                    "bloodSnatch" => (0.0, 1.0, 19, 56.0, -46.0, 190.0),
                    "graspHead" => (0.0, 1.0, 31, 0.0, -82.67, 330.67),
                    "bloodEvil" => (0.0, 1.0, 15, 44.0, -30.0, 178.0),
                    "berserk" => (0.0, 1.0, 13, 0.0, -62.0, 130.0),
                    "ghostSlash" => (0.15 / 0.95, 0.45 / 0.95, 6, 31.28, -46.24, 144.16),
                    _ => (0.0, 1.0, 6, 32.0, -40.0, 128.0),
                };
                if prog >= from && prog <= to {
                    let local_p = ((prog - from) / (to - from).max(0.0001)).clamp(0.0, 0.999);
                    let max_col = (eff.width() / 128).saturating_sub(1);
                    let frame = ((local_p * frames as f64) as u32).min(max_col);
                    let px = state.player.x as f32 + facing_f * dx;
                    let py = feet + dy;
                    c.draw_image(
                        eff,
                        frame * 128,
                        row * 128,
                        128,
                        128,
                        px - size * 0.5,
                        py - size * 0.5,
                        size,
                        size,
                        flip,
                        0.92,
                        0.0,
                    );
                    if sk_id == "ghostSlash" {
                        let front_row = core_rs::TABLES.skill_order.len() as u32 + 16;
                        c.draw_image(
                            eff,
                            frame * 128,
                            front_row * 128,
                            128,
                            128,
                            px - size * 0.5,
                            py - size * 0.5,
                            size,
                            size,
                            flip,
                            0.92,
                            0.0,
                        );
                    }
                }
            }
        }
    } else if state.player.attack_timer > 0.0 {
        let facing = state.player.swing_direction.horizontal(state.player.facing);
        let flip = facing < 0;
        let px = state.player.x as f32 + facing as f32 * 34.0;
        let py = feet_y_player(&state.player) - 32.0;
        if state.player.buffs.contains_key("bloodRage") {
            if let Some(eff) = sprites.get("effects") {
                let dur = state.player.attack_duration.max(0.1);
                let prog = (1.0 - (state.player.attack_timer / dur)).clamp(0.0, 0.999);
                let frame = (prog * 8.0) as u32;
                let slash_sz = 92.0f32;
                c.draw_image(
                    eff,
                    frame * 128,
                    16 * 128,
                    128,
                    128,
                    px - slash_sz * 0.5,
                    py - slash_sz * 0.5,
                    slash_sz,
                    slash_sz,
                    flip,
                    0.78,
                    0.0,
                );
            } else {
                c.fill_ellipse(px, py, 24.0, 15.0, Rgba::new(235, 68, 76, 100));
            }
        }
    }
}

pub fn draw_foreground(c: &mut Canvas<'_>, state: &State, sprites: &SpriteStore) {
    // 00005-雷鸣废墟.mp4: Set 03 subtle upper ground mist (`fog.img` `[close]` `[upper]`)
    // 00006-猛毒雷鸣废墟.mp4: `pfog.ani` (`[close]`, 1.10x parallax, `RGBA(120, 0, 150, 255)`, 16 native px/s)
    // and bottom-edge foreground bushes (`granflorisbush03`).
    if is_set03_stage(&state.stage_id) {
        let rw = room_width(state) as f32;
        if let (Some(sh), Some([fx, fy, fw, fh])) = (
            sprites.get("sunderlandScene"),
            scene_piece_rect(state, "fog"),
        ) {
            let scale = NATIVE_SCALE as f32;
            let dw = fw as f32 * scale;
            let dh = fh as f32 * scale;
            let is_poison = state.stage_id == "sunderlandpoison";
            let speed = if is_poison { 16.0 * scale } else { 22.0 };
            let parallax = if is_poison {
                (state.camera_x as f32) * 0.10
            } else {
                0.0
            };
            let drift = ((state.time * speed as f64) as f32 + parallax).rem_euclid(dw);
            let fog_y = state.band_visual_back_y.unwrap_or(state.band_back_y) as f32 + 12.0;
            let mut x = -drift;
            while x < rw + dw {
                if is_poison {
                    c.draw_image_modulated(
                        sh,
                        fx,
                        fy,
                        fw,
                        fh,
                        x,
                        fog_y,
                        dw,
                        dh,
                        false,
                        0.68,
                        [120, 0, 150],
                    );
                } else {
                    c.draw_image(sh, fx, fy, fw, fh, x, fog_y, dw, dh, false, 0.22, 0.0);
                }
                x += dw;
            }
        }
        if let (Some(sh), Some([sx, sy, sw, sh_h])) = (
            sprites.get("sunderlandScene"),
            scene_piece_rect(state, "fgBush"),
        ) {
            let w = sw as f32 * 0.72;
            let h = sh_h as f32 * 0.72;
            let y = ARENA_HEIGHT as f32 - 38.0;
            let mut x = 60.0 + ((state.cell as f32 * 73.0) % 140.0);
            while x < rw - 80.0 {
                c.draw_image(sh, sx, sy, sw, sh_h, x - w * 0.5, y, w, h, false, 0.92, 0.0);
                x += 340.0;
            }
        }
    }
}

pub fn draw_effect(c: &mut Canvas<'_>, state: &State, effect: &Effect, sprites: &SpriteStore) {
    let alpha = if effect.max_life > 0.0 {
        (effect.life / effect.max_life).clamp(0.0, 1.0) as f32
    } else {
        1.0
    };
    match effect.kind.as_str() {
        "goblinBomb" => {
            let x = effect.x as f32;
            let ground_y = floor_y(effect.z);
            let age = (1.0 - alpha).clamp(0.0, 0.999);
            if let Some(cv) = sprites.get("combatVfx") {
                let fi = ((age * 8.0) as usize).min(7);
                if let Some([sx, sy, sw, sh]) = combat_vfx_rect("blast", fi) {
                    let scale = 0.85f32;
                    let dw = sw as f32 * scale;
                    let dh = sh as f32 * scale;
                    c.draw_image_additive(
                        cv,
                        sx,
                        sy,
                        sw,
                        sh,
                        x - dw * 0.5,
                        ground_y - dh * 0.72,
                        dw,
                        dh,
                        false,
                        (0.35 + alpha * 0.65).clamp(0.0, 1.0),
                        0.0,
                    );
                }
            }
        }
        "lightningBolt" => {
            let x = effect.x as f32;
            let ground_y = floor_y(effect.z);
            let flash = alpha;
            if let Some(cv) = sprites.get("combatVfx") {
                let age = (1.0 - alpha).clamp(0.0, 0.999);
                let fi = ((age * 3.0) as usize).min(2);
                if let Some([sx, sy, sw, sh]) = combat_vfx_rect("thunderWave", fi) {
                    let dw = sw as f32 * 0.58;
                    let dh = sh as f32 * 0.30;
                    c.draw_image_additive(
                        cv,
                        sx,
                        sy,
                        sw,
                        sh,
                        x - dw * 0.5,
                        ground_y - dh * 0.5,
                        dw,
                        dh,
                        false,
                        (0.4 + 0.6 * flash).clamp(0.0, 1.0),
                        0.0,
                    );
                }
            }
            if let Some(vfx) = sprites.get("sunderlandVfx") {
                const CELL: u32 = 256;
                let age = (1.0 - alpha).clamp(0.0, 0.999);
                let col = ((age * 4.0) as u32).min(3);
                // Full sky-to-ground electric bolt matching 00005-雷鸣废墟.mp4 @ 4:30 & 5:05
                let bolt_w = 186.0f32;
                let bolt_h = (ground_y + 18.0).max(360.0);
                let draw_alpha = (0.45 + 0.55 * flash).clamp(0.0, 1.0);
                c.draw_image_additive(
                    vfx,
                    col * CELL,
                    3 * CELL,
                    CELL,
                    CELL,
                    x - bolt_w * 0.5,
                    ground_y - bolt_h + 14.0,
                    bolt_w,
                    bolt_h,
                    false,
                    draw_alpha,
                    0.0,
                );
            } else {
                let top_y = (ground_y - 340.0).max(0.0);
                let segs = 7;
                let mut prev_x = x;
                let mut prev_y = top_y;
                for i in 1..=segs {
                    let t = i as f32 / segs as f32;
                    let next_y = top_y + (ground_y - top_y) * t;
                    let zig = if i == segs {
                        0.0
                    } else if i % 2 == 0 {
                        12.0
                    } else {
                        -12.0
                    };
                    let next_x = x + zig;
                    c.draw_line(
                        prev_x,
                        prev_y,
                        next_x,
                        next_y,
                        Rgba::new(92, 186, 255, (210.0 * flash) as u8),
                        12.0 * flash.max(0.35),
                    );
                    c.draw_line(
                        prev_x,
                        prev_y,
                        next_x,
                        next_y,
                        Rgba::new(240, 250, 255, (245.0 * flash) as u8),
                        4.5 * flash.max(0.35),
                    );
                    prev_x = next_x;
                    prev_y = next_y;
                }
            }
        }
        "speechBubble" => {
            let text = effect.text.trim();
            if !text.is_empty() {
                let ex = effect.x as f32;
                let ey = (effect.y - depth_lift(effect.z)) as f32;
                let fade = if effect.life < 0.35 {
                    (effect.life / 0.35).clamp(0.0, 1.0) as f32
                } else {
                    1.0
                };
                let font_size = 11.5f32;
                let text_w = c.fonts.measure_text(text, font_size);
                let pad_x = 10.0f32;
                let box_w = (text_w + pad_x * 2.0).max(52.0);
                let box_h = 22.0f32;
                let bx = ex - box_w * 0.5;
                let by = ey - box_h - 10.0;

                // Crisp DNF dark translucent speech bubble with subtle golden border and tail
                c.fill_round_rect(
                    bx,
                    by,
                    box_w,
                    box_h,
                    4.0,
                    Rgba::new(12, 16, 24, 212).with_alpha(fade),
                );
                c.stroke_round_rect(
                    bx,
                    by,
                    box_w,
                    box_h,
                    4.0,
                    Rgba::new(212, 196, 152, 224).with_alpha(fade),
                    1.0,
                );
                c.fill_polygon(
                    &[
                        (ex - 4.5, by + box_h - 0.5),
                        (ex + 4.5, by + box_h - 0.5),
                        (ex, by + box_h + 5.5),
                    ],
                    Rgba::new(12, 16, 24, 212).with_alpha(fade),
                );
                c.fill_text(
                    text,
                    ex,
                    by + box_h * 0.5 + 4.0,
                    font_size,
                    Rgba::new(250, 246, 232, 255).with_alpha(fade),
                    TextAlign::Center,
                    Some(Rgba::new(0, 0, 0, 210).with_alpha(fade)),
                );
            }
        }
        "damage" => {
            let x = effect.x as f32;
            let age = (1.0 - alpha).clamp(0.0, 1.0);
            let y = (effect.y - depth_lift(effect.z)) as f32 - age * 20.0;
            let draw_alpha = if alpha < 0.30 {
                (alpha / 0.30).clamp(0.0, 1.0)
            } else {
                1.0
            };
            if effect.miss {
                c.fill_text(
                    &effect.text,
                    x,
                    y,
                    14.0,
                    Rgba::new(205, 222, 240, 255).with_alpha(draw_alpha),
                    TextAlign::Center,
                    Some(Rgba::new(10, 14, 22, 235).with_alpha(draw_alpha)),
                );
            } else if let Some(dsh) = sprites.get("damageDigits") {
                const CELL_W: u32 = 24;
                const CELL_H: u32 = 22;
                const DIGIT_ADV: [f32; 10] =
                    [17.0, 11.0, 17.0, 17.0, 17.0, 17.0, 17.0, 17.0, 17.0, 17.0];
                let digits: Vec<usize> = effect
                    .text
                    .chars()
                    .filter_map(|ch| ch.to_digit(10).map(|d| d as usize))
                    .collect();
                if !digits.is_empty() {
                    let row: u32 = if effect.player_hit {
                        2
                    } else if effect.critical {
                        1
                    } else {
                        0
                    };
                    let pop = if age < 0.14 {
                        1.28 - (age / 0.14) * 0.28
                    } else {
                        1.0
                    };
                    let base_scale = if effect.critical { 0.96 } else { 0.72 };
                    let scale = base_scale * pop;
                    let total_w: f32 = digits.iter().map(|&d| DIGIT_ADV[d] * scale).sum();
                    let dw = CELL_W as f32 * scale;
                    let dh = CELL_H as f32 * scale;
                    let mut cur_x = x - total_w * 0.5;
                    for &d in &digits {
                        let adv = DIGIT_ADV[d] * scale;
                        let glyph_x = cur_x + (adv - dw) * 0.5;
                        c.draw_image(
                            dsh,
                            (d as u32) * CELL_W,
                            row * CELL_H,
                            CELL_W,
                            CELL_H,
                            glyph_x,
                            y - dh,
                            dw,
                            dh,
                            false,
                            draw_alpha,
                            0.0,
                        );
                        cur_x += adv;
                    }
                }
            } else {
                let col = if effect.player_hit {
                    Rgba::new(235, 52, 52, 255).with_alpha(draw_alpha)
                } else if effect.critical {
                    Rgba::new(255, 138, 32, 255).with_alpha(draw_alpha)
                } else {
                    Rgba::new(255, 224, 72, 255).with_alpha(draw_alpha)
                };
                let size = if effect.critical { 21.0 } else { 16.0 };
                c.fill_text(
                    &effect.text,
                    x,
                    y,
                    size,
                    col,
                    TextAlign::Center,
                    Some(Rgba::new(0, 0, 0, 230).with_alpha(draw_alpha)),
                );
            }
        }
        "hitFlash" => {
            let ex = effect.x as f32;
            let ey = (effect.y - depth_lift(effect.z)) as f32;
            let age = (1.0 - alpha).clamp(0.0, 1.0);
            let draw_alpha = if age > 0.72 {
                ((1.0 - age) / 0.28).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let flip = effect.dir < 0;
            let col: u32 = if age < 0.48 {
                0
            } else if age < 0.76 {
                1
            } else {
                2
            };
            let is_normal_slash_hit = !effect.gold && !effect.player_hit && effect.variant != 1;
            if is_normal_slash_hit {
                if let Some(slash_sh) = sprites.get("basicSlash") {
                    const SLASH_W: u32 = 320;
                    const SLASH_H: u32 = 184;
                    let row = if effect.variant >= 10 {
                        ((effect.variant - 10) as u32).min(2)
                    } else {
                        1
                    };
                    // Authentic 60/70 Swordman hit-only white-gold slash streak (00001 @ 2:44)
                    let base_scale = (effect.radius.max(0.5) as f32) * (0.48 + age * 0.08);
                    let dw = SLASH_W as f32 * base_scale;
                    let dh = SLASH_H as f32 * base_scale;
                    c.draw_image(
                        slash_sh,
                        col * SLASH_W,
                        row * SLASH_H,
                        SLASH_W,
                        SLASH_H,
                        ex - dw * 0.5,
                        ey - dh * 0.5,
                        dw,
                        dh,
                        flip,
                        draw_alpha,
                        0.0,
                    );
                } else if let Some(ish) = sprites.get("impactFlash") {
                    const CELL_W: u32 = 144;
                    const CELL_H: u32 = 128;
                    let base_scale = (effect.radius.max(0.5) as f32) * (0.38 + age * 0.07);
                    let dw = CELL_W as f32 * base_scale;
                    let dh = CELL_H as f32 * base_scale;
                    c.draw_image(
                        ish,
                        col * CELL_W,
                        2 * CELL_H,
                        CELL_W,
                        CELL_H,
                        ex - dw * 0.5,
                        ey - dh * 0.5,
                        dw,
                        dh,
                        flip,
                        draw_alpha,
                        0.0,
                    );
                }
            } else if let Some(ish) = sprites.get("impactFlash") {
                const CELL_W: u32 = 144;
                const CELL_H: u32 = 128;
                // Keep compact starburst for heavy skills / critical hits / boss impacts (row 0) and player hurt (row 1)
                let row: u32 = if effect.gold {
                    0
                } else if effect.player_hit || effect.variant == 1 {
                    1
                } else {
                    (effect.variant.min(2)) as u32
                };
                let base_scale = (effect.radius.max(0.5) as f32) * (0.34 + age * 0.075);
                let dw = CELL_W as f32 * base_scale;
                let dh = CELL_H as f32 * base_scale;
                c.draw_image(
                    ish,
                    col * CELL_W,
                    row * CELL_H,
                    CELL_W,
                    CELL_H,
                    ex - dw * 0.5,
                    ey - dh * 0.5,
                    dw,
                    dh,
                    flip,
                    draw_alpha,
                    0.0,
                );
            } else {
                // Procedural fallback starburst if sheet is unavailable
                let reach = (effect.radius.max(0.5) as f32) * (18.0 + age * 6.0);
                c.fill_ellipse(
                    ex,
                    ey,
                    reach * 0.55,
                    reach * 0.55,
                    Rgba::new(255, 252, 224, 240).with_alpha(draw_alpha),
                );
            }
        }
        "hitWord" => {
            let x = effect.x as f32;
            let y = (effect.y - depth_lift(effect.z)) as f32;
            c.fill_text(
                &effect.text,
                x,
                y,
                13.0,
                Rgba::new(228, 231, 237, 255).with_alpha(alpha),
                TextAlign::Left,
                Some(Rgba::new(0, 0, 0, 220).with_alpha(alpha)),
            );
        }
        "pickupText" | "xp" => {
            let x = if effect.anchor == "player" {
                state.player.x as f32
            } else {
                effect.x as f32
            };
            let base_y = if effect.anchor == "player" {
                feet_y_player(&state.player) - 96.0
            } else {
                (effect.y - depth_lift(effect.z)) as f32
            };
            let y = base_y - (1.0 - alpha) * 20.0;
            let xp_digits: Option<String> = if effect.kind == "xp" && effect.amount > 0 {
                Some(format!("+{}", effect.amount))
            } else if let Some(prefix) = effect.text.strip_suffix(" Exp") {
                if !prefix.is_empty() && prefix.chars().all(|ch| ch.is_ascii_digit() || ch == '+') {
                    Some(prefix.to_string())
                } else {
                    None
                }
            } else {
                None
            };
            if let (Some(dsh), Some(num_str)) = (sprites.get("experienceDigits"), xp_digits) {
                const ADVANCES: [f32; 11] = [
                    12.0, 7.0, 11.0, 11.0, 11.0, 10.0, 11.0, 11.0, 11.0, 11.0, 10.0,
                ];
                let scale = NATIVE_SCALE as f32;
                let slots: Vec<usize> = num_str
                    .chars()
                    .filter_map(|ch| {
                        if ch == '+' {
                            Some(10)
                        } else {
                            ch.to_digit(10).map(|d| d as usize)
                        }
                    })
                    .collect();
                let num_w: f32 = slots.iter().map(|&s| ADVANCES[s]).sum::<f32>() * scale;
                let gap = scale;
                let exp_w = 18.0 * scale;
                let total_w = num_w + gap + exp_w;
                let edge = camera_x(state);
                let margin = total_w * 0.5 + 5.0 / CAMERA_ZOOM as f32;
                let cx = x.clamp(edge + margin, edge + window_width() as f32 - margin);
                let mut cur_x = cx - total_w * 0.5;
                let cell_sz = 16.0 * scale;
                for &slot in &slots {
                    c.draw_image(
                        dsh,
                        (slot as u32) * 16,
                        0,
                        16,
                        16,
                        cur_x,
                        y - cell_sz,
                        cell_sz,
                        cell_sz,
                        false,
                        alpha,
                        0.0,
                    );
                    cur_x += ADVANCES[slot] * scale;
                }
                c.fill_text(
                    "Exp",
                    cur_x + gap,
                    y - 2.0,
                    10.0,
                    Rgba::new(150, 245, 165, 255).with_alpha(alpha),
                    TextAlign::Left,
                    Some(Rgba::new(0, 0, 0, 220).with_alpha(alpha)),
                );
            } else {
                c.fill_text(
                    &effect.text,
                    x,
                    y,
                    13.0,
                    Rgba::new(150, 245, 165, 255).with_alpha(alpha),
                    TextAlign::Center,
                    Some(Rgba::new(0, 0, 0, 220).with_alpha(alpha)),
                );
            }
        }
        "silverShockwave" => {
            let elapsed_ratio = (1.0 - alpha).clamp(0.0, 0.999);
            let cx = effect.x as f32;
            let cy = floor_y(effect.z);
            if let Some(sf) = sprites.get("silverFallVfx") {
                // Crisp silver-white ground shockwave ring (`shockwavearea/wave-d.img`, 5 frames of 512x256).
                // Peak ring (`wave_d3`/`wave_d4`) fills 464/512 of cell width and ~150/256 of cell height;
                // sizing `dw = 2 * R / 0.90625` and `dh = dw * 0.34` aligns both horizontal outer edge (`±R`)
                // and ground-plane depth (`±R * DEPTH_SCALE`) 1:1 with the actual AoE hitbox.
                const WAVE_D_RING_FILL_X: f32 = 464.0 / 512.0;
                let col = ((elapsed_ratio * 5.0) as u32).min(4);
                let dw = (effect.radius as f32 * 2.0) / WAVE_D_RING_FILL_X;
                let dh = dw * 0.34;
                c.draw_image_additive(
                    sf,
                    col * 512,
                    256,
                    512,
                    256,
                    cx - dw * 0.5,
                    cy - dh * 0.50,
                    dw,
                    dh,
                    false,
                    (alpha * 1.10).min(0.95),
                    0.0,
                );
                // Brief vertical silver impact flash (`shockwavearea/wave-u.img`, 2 frames),
                // scaled proportionally to shockwave radius.
                if elapsed_ratio < 0.42 {
                    let u_col = if elapsed_ratio < 0.20 { 1u32 } else { 2u32 };
                    let usz = (effect.radius as f32 * 0.95).clamp(76.0, 132.0);
                    c.draw_image_additive(
                        sf,
                        u_col * 256,
                        0,
                        256,
                        256,
                        cx - usz * 0.5,
                        cy - usz * 0.68,
                        usz,
                        usz,
                        false,
                        ((1.0 - elapsed_ratio / 0.42) * 0.78).clamp(0.0, 0.78),
                        0.0,
                    );
                }
            } else {
                let r = (effect.radius as f32) * (0.45 + elapsed_ratio * 0.55);
                c.stroke_ellipse(
                    cx,
                    cy,
                    r,
                    r * DEPTH_SCALE as f32,
                    Rgba::new(236, 244, 255, 255).with_alpha(alpha * 0.9),
                    3.5,
                );
            }
        }
        "shockwave" => {
            let r = (effect.radius as f32) * (1.15 - alpha * 0.35);
            let col = if effect.gold {
                Rgba::new(255, 209, 102, 255)
            } else if effect.arc {
                Rgba::new(255, 176, 102, 255)
            } else {
                Rgba::new(235, 92, 68, 255)
            };
            let stroke_w = if effect.gold {
                6.0
            } else if effect.arc {
                4.0
            } else {
                2.5
            };
            c.stroke_ellipse(
                effect.x as f32,
                floor_y(effect.z),
                r,
                r * DEPTH_SCALE as f32,
                col.with_alpha(alpha * 0.85),
                stroke_w,
            );
        }
        "rageGather" => {
            let elapsed = (effect.max_life - effect.life).max(0.0);
            if elapsed >= effect.delay && !state.player.dead {
                let span = (effect.max_life - effect.delay).max(1e-4);
                let t = ((elapsed - effect.delay) / span).clamp(0.0, 1.0) as f32;
                let shrink = if t < 0.6 { 1.0 } else { 1.0 - (t - 0.6) / 0.4 };
                if shrink > 0.0 {
                    let sh = state.player.height as f32 * 1.3;
                    let px = state.player.x as f32;
                    let py = feet_y_player(&state.player) - sh;
                    if let Some(eff) = sprites.get("effects") {
                        let col = ((t * 4.0) as u32).min(3);
                        let sz = 46.0 * shrink;
                        let gx = px + state.player.facing as f32 * sh * 0.4;
                        c.draw_image(
                            eff,
                            col * 128,
                            24 * 128,
                            128,
                            128,
                            gx - sz * 0.5,
                            py - sz * 0.5,
                            sz,
                            sz,
                            state.player.facing < 0,
                            shrink,
                            0.0,
                        );
                    }
                    let star_t = t / 0.45;
                    if star_t <= 1.0 {
                        let star_a = 0.95
                            * if star_t < 0.35 {
                                1.0
                            } else {
                                1.0 - (star_t - 0.35) / 0.65
                            };
                        let half = sh * 0.27;
                        for i in 0..12 {
                            let ang = (i as f32 / 12.0) * std::f32::consts::TAU
                                + std::f32::consts::FRAC_PI_6 * 0.5;
                            let reach = half * if i % 3 == 0 { 1.15 } else { 0.72 };
                            c.draw_line(
                                px + ang.cos() * half * 0.25,
                                py + ang.sin() * half * 0.25,
                                px + ang.cos() * reach,
                                py + ang.sin() * reach,
                                Rgba::new(120, 196, 236, 230).with_alpha(star_a),
                                (sh * 0.022).max(1.0),
                            );
                        }
                        c.fill_ellipse(
                            px,
                            py,
                            half * 0.85,
                            half * 0.22,
                            Rgba::new(255, 255, 255, 240).with_alpha(star_a),
                        );
                        c.fill_ellipse(
                            px,
                            py,
                            half * 0.2,
                            half * 0.72,
                            Rgba::new(255, 255, 255, 240).with_alpha(star_a),
                        );
                    }
                }
            }
        }
        "ghost" => {
            let ex = effect.x as f32;
            let ey = (effect.y - depth_lift(effect.z)) as f32;
            let r = effect.radius.max(18.0) as f32;
            c.stroke_ellipse(
                ex,
                ey,
                r,
                r * 0.65,
                Rgba::new(148, 92, 235, 255).with_alpha(alpha * 0.75),
                6.0,
            );
        }
        "bloodStrand" => {
            if let Some(eff) = sprites.get("effects") {
                let progress = (1.0 - alpha).clamp(0.0, 1.0);
                let to_x = state.player.x as f32 - state.player.facing as f32 * 4.0;
                let to_y = feet_y_player(&state.player) - state.player.height as f32 * 0.62;
                let sx = effect.x as f32;
                let sy = (effect.y - depth_lift(effect.z)) as f32;
                let hx = sx + (to_x - sx) * progress;
                let hy = sy + (to_y - sy) * progress;
                let dx = hx - sx;
                let dy = hy - sy;
                let len = dx.hypot(dy);
                if len >= 1.0 {
                    let col = ((progress * 4.0) as u32).min(3);
                    let sz = (len / (112.0 / 128.0)) * 1.08;
                    let ang = dy.atan2(dx) + std::f32::consts::FRAC_PI_2;
                    c.draw_image(
                        eff,
                        col * 128,
                        15 * 128,
                        128,
                        128,
                        hx - sz * 0.5,
                        hy - sz * 0.5,
                        sz,
                        sz,
                        false,
                        1.0 - progress * 0.35,
                        ang,
                    );
                }
            }
        }
        "bloodFlash" => {
            let ex = effect.x as f32;
            let ey = (effect.y - depth_lift(effect.z)) as f32;
            let age = 1.0 - alpha;
            let fa = alpha * (1.0 - age * 0.45);
            let reach = 12.0 + age * 36.0;
            for spoke in 0..14 {
                let ang = (spoke as f32 / 14.0) * std::f32::consts::TAU + 0.35;
                c.draw_line(
                    ex + ang.cos() * reach * 0.35,
                    ey + ang.sin() * reach * 0.35,
                    ex + ang.cos() * reach,
                    ey + ang.sin() * reach,
                    Rgba::new(222, 252, 255, 160).with_alpha(fa),
                    2.0,
                );
            }
            c.fill_ellipse(
                ex,
                ey,
                13.0,
                13.0,
                Rgba::new(255, 255, 255, 235).with_alpha(fa),
            );
        }
        "bloodHeal" => {
            let ex = effect.x as f32;
            let ey = (effect.y - depth_lift(effect.z)) as f32;
            let age = 1.0 - alpha;
            let opened = (age - 0.25) / 0.75;
            if opened > 0.0 {
                let radius = 34.0f32;
                let sphere = radius * (0.62 + 0.38 * (opened / 0.35).min(1.0));
                let sa = ((1.0 - opened) * 2.6).clamp(0.0, 1.0);
                c.fill_ellipse(
                    ex,
                    ey,
                    sphere,
                    sphere,
                    Rgba::new(150, 240, 180, 105).with_alpha(sa),
                );
                c.stroke_ellipse(
                    ex,
                    ey,
                    sphere,
                    sphere,
                    Rgba::new(214, 255, 224, 175).with_alpha(sa),
                    2.0,
                );
            }
            for mote in 0..3i32 {
                let own = ((age - 0.55) / 0.45).clamp(0.0, 1.0);
                if own <= 0.0 {
                    continue;
                }
                let ang = -std::f32::consts::FRAC_PI_2 + (mote - 1) as f32 * 0.75;
                let travel = 42.0 * own;
                let mx = ex + ang.cos() * travel * 0.7 + (mote - 1) as f32 * 11.0;
                let my = ey + ang.sin() * travel;
                c.fill_ellipse(
                    mx,
                    my,
                    4.5,
                    4.5,
                    Rgba::new(205, 255, 218, 200).with_alpha(1.0 - own),
                );
            }
        }
        "bomb_piece" => {
            if let Some(sh) = sprites.get("goblinBombPieces") {
                let sc = NATIVE_SCALE as f32;
                let sz = 40.0 * sc;
                let ex = effect.x as f32;
                let ey = (effect.y - depth_lift(effect.z)) as f32;
                c.draw_image(
                    sh,
                    ((effect.variant % 4) as u32) * 40,
                    0,
                    40,
                    40,
                    ex - sz * 0.5,
                    ey - sz * 0.5,
                    sz,
                    sz,
                    false,
                    alpha,
                    effect.angle as f32,
                );
            }
        }
        "stone_debris" => {
            if let Some(sh) = sprites.get("goblinStoneDebris") {
                let sc = NATIVE_SCALE as f32;
                let sz = 16.0 * sc;
                let ex = effect.x as f32;
                let ey = (effect.y - depth_lift(effect.z)) as f32;
                c.draw_image(
                    sh,
                    ((effect.variant % 2) as u32) * 16,
                    0,
                    16,
                    16,
                    ex - sz * 0.5,
                    ey - sz * 0.5,
                    sz,
                    sz,
                    false,
                    alpha,
                    0.0,
                );
            }
        }
        "pillar_debris" => {
            if let Some(sh) = sprites.get("pillarDebris") {
                let sc = NATIVE_SCALE as f32;
                let sz = 26.0 * sc;
                let ex = effect.x as f32;
                let ey = (effect.y - depth_lift(effect.z)) as f32;
                let age = (effect.max_life - effect.life).max(0.0);
                let ang = (effect.angle0
                    + f64::from(effect.spin_dir) * ((age / 1.4) % 1.0) * 6.248_279_094_696_045)
                    as f32;
                c.fill_ellipse(
                    ex,
                    ey + 4.0,
                    sz * 0.42,
                    sz * 0.28,
                    Rgba::new(186, 182, 168, (90.0 * alpha) as u8),
                );
                c.draw_image(
                    sh,
                    ((effect.variant % 4) as u32) * 48,
                    0,
                    48,
                    48,
                    ex - sz * 0.5,
                    ey - sz * 0.5,
                    sz,
                    sz,
                    false,
                    alpha,
                    ang,
                );
            }
        }
        "leaf_debris" => {
            let ex = effect.x as f32;
            let ey = (effect.y - depth_lift(effect.z)) as f32;
            let col = match effect.variant % 4 {
                0 => Rgba::new(78, 178, 62, (235.0 * alpha) as u8),
                1 => Rgba::new(112, 208, 78, (230.0 * alpha) as u8),
                2 => Rgba::new(56, 146, 52, (225.0 * alpha) as u8),
                _ => Rgba::new(236, 128, 168, (230.0 * alpha) as u8),
            };
            c.fill_ellipse(ex, ey, 5.5, 2.8, col);
        }
        "telegraph" => {
            let r = effect.radius.max(24.0) as f32;
            let is_bite = effect.text == "BITE";
            let stroke_col = if is_bite {
                Rgba::new(224, 58, 196, 255).with_alpha(0.85)
            } else {
                Rgba::new(255, 72, 72, 255).with_alpha(0.65)
            };
            c.stroke_ellipse(
                effect.x as f32,
                floor_y(effect.z),
                r,
                r * DEPTH_SCALE as f32,
                stroke_col,
                if is_bite { 2.8 } else { 2.0 },
            );
            if is_bite {
                c.fill_ellipse(
                    effect.x as f32,
                    floor_y(effect.z),
                    r * 0.72,
                    r * 0.72 * DEPTH_SCALE as f32,
                    Rgba::new(186, 36, 162, 62),
                );
                c.fill_text(
                    "扑咬预警",
                    effect.x as f32,
                    floor_y(effect.z) - 82.0,
                    11.5,
                    Rgba::new(255, 160, 236, 255),
                    TextAlign::Center,
                    Some(Rgba::new(24, 4, 28, 240)),
                );
            }
        }
        "heal" => {
            let x = effect.x as f32;
            let y = (effect.y - depth_lift(effect.z)) as f32 - (1.0 - alpha) * 16.0;
            c.fill_text(
                &effect.text,
                x,
                y,
                13.0,
                Rgba::new(110, 245, 140, 255).with_alpha(alpha),
                TextAlign::Center,
                Some(Rgba::new(0, 0, 0, 200).with_alpha(alpha)),
            );
        }
        "banner" => {
            let cx = (VIEW_LEFT + VIEW_WIDTH * 0.5) as f32 - camera_x(state);
            c.fill_text(
                &effect.text,
                cx,
                150.0,
                22.0,
                Rgba::new(255, 225, 130, 255).with_alpha(alpha),
                TextAlign::Center,
                Some(Rgba::new(0, 0, 0, 220).with_alpha(alpha)),
            );
        }
        "bomb_flash" => {
            let ex = effect.x as f32;
            let ey = (effect.y - depth_lift(effect.z)) as f32;
            if let Some(sh) = sprites.get("goblinBombFlash") {
                let sc = NATIVE_SCALE as f32;
                let max_l = if effect.max_life > 0.0 {
                    effect.max_life
                } else {
                    0.2
                };
                let age = (max_l - effect.life).max(0.0);
                let t = (age / 0.1).min(1.0) as f32;
                let rate = 0.5 + 1.5 * t;
                let fa = (1.0 - age / max_l).max(0.0) as f32;
                let sz = 103.0 * rate * sc;
                c.draw_image_additive(
                    sh,
                    0,
                    0,
                    103,
                    103,
                    ex - 50.0 * rate * sc,
                    ey - 50.0 * rate * sc,
                    sz,
                    sz,
                    false,
                    fa,
                    0.0,
                );
            } else {
                c.fill_ellipse(
                    ex,
                    ey,
                    38.0 * (1.2 - alpha * 0.5),
                    28.0 * (1.2 - alpha * 0.5),
                    Rgba::new(255, 220, 140, 255).with_alpha(alpha),
                );
            }
        }
        "bossburst" => {
            // 1:1 DNF Lugaru Boss death VFX (matching reference screenshot):
            // 1) Glowing blue-white ground ring under boss
            // 2) Bright white-red diagonal light beams shooting across the screen
            // 3) Client `shootingstarglow.img` + `darkfireexp.img` purple-white core burst
            const BURST_FRAMES: [[u32; 4]; 7] = [
                [881, 0, 32, 29],
                [913, 0, 32, 33],
                [945, 0, 35, 40],
                [980, 0, 44, 72],
                [0, 212, 46, 66],
                [46, 212, 48, 44],
                [94, 212, 25, 23],
            ];
            const GLOW_FRAMES: [[u32; 4]; 3] =
                [[119, 212, 104, 93], [223, 212, 98, 93], [321, 212, 97, 90]];
            let ex = effect.x as f32;
            let foot_y = (effect.y - depth_lift(effect.z)) as f32;
            let ey = foot_y - 36.0;
            let p = (1.0 - alpha).clamp(0.0, 0.999);

            // 1. Glowing blue-white ground ring under boss feet
            let ring_r = 44.0 + p * 34.0;
            c.fill_ellipse(
                ex,
                foot_y - 4.0,
                ring_r,
                ring_r * 0.42,
                Rgba::new(72, 148, 255, (145.0 * alpha) as u8),
            );
            c.stroke_ellipse(
                ex,
                foot_y - 4.0,
                ring_r * 0.92,
                ring_r * 0.38,
                Rgba::new(220, 245, 255, (235.0 * alpha) as u8),
                3.5,
            );

            // 2. Diagonal white-red light beams shooting out across the screen
            let beam_angles: [f32; 7] = [-2.55, -2.05, -1.78, -0.45, 0.35, 2.48, 3.02];
            for (i, &ang) in beam_angles.iter().enumerate() {
                let speed = 320.0 + (i % 3) as f32 * 95.0;
                let dist = 30.0 + p * speed;
                let len = 140.0 + (i % 2) as f32 * 70.0;
                let x0 = ex + ang.cos() * dist;
                let y0 = ey + ang.sin() * dist;
                let x1 = x0 + ang.cos() * len;
                let y1 = y0 + ang.sin() * len;
                c.draw_line(
                    x0,
                    y0,
                    x1,
                    y1,
                    Rgba::new(255, 78, 56, (195.0 * alpha) as u8),
                    8.0,
                );
                c.draw_line(
                    x0,
                    y0,
                    x1,
                    y1,
                    Rgba::new(255, 248, 244, (245.0 * alpha) as u8),
                    3.2,
                );
            }

            // 3. Client `shootingstarglow.img` + `darkfireexp.img` core flash
            if let Some(sv) = sprites.get("statusVfx") {
                let g_idx = ((p * 9.0) as usize) % GLOW_FRAMES.len();
                let [gx, gy, gw, gh] = GLOW_FRAMES[g_idx];
                let gsc = 1.45 + p * 0.5;
                c.draw_image_additive(
                    sv,
                    gx,
                    gy,
                    gw,
                    gh,
                    ex - gw as f32 * gsc * 0.5,
                    ey - gh as f32 * gsc * 0.5,
                    gw as f32 * gsc,
                    gh as f32 * gsc,
                    false,
                    alpha,
                    0.0,
                );
                let idx = ((p * BURST_FRAMES.len() as f32) as usize).min(BURST_FRAMES.len() - 1);
                let [sx, sy, sw, sh] = BURST_FRAMES[idx];
                let sc = 2.6f32;
                let dw = sw as f32 * sc;
                let dh = sh as f32 * sc;
                c.draw_image(
                    sv,
                    sx,
                    sy,
                    sw,
                    sh,
                    ex - dw * 0.5,
                    ey - dh * 0.5,
                    dw,
                    dh,
                    false,
                    (alpha * 1.15).min(1.0),
                    0.0,
                );
                c.draw_image_additive(
                    sv,
                    sx,
                    sy,
                    sw,
                    sh,
                    ex - dw * 0.5,
                    ey - dh * 0.5,
                    dw,
                    dh,
                    false,
                    alpha * 0.9,
                    0.0,
                );
            }
        }
        "deathburst" => {
            let t = (effect.max_life - effect.life).max(0.0);
            let is_tau_boss = effect.enemy_type == "boss";
            let chunk_prefix = match effect.enemy_type.as_str() {
                "boss" | "deepBoss" | "lugaruBoss" | "kinolBoss" | "penrilBoss" => "boss",
                "brute" | "tauVanguard" => "brute",
                "caster" | "burningThrower" => "caster",
                "coward" => "coward",
                "elite" | "throwerElite" | "deepElite" => "elite",
                _ => "grunt",
            };
            let is_boss = chunk_prefix == "boss";
            let count = if is_boss { 12usize } else { 9usize };
            let gravity = if is_boss { 560.0 } else { 680.0 };
            let gib_row = monster_gib_row(&effect.enemy_type);
            let sheet_key = if state.stage_id == "mirkwooddeep" {
                "forestDeep"
            } else {
                "forest"
            };
            let body = effect.height * 0.45;
            let base_y = floor_y(effect.z);
            let boss_frames: [[u32; 4]; 5] = [
                [0, 0, 29, 29],
                [30, 0, 11, 12],
                [42, 0, 16, 15],
                [59, 0, 22, 21],
                [82, 0, 6, 7],
            ];

            // Compact dark-red blood splatter droplets that land and settle quickly on the grass
            let blood_count = if is_boss { 7usize } else { 5usize };
            for b_idx in 0..blood_count {
                let b_angle = scatter_hash(effect.seed ^ 0x51a7, b_idx * 5) * std::f64::consts::TAU;
                let b_speed = 55.0 + scatter_hash(effect.seed ^ 0x51a7, b_idx * 5 + 1) * 95.0;
                let b_vx = b_angle.cos() * b_speed;
                let b_vy = 55.0 + scatter_hash(effect.seed ^ 0x51a7, b_idx * 5 + 2) * 85.0;
                let (b_dx, b_h, _) = gib_bounce_state(t, body * 0.8, b_vx, b_vy, 820.0);
                let bx = (effect.x + b_dx) as f32;
                let by = base_y - b_h as f32;
                let rx = 2.0 + scatter_hash(effect.seed ^ 0x51a7, b_idx * 5 + 3) as f32 * 2.2;
                let ry = if b_h <= 0.5 { rx * 0.55 } else { rx * 0.85 };
                c.fill_ellipse(
                    bx,
                    by,
                    rx,
                    ry,
                    Rgba::new(138, 18, 22, 215).with_alpha(alpha),
                );
                c.fill_ellipse(
                    bx - 0.5,
                    by - 0.4,
                    rx * 0.45,
                    ry * 0.45,
                    Rgba::new(196, 36, 38, 190).with_alpha(alpha),
                );
            }

            for idx in 0..count {
                let angle = scatter_hash(effect.seed, idx * 6) * std::f64::consts::TAU;
                let speed = if is_boss {
                    75.0 + scatter_hash(effect.seed, idx * 6 + 1) * 130.0
                } else {
                    80.0 + scatter_hash(effect.seed, idx * 6 + 1) * 115.0
                };
                let vx = angle.cos() * speed;
                let vy = if is_boss {
                    55.0 + scatter_hash(effect.seed, idx * 6 + 4) * 125.0
                } else {
                    75.0 + scatter_hash(effect.seed, idx * 6 + 4) * 105.0
                };
                let spin = (scatter_hash(effect.seed, idx * 6 + 3) - 0.5) * 10.0;
                let mut x0 = effect.x;
                let mut h0 = body;
                if is_boss {
                    x0 += (scatter_hash(effect.seed, idx * 6 + 5) - 0.5) * effect.height * 0.7;
                    h0 = (body
                        + (scatter_hash(effect.seed, idx * 6 + 7) - 0.5) * effect.height * 0.45)
                        .max(0.0);
                }
                let (dx, h, rot_t) = gib_bounce_state(t, h0, vx, vy, gravity);
                let px = (x0 + dx) as f32;
                let py = base_y - h as f32;
                let rot = (spin * rot_t) as f32;

                // Subtle ground shadow directly beneath each chunk
                let shadow_scale = (1.0 - (h as f32 / 90.0)).clamp(0.45, 1.0);
                c.fill_ellipse(
                    px,
                    base_y + 1.0,
                    6.5 * shadow_scale,
                    2.4 * shadow_scale,
                    Rgba::new(0, 0, 0, 95).with_alpha(alpha),
                );

                if is_tau_boss {
                    if let Some(bd) = sprites.get("bossdeath") {
                        let [sx, sy, sw, sh] = boss_frames[idx % boss_frames.len()];
                        if sx + sw <= bd.width() && sy + sh <= bd.height() {
                            c.draw_image(
                                bd,
                                sx,
                                sy,
                                sw,
                                sh,
                                px - sw as f32 * 0.5,
                                py - sh as f32 * 0.5,
                                sw as f32,
                                sh as f32,
                                false,
                                alpha,
                                rot,
                            );
                        }
                    }
                } else if let Some(gibs) = sprites.get("monsterGibs") {
                    const GIB_CELL: u32 = 36;
                    let max_row = (gibs.height() / GIB_CELL).saturating_sub(1);
                    let row = gib_row.min(max_row);
                    let col = (idx % 4) as u32;
                    let size_jitter = 0.62 + scatter_hash(effect.seed, idx * 6 + 2) as f32 * 0.24;
                    let draw_sz = GIB_CELL as f32
                        * if is_boss {
                            size_jitter * 1.25
                        } else {
                            size_jitter
                        };
                    c.draw_image(
                        gibs,
                        col * GIB_CELL,
                        row * GIB_CELL,
                        GIB_CELL,
                        GIB_CELL,
                        px - draw_sz * 0.5,
                        py - draw_sz * 0.5,
                        draw_sz,
                        draw_sz,
                        false,
                        alpha,
                        rot,
                    );
                } else if let Some(sh) = sprites.get(sheet_key) {
                    let piece = format!("chunk_{}{}", chunk_prefix, idx % 3);
                    if let Some([sx, sy, sw, sh_h]) = rect_at(&["SCENE", "pieces", &piece]) {
                        c.draw_image(
                            sh,
                            sx,
                            sy,
                            sw,
                            sh_h,
                            px - sw as f32 * 0.4,
                            py - sh_h as f32 * 0.4,
                            sw as f32 * 0.8,
                            sh_h as f32 * 0.8,
                            false,
                            alpha,
                            rot,
                        );
                    }
                }
            }
            // Rising glowing soul orb for boss deaths (native `shootingstarglow.img` from statusVfx)
            if is_boss {
                const ORB_FRAMES: [[u32; 4]; 3] =
                    [[119, 212, 104, 93], [223, 212, 98, 93], [321, 212, 97, 90]];
                let orb_progress = (t / effect.max_life.max(0.01)).clamp(0.0, 1.0) as f32;
                let orb_x = effect.x as f32 + ((t * 5.0).sin() as f32) * 5.0;
                let orb_y = base_y - (body as f32) - orb_progress * 88.0;
                let orb_alpha = (1.0 - orb_progress * 0.65).clamp(0.2, 0.95);
                if let Some(sv) = sprites.get("statusVfx") {
                    let [gx, gy, gw, gh] = ORB_FRAMES[((t * 10.0) as usize) % ORB_FRAMES.len()];
                    let gsc = 0.85 + orb_progress * 0.25;
                    c.draw_image_additive(
                        sv,
                        gx,
                        gy,
                        gw,
                        gh,
                        orb_x - gw as f32 * gsc * 0.5,
                        orb_y - gh as f32 * gsc * 0.5,
                        gw as f32 * gsc,
                        gh as f32 * gsc,
                        false,
                        orb_alpha,
                        0.0,
                    );
                } else {
                    c.fill_ellipse(
                        orb_x,
                        orb_y,
                        18.0,
                        18.0,
                        Rgba::new(150, 224, 255, (210.0 * orb_alpha) as u8),
                    );
                }
            }
        }
        "bossrays" => {
            let h = if effect.height > 0.0 {
                effect.height as f32
            } else {
                168.0
            };
            let ox = (if effect.source_x != 0.0 {
                effect.source_x
            } else {
                effect.x
            }) as f32;
            let sz = if effect.source_z != 0.0 {
                effect.source_z
            } else {
                effect.z
            };
            let oy = floor_y(sz) - (SLAYER_HEIGHT as f32) * 0.55;
            let angles = [
                -2.65f32, -2.25, -1.85, -1.45, -1.05, 1.05, 1.45, 1.85, 2.25, 2.65,
            ];
            for (idx, base_a) in angles.iter().enumerate() {
                let angle = base_a + (scatter_hash(effect.seed, idx) as f32 - 0.5) * 0.24;
                let length = h * (2.4 + scatter_hash(effect.seed, idx + 40) as f32 * 1.9);
                let dx = angle.cos();
                let dy = angle.sin();
                c.draw_line(
                    ox + dx * length * 0.04,
                    oy + dy * length * 0.04,
                    ox + dx * length,
                    oy + dy * length,
                    Rgba::new(255, 70, 90, 255).with_alpha(0.40 * alpha),
                    (h * 0.04).max(1.5),
                );
            }
        }
        "bossbeam" => {
            let rw = room_width(state) as f32;
            let h = if effect.height > 0.0 {
                effect.height as f32
            } else {
                28.0
            };
            let base_y = floor_y(effect.z) - h * 0.55;
            let count = 5usize;
            for i in 0..count {
                let offset = (i as f32 - (count as f32 - 1.0) * 0.5) * 11.0;
                let y = base_y + offset;
                let lean = if i % 2 == 0 { 10.0 } else { -10.0 };
                c.draw_line(
                    0.0,
                    y,
                    rw,
                    y + lean,
                    Rgba::new(255, 140, 185, 255).with_alpha(0.75 * alpha),
                    3.0,
                );
            }
        }
        _ => {}
    }
}

/// Dedicated town walk animation row in `slayer-reference.png` (client frames 180–187, 8 frames).
pub const TOWN_WALK_ROW: u32 = 12;

pub use core_rs::town::{
    step_town_motion, town_interact_action, town_npcs_for_zone, TownCutscene, TownMotion,
    TownNpcAction, TownNpcPlacement, TownStepEvent, TownZone, ALLEY_NORTH_ARCH_X,
    ALLEY_SOUTH_ARCH_X, ALLEY_WIDTH, GRAN_FLORIS_ENTRANCE_WIDTH, PLAZA_ARENA_DOOR_X,
    PLAZA_NORTH_ARCH_X, PLAZA_PUB_DOOR_X, PLAZA_SERIA_ARCH_X, PLAZA_SOUTH_ARCH_X, PLAZA_WIDTH,
    SERIA_DOOR_X, SERIA_ROOM_WIDTH, SOUTH_PLAZA_NORTH_ARCH_X, SOUTH_PLAZA_WIDTH,
    TOWN_CAMERA_EASE_K, TOWN_CAMERA_HALF_WINDOW, TOWN_CUTSCENE_DUR, TOWN_DEPTH_SPEED_RATIO,
    TOWN_GATE_X, TOWN_MAX_X, TOWN_MAX_Z, TOWN_MIN_X, TOWN_MIN_Z, TOWN_TITLE_DUR, TOWN_WALK_SPEED,
    TOWN_WIDTH, TOWN_ZONE_FADE_DUR, WEST_COAST_NORTH_ARCH_X, WEST_COAST_NORTH_SOUTH_ARCH_X,
    WEST_COAST_NORTH_WIDTH, WEST_COAST_SERIA_ARCH_X, WEST_COAST_WIDTH,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NpcAtlas {
    Npc,
    SeriaRoom,
    SunderlandNpcs,
    HendonMyreNpcs,
    GranFlorisEntrance,
}

struct NpcVisual {
    atlas: NpcAtlas,
    frames: &'static [[u32; 4]],
    scale: f32,
    overhead_paw_icon: bool,
}

const GSD_FRAMES: [[u32; 4]; 4] = [
    [960, 0, 75, 96],
    [1035, 0, 75, 96],
    [1110, 0, 75, 96],
    [1185, 0, 75, 96],
];
const KANNA_FRAMES: [[u32; 4]; 8] = [
    [1260, 0, 39, 106],
    [1299, 0, 39, 106],
    [1338, 0, 39, 106],
    [1377, 0, 39, 106],
    [1416, 0, 39, 106],
    [1455, 0, 39, 106],
    [1494, 0, 39, 106],
    [1533, 0, 39, 106],
];
const SINDA_FRAMES: [[u32; 4]; 6] = [
    [1133, 222, 86, 97],
    [1219, 222, 86, 97],
    [1305, 222, 86, 97],
    [1391, 222, 86, 97],
    [1477, 222, 86, 97],
    [0, 319, 86, 97],
];

// Authentic sprites in `assets/seriaroom.png` (baked by `assets/import_dnf_seriaroom.py`)
const SR_GATEBACK: [u32; 4] = [0, 0, 954, 560];
const SR_STORAGE: [u32; 4] = [0, 560, 92, 67];
const SR_POSTBOX: [u32; 4] = [92, 560, 94, 83];
const SR_GATEPILLAR: [u32; 4] = [186, 560, 239, 101];
const FIREPOT_FRAMES: [[u32; 4]; 4] = [
    [425, 560, 41, 122],
    [466, 560, 41, 122],
    [507, 560, 41, 122],
    [548, 560, 41, 122],
];
const ORAN_FRAMES: [[u32; 4]; 8] = [
    [589, 560, 40, 91],
    [629, 560, 40, 91],
    [669, 560, 40, 91],
    [709, 560, 40, 91],
    [749, 560, 40, 90],
    [789, 560, 40, 87],
    [829, 560, 40, 87],
    [869, 560, 40, 90],
];
const FENGZHEN_FRAMES: [[u32; 4]; 4] = [
    [909, 560, 62, 129],
    [0, 689, 67, 129],
    [67, 689, 65, 129],
    [132, 689, 65, 129],
];
const SERIA_REAL_FRAMES: [[u32; 4]; 6] = [
    [197, 689, 56, 111],
    [253, 689, 56, 110],
    [309, 689, 55, 109],
    [364, 689, 55, 108],
    [419, 689, 55, 109],
    [474, 689, 56, 110],
];
const ORAN_SMALLBEAR_FRAMES: [[u32; 4]; 4] = [
    [530, 689, 79, 56],
    [609, 689, 79, 56],
    [688, 689, 79, 56],
    [609, 689, 79, 56],
];
const ORAN_BIGRABBIT_FRAMES: [[u32; 4]; 4] = [
    [767, 689, 67, 77],
    [834, 689, 67, 77],
    [901, 689, 67, 77],
    [834, 689, 67, 77],
];

// Gran Floris Entrance (`assets/granfloris_entrance.png`, baked by `assets/import_dnf_granfloris_entrance.py`)
const GF_BRIDGE_TILES: [[u32; 4]; 4] = [
    [0, 0, 224, 560],
    [224, 0, 224, 507],
    [448, 0, 224, 306],
    [672, 0, 224, 306],
];
const GF_BRIDGE_Y_OFFSETS: [f32; 4] = [0.0, 53.0, 254.0, 254.0];
const GF_BRWALL_0: [u32; 4] = [0, 560, 147, 73];
const GF_BRWALL_1: [u32; 4] = [147, 560, 224, 81];
const GF_WOOWAGON_FRAMES: [[u32; 4]; 11] = [
    [371, 560, 337, 175],
    [0, 735, 337, 175],
    [337, 735, 337, 175],
    [674, 735, 337, 175],
    [0, 910, 337, 175],
    [337, 910, 337, 175],
    [674, 910, 337, 175],
    [0, 1085, 337, 175],
    [337, 1085, 337, 175],
    [674, 1085, 337, 175],
    [0, 1260, 337, 175],
];
const WOO_FRAMES: [[u32; 4]; 8] = [
    [337, 1260, 48, 127],
    [385, 1260, 48, 127],
    [433, 1260, 48, 127],
    [481, 1260, 48, 127],
    [529, 1260, 48, 127],
    [577, 1260, 48, 127],
    [625, 1260, 48, 127],
    [673, 1260, 48, 127],
];
const STORAGE_FRAMES: [[u32; 4]; 1] = [SR_STORAGE];
const SHARAN_FRAMES: [[u32; 4]; 4] = [
    [0, 128, 96, 128],
    [96, 128, 96, 128],
    [192, 128, 96, 128],
    [288, 128, 96, 128],
];

const POSTBOX_FRAMES: [[u32; 4]; 1] = [SR_POSTBOX];

// Classic Hendon Myre & West Coast NPCs in `assets/hendonmyre-npcs.png`
// (baked from `ImagePacks2_70/sprite_map_npc.NPK` by `assets/import_dnf_hendonmyre_npcs.py`).
const SHYLOCK_FRAMES: [[u32; 4]; 6] = [
    [0, 0, 52, 78],
    [52, 0, 52, 78],
    [104, 0, 52, 78],
    [156, 0, 52, 78],
    [208, 0, 52, 78],
    [260, 0, 52, 78],
];
const BIRKEN_FRAMES: [[u32; 4]; 4] = [
    [312, 0, 59, 149],
    [371, 0, 59, 149],
    [430, 0, 59, 149],
    [489, 0, 59, 149],
];
const SHUSIA_FRAMES: [[u32; 4]; 6] = [
    [548, 0, 48, 135],
    [596, 0, 48, 135],
    [644, 0, 48, 135],
    [692, 0, 48, 135],
    [740, 0, 48, 135],
    [788, 0, 48, 135],
];
const NORTON_FRAMES: [[u32; 4]; 4] = [
    [836, 0, 44, 96],
    [880, 0, 44, 96],
    [924, 0, 44, 96],
    [968, 0, 44, 96],
];
const KIRI_FRAMES: [[u32; 4]; 4] = [
    [0, 149, 43, 141],
    [43, 149, 43, 141],
    [86, 149, 43, 141],
    [129, 149, 43, 141],
];
const GRANDIS_FRAMES: [[u32; 4]; 4] = [
    [172, 149, 84, 117],
    [256, 149, 84, 117],
    [340, 149, 84, 117],
    [424, 149, 84, 117],
];
const ALBERT_FRAMES: [[u32; 4]; 4] = [
    [508, 149, 38, 117],
    [546, 149, 38, 117],
    [584, 149, 38, 117],
    [622, 149, 38, 117],
];
const LORIAN_FRAMES: [[u32; 4]; 6] = [
    [660, 149, 77, 106],
    [737, 149, 77, 106],
    [814, 149, 77, 106],
    [891, 149, 77, 106],
    [0, 290, 77, 106],
    [77, 290, 77, 106],
];
const KAGON_FRAMES: [[u32; 4]; 4] = [
    [154, 290, 60, 133],
    [214, 290, 60, 133],
    [274, 290, 60, 133],
    [334, 290, 60, 133],
];
const ROGER_FRAMES: [[u32; 4]; 4] = [
    [394, 290, 51, 158],
    [445, 290, 51, 158],
    [496, 290, 51, 158],
    [547, 290, 51, 158],
];
const DAPHNE_FRAMES: [[u32; 4]; 4] = [
    [598, 290, 31, 114],
    [629, 290, 31, 114],
    [660, 290, 31, 114],
    [691, 290, 31, 114],
];
const WOODPOT_FRAMES: [[u32; 4]; 4] = [
    [722, 290, 41, 121],
    [763, 290, 41, 121],
    [804, 290, 41, 121],
    [845, 290, 41, 121],
];
const IRIS_FRAMES: [[u32; 4]; 5] = [
    [886, 290, 73, 115],
    [0, 448, 73, 115],
    [73, 448, 73, 115],
    [146, 448, 73, 115],
    [219, 448, 73, 115],
];
const WATERPOT_FRAMES: [[u32; 4]; 4] = [
    [292, 448, 41, 122],
    [333, 448, 41, 122],
    [374, 448, 41, 122],
    [415, 448, 41, 122],
];
const ROBATO_FRAMES: [[u32; 4]; 6] = [
    [456, 448, 74, 120],
    [530, 448, 74, 120],
    [604, 448, 74, 120],
    [678, 448, 74, 120],
    [752, 448, 74, 120],
    [826, 448, 74, 120],
];
const AISHA_FRAMES: [[u32; 4]; 6] = [
    [900, 448, 40, 124],
    [940, 448, 40, 124],
    [980, 448, 40, 124],
    [0, 572, 40, 124],
    [40, 572, 40, 124],
    [80, 572, 40, 124],
];
const BEAD_FRAMES: [[u32; 4]; 5] = [
    [120, 572, 105, 181],
    [225, 572, 105, 181],
    [330, 572, 105, 181],
    [435, 572, 105, 181],
    [540, 572, 105, 181],
];

fn npc_visual(id: &str) -> NpcVisual {
    match id {
        "storage" => NpcVisual {
            atlas: NpcAtlas::SeriaRoom,
            frames: &STORAGE_FRAMES,
            scale: 1.0,
            overhead_paw_icon: false,
        },
        "mailbox" => NpcVisual {
            atlas: NpcAtlas::SeriaRoom,
            frames: &POSTBOX_FRAMES,
            scale: 1.0,
            overhead_paw_icon: false,
        },
        "seria" => NpcVisual {
            atlas: NpcAtlas::SeriaRoom,
            frames: &SERIA_REAL_FRAMES,
            scale: 1.08,
            overhead_paw_icon: false,
        },
        "oran" => NpcVisual {
            atlas: NpcAtlas::SeriaRoom,
            frames: &ORAN_FRAMES,
            scale: 1.05,
            overhead_paw_icon: false,
        },
        "woo" => NpcVisual {
            atlas: NpcAtlas::GranFlorisEntrance,
            frames: &WOO_FRAMES,
            scale: 1.0,
            overhead_paw_icon: false,
        },
        "sinda" => NpcVisual {
            atlas: NpcAtlas::Npc,
            frames: &SINDA_FRAMES,
            scale: 0.98,
            overhead_paw_icon: false,
        },
        "gsd" => NpcVisual {
            atlas: NpcAtlas::Npc,
            frames: &GSD_FRAMES,
            scale: 1.02,
            overhead_paw_icon: false,
        },
        "firepot" => NpcVisual {
            atlas: NpcAtlas::SeriaRoom,
            frames: &FIREPOT_FRAMES,
            scale: 1.05,
            overhead_paw_icon: false,
        },
        "kanna" => NpcVisual {
            atlas: NpcAtlas::Npc,
            frames: &KANNA_FRAMES,
            scale: 0.98,
            overhead_paw_icon: false,
        },
        "fengzhen" => NpcVisual {
            atlas: NpcAtlas::SeriaRoom,
            frames: &FENGZHEN_FRAMES,
            scale: 1.02,
            overhead_paw_icon: false,
        },
        "sharan" => NpcVisual {
            atlas: NpcAtlas::SunderlandNpcs,
            frames: &SHARAN_FRAMES,
            scale: 1.0,
            overhead_paw_icon: false,
        },
        "shylock" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &SHYLOCK_FRAMES,
            scale: 1.02,
            overhead_paw_icon: false,
        },
        "birken" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &BIRKEN_FRAMES,
            scale: 0.88,
            overhead_paw_icon: false,
        },
        "shusia" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &SHUSIA_FRAMES,
            scale: 0.92,
            overhead_paw_icon: false,
        },
        "norton" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &NORTON_FRAMES,
            scale: 1.04,
            overhead_paw_icon: false,
        },
        "kiri" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &KIRI_FRAMES,
            scale: 0.90,
            overhead_paw_icon: false,
        },
        "grandis" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &GRANDIS_FRAMES,
            scale: 1.00,
            overhead_paw_icon: false,
        },
        "albert" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &ALBERT_FRAMES,
            scale: 1.00,
            overhead_paw_icon: false,
        },
        "lorian" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &LORIAN_FRAMES,
            scale: 1.00,
            overhead_paw_icon: false,
        },
        "kagon" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &KAGON_FRAMES,
            scale: 0.94,
            overhead_paw_icon: false,
        },
        "roger" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &ROGER_FRAMES,
            scale: 0.84,
            overhead_paw_icon: false,
        },
        "daphne" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &DAPHNE_FRAMES,
            scale: 1.00,
            overhead_paw_icon: false,
        },
        "waterpot" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &WATERPOT_FRAMES,
            scale: 1.05,
            overhead_paw_icon: false,
        },
        "iris" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &IRIS_FRAMES,
            scale: 1.00,
            overhead_paw_icon: false,
        },
        "woodpot" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &WOODPOT_FRAMES,
            scale: 1.05,
            overhead_paw_icon: false,
        },
        "robato" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &ROBATO_FRAMES,
            scale: 0.96,
            overhead_paw_icon: false,
        },
        "aisha" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &AISHA_FRAMES,
            scale: 0.98,
            overhead_paw_icon: false,
        },
        "bead" => NpcVisual {
            atlas: NpcAtlas::HendonMyreNpcs,
            frames: &BEAD_FRAMES,
            scale: 0.92,
            overhead_paw_icon: false,
        },
        _ => NpcVisual {
            atlas: NpcAtlas::SeriaRoom,
            frames: &SERIA_REAL_FRAMES,
            scale: 1.0,
            overhead_paw_icon: false,
        },
    }
}

pub struct TownView<'a> {
    pub zone: TownZone,
    pub player_x: f64,
    pub player_z: f64,
    pub facing: i32,
    pub camera_x: f64,
    pub time: f64,
    pub moving: bool,
    pub walk: f64,
    pub player_level: u32,
    pub player_name: &'a str,
    pub zone_fade_alpha: f32,
    pub active_cutscene: Option<TownCutscene>,
    pub title_alpha: f32,
}

pub fn draw_town(
    c: &mut Canvas<'_>,
    player_x: f64,
    player_z: f64,
    facing: i32,
    sprites: &SpriteStore,
) {
    let view = TownView {
        zone: TownZone::Alley,
        player_x,
        player_z,
        facing,
        camera_x: (player_x - VIEW_WIDTH * 0.5).clamp(0.0, ALLEY_WIDTH - VIEW_WIDTH),
        time: 0.0,
        moving: false,
        walk: 0.0,
        player_level: 3,
        player_name: "阿努纳奇",
        zone_fade_alpha: 0.0,
        active_cutscene: None,
        title_alpha: 0.0,
    };
    draw_town_view(c, &view, sprites);
}

// Rects in `assets/hendonmyre.png` (generated by `assets/import_dnf_hendonmyre.py`).
const HM_FAR: [u32; 4] = [0, 0, 640, 242];
const HM_MID: [u32; 4] = [640, 0, 895, 258];
const HM_WALL: [u32; 4] = [1535, 0, 224, 134];
const HM_TILE: [u32; 4] = [1759, 0, 224, 138];
const HM_TILEEX: [u32; 4] = [0, 258, 224, 120];
const HM_BRTILE01: [u32; 4] = [672, 258, 224, 274];
const HM_EAST_ARCH: [u32; 4] = [0, 564, 224, 245];
const HM_PORTAL_ARCH: [u32; 4] = [224, 564, 137, 139];
const HM_ARCH_RUNES: [u32; 4] = [361, 564, 97, 43];
const HM_BANNER: [u32; 4] = [458, 564, 164, 281];
const HM_TREE_TALL: [u32; 4] = [622, 564, 132, 286];
const HM_KANNA_HOUSE: [u32; 4] = [1025, 564, 470, 372];
const HM_SINDA_HOUSE: [u32; 4] = [1495, 564, 435, 367];
const HM_ALBERT_HOUSE: [u32; 4] = [0, 936, 401, 275];
const HM_BLUE_WINDOW_HOUSE: [u32; 4] = [401, 936, 295, 237];
const HM_KIRI_HOUSE: [u32; 4] = [696, 936, 395, 346];
const HM_GSD_WALL: [u32; 4] = [1091, 936, 416, 312];
const HM_ROTHON_HOUSE: [u32; 4] = [1507, 936, 387, 282];
const HM_BASILICA: [u32; 4] = [0, 1282, 673, 407];
const HM_CITY_HALL1: [u32; 4] = [673, 1282, 640, 433];
const HM_CITY_HALL2: [u32; 4] = [1313, 1282, 351, 433];
const HM_BOARD: [u32; 4] = [1664, 1282, 149, 166];
const HM_SERIA_HOUSE: [u32; 4] = [0, 1715, 456, 471];
const HM_SIGN_WEST: [u32; 4] = [456, 1715, 141, 179];
const HM_SIGN_EAST: [u32; 4] = [597, 1715, 141, 233];

// Rects in `assets/westcoast.png` (generated by `assets/import_dnf_westcoast.py`).
const WC_CUTSCENE: [u32; 4] = [0, 0, 800, 600];
const WC_SIGN: [u32; 4] = [1450, 0, 141, 206];
const WC_MAGE_GUILD: [u32; 4] = [1450, 600, 356, 400];
const HM_CUTSCENE: [u32; 4] = [0, 1520, 800, 600];
const HM_PLAZA: [u32; 4] = [810, 1520, 628, 411];
const HM_PUB: [u32; 4] = [1450, 1520, 330, 260];
const HM_PUB_PORTAL_FRAMES: [[u32; 4]; 4] = [
    [1790, 1520, 77, 48],
    [580, 2380, 77, 48],
    [670, 2380, 77, 48],
    [760, 2380, 77, 48],
];
const WC_TITLE: [u32; 4] = [0, 2380, 269, 65];
const HM_TITLE: [u32; 4] = [280, 2380, 269, 71];
const HM_PLAZA_PEDESTAL: [u32; 4] = [1790, 1580, 79, 94];
const HM_GREEN_PILLAR: [u32; 4] = [1880, 1520, 164, 235];
const HM_PLAZA_FLOOR_L: [u32; 4] = [810, 1950, 628, 245];
const HM_PLAZA_FLOOR_R: [u32; 4] = [1450, 1950, 487, 255];
const WC_GOLDENCART: [u32; 4] = [0, 2140, 321, 164];
const WC_HORSEMANE_FRAMES: [[u32; 4]; 4] = [
    [330, 2140, 76, 65],
    [420, 2140, 76, 69],
    [510, 2140, 78, 70],
    [600, 2140, 79, 70],
];
const WC_OPEN_ARCH_BANNER: [u32; 4] = [1950, 1820, 224, 245];
const WC_STREET_LAMP: [u32; 4] = [2190, 1820, 72, 317];
const WC_TREE01: [u32; 4] = [1950, 2080, 136, 311];
const WC_SIGN_WEST: [u32; 4] = [2100, 2200, 141, 206];

fn draw_hm_piece(
    c: &mut Canvas<'_>,
    sh: &tiny_skia::Pixmap,
    rect: [u32; 4],
    dx: f32,
    dy: f32,
    scale: f32,
    alpha: f32,
) {
    c.draw_image(
        sh,
        rect[0],
        rect[1],
        rect[2],
        rect[3],
        dx,
        dy,
        rect[2] as f32 * scale,
        rect[3] as f32 * scale,
        false,
        alpha,
        0.0,
    );
}

fn draw_oran_paw_icon(c: &mut Canvas<'_>, cx: f32, cy: f32, time: f64) {
    let bob = (time * 3.2).sin() as f32 * 3.0;
    let y = cy + bob;
    // Authentic golden pet-shop paw icon above Oran (matches V1 @ 12s & 18s)
    c.fill_ellipse(cx, y, 13.0, 12.0, Rgba::new(255, 196, 48, 82));
    c.fill_ellipse(cx, y + 2.0, 9.5, 7.5, Rgba::new(242, 144, 24, 245));
    c.fill_ellipse(cx, y + 1.0, 7.2, 5.5, Rgba::new(255, 214, 72, 255));
    for &(ox, oy) in &[(-6.0, -5.0), (-2.0, -7.5), (2.5, -7.5), (6.5, -4.5)] {
        c.fill_ellipse(cx + ox, y + oy, 2.4, 3.6, Rgba::new(255, 198, 52, 250));
        c.stroke_ellipse(cx + ox, y + oy, 2.4, 3.6, Rgba::new(124, 58, 8, 220), 1.0);
    }
    c.stroke_ellipse(cx, y + 2.0, 9.5, 7.5, Rgba::new(128, 56, 10, 235), 1.3);
}

fn draw_hendonmyre_entry_title(c: &mut Canvas<'_>, alpha: f32) {
    let a = alpha.clamp(0.0, 1.0);
    if a <= 0.01 {
        return;
    }
    let cx = (ARENA_WIDTH * 0.5) as f32;
    let title_y = 296.0f32;
    let main_col = Rgba::new(252, 250, 242, (255.0 * a) as u8);
    let outline_col = Rgba::new(10, 8, 8, (250.0 * a) as u8);
    let sub_col = Rgba::new(242, 240, 232, (250.0 * a) as u8);

    // Dark horizontal divider bar under `赫顿玛尔` matching V1 @ 12s
    let bar_w = 248.0f32;
    c.fill_rect(
        cx - bar_w * 0.5,
        title_y + 7.0,
        bar_w,
        3.0,
        Rgba::new(14, 12, 10, (235.0 * a) as u8),
    );
    c.fill_rect(
        cx - bar_w * 0.4,
        title_y + 8.0,
        bar_w * 0.8,
        1.0,
        Rgba::new(218, 202, 168, (215.0 * a) as u8),
    );

    // Double-pass outline for crisp 60/70 DNF title legibility over bright tiles
    for &(ox, oy) in &[(-1.2, 0.0), (1.2, 0.0), (0.0, -1.2), (0.0, 1.2)] {
        c.fill_text(
            "赫顿玛尔",
            cx + ox,
            title_y + oy,
            34.0,
            outline_col,
            TextAlign::Center,
            None,
        );
    }
    c.fill_text(
        "赫顿玛尔",
        cx,
        title_y,
        34.0,
        main_col,
        TextAlign::Center,
        Some(outline_col),
    );
    c.fill_text(
        "HendonMyre",
        cx + 38.0,
        title_y + 25.0,
        14.0,
        sub_col,
        TextAlign::Center,
        Some(outline_col),
    );
}

pub fn draw_town_view(c: &mut Canvas<'_>, view: &TownView<'_>, sprites: &SpriteStore) {
    draw_town_view_with_weapon(c, view, "katana", sprites);
}

pub fn draw_town_view_with_weapon(
    c: &mut Canvas<'_>,
    view: &TownView<'_>,
    weapon_kind: &str,
    sprites: &SpriteStore,
) {
    draw_town_view_with_weapon_and_dwell(c, view, weapon_kind, None, sprites);
}

const TOWN_GROUND_Y: f32 = 425.0;
const SERIA_GROUND_Y: f32 = 442.0;

fn town_ground_y(zone: TownZone) -> f32 {
    if zone == TownZone::SeriaRoom {
        SERIA_GROUND_Y
    } else {
        TOWN_GROUND_Y
    }
}

pub fn draw_town_view_with_weapon_and_dwell(
    c: &mut Canvas<'_>,
    view: &TownView<'_>,
    weapon_kind: &str,
    door_dwell_dir: Option<&str>,
    sprites: &SpriteStore,
) {
    const ART_SCALE: f32 = 1.125;
    const MID_Y: f32 = 76.0;
    const WALL_Y: f32 = 216.0;
    const TILE_Y: f32 = WALL_Y + 134.0 * ART_SCALE; // 366.75: exact pixel match with HM_BRTILE01 sidewalk seam
    const PLAYER_SCALE: f32 = 1.577_381;
    const TILE_W: f32 = 224.0 * ART_SCALE; // 252.0 logical px
    const PLAZA_BRICK_START_X: f32 = TILE_W; // 252.0: HM_BRTILE01 covers 0..252, HM_WALL+HM_TILEEX cover 252..PLAZA_WIDTH

    c.clear(Rgba::new(5, 7, 12, 255));
    c.save();
    c.set_clip_rect(
        VIEW_LEFT as f32,
        0.0,
        VIEW_WIDTH as f32,
        ARENA_HEIGHT as f32,
    );
    c.translate(VIEW_LEFT as f32, 0.0);

    let cam = view.camera_x as f32;
    let vw = VIEW_WIDTH as f32;
    let rune_pulse = 0.65 + 0.35 * (view.time * 3.0).sin() as f32;
    let ground_y = town_ground_y(view.zone);

    match view.zone {
        TownZone::SeriaRoom => {
            if let Some(sr) = sprites.get("seriaroom") {
                // Authentic `gateback.img` centered to fill the 720x460 4:3 interior (matches V1 @ 6s)
                let bg_scale = 468.0 / SR_GATEBACK[3] as f32;
                let bg_w = SR_GATEBACK[2] as f32 * bg_scale;
                let bg_x = (vw - bg_w) * 0.5;
                c.draw_image(
                    sr,
                    SR_GATEBACK[0],
                    SR_GATEBACK[1],
                    SR_GATEBACK[2],
                    SR_GATEBACK[3],
                    bg_x,
                    0.0,
                    bg_w,
                    468.0,
                    false,
                    1.0,
                    0.0,
                );
            } else {
                c.fill_rect(0.0, 0.0, vw, 468.0, Rgba::new(52, 42, 88, 255));
            }
        }
        TownZone::Alley
        | TownZone::GranFlorisEntrance
        | TownZone::Plaza
        | TownZone::SouthPlaza
        | TownZone::WestCoast
        | TownZone::WestCoastNorth => {
            if let Some(hm) = sprites.get("hendonmyre") {
                // 1. Shared Hendon Myre far sky & mountains (`hmfar01`, 0.08 parallax)
                let far_w = HM_FAR[2] as f32 * ART_SCALE;
                let mut fx = -(cam * 0.08).rem_euclid(far_w);
                while fx < vw {
                    draw_hm_piece(c, hm, HM_FAR, fx, 0.0, ART_SCALE, 1.0);
                    fx += far_w;
                }

                // 2. Shared Hendon Myre midground white domed cityscape (`hmmid01`, 0.35 parallax)
                // Skip `HM_MID` in `GranFlorisEntrance` so pure green mountains & distant town sit behind the stone railing (matching `00003` @ 4:14).
                if view.zone != TownZone::GranFlorisEntrance {
                    let mid_w = HM_MID[2] as f32 * ART_SCALE;
                    let mut mx = -(cam * 0.35).rem_euclid(mid_w);
                    while mx < vw {
                        draw_hm_piece(c, hm, HM_MID, mx, MID_Y, ART_SCALE, 1.0);
                        mx += mid_w;
                    }
                }

                match view.zone {
                    TownZone::Alley => {
                        // Rear tan plaster wall + terracotta diamond plaza across the 1680px alley
                        let mut wx = -cam.rem_euclid(TILE_W);
                        while wx < vw {
                            draw_hm_piece(c, hm, HM_WALL, wx, WALL_Y, ART_SCALE, 1.0);
                            wx += TILE_W;
                        }
                        let mut tx = -cam.rem_euclid(TILE_W);
                        while tx < vw {
                            draw_hm_piece(c, hm, HM_TILE, tx, TILE_Y, ART_SCALE, 1.0);
                            tx += TILE_W;
                        }

                        // Authentic 1:1 Alley landmarks (`00003-过去的城镇1.mp4` @ 10:18-10:42):
                        // Oran + pets (`x=260`) -> Kanna (`x=600`, kannaHouse)
                        // -> North arch to Back Street (`ALLEY_NORTH_ARCH_X = 955`)
                        // -> Signpost (`x=1090..1249`, directly above South arch `ALLEY_SOUTH_ARCH_X = 1170`)
                        // -> Sinda (`x=1455`, sindaHouse) -> G.S.D (`x=1835`, gsdWall)
                        draw_hm_piece(c, hm, HM_TREE_TALL, 315.0 - cam, 24.0, ART_SCALE, 1.0);
                        // Kanna's shop behind Kanna (`x = 600`)
                        draw_hm_piece(c, hm, HM_KANNA_HOUSE, 385.0 - cam, 12.0, 0.94, 1.0);
                        // North archway (`▲ 后街`, left of signpost, matching `00003` @ 10:25)
                        let alley_north_arch_x = (ALLEY_NORTH_ARCH_X as f32)
                            - (HM_EAST_ARCH[2] as f32 * ART_SCALE * 0.5)
                            - cam;
                        draw_hm_piece(
                            c,
                            hm,
                            HM_EAST_ARCH,
                            alley_north_arch_x,
                            88.0,
                            ART_SCALE,
                            1.0,
                        );
                        draw_hm_piece(
                            c,
                            hm,
                            HM_ARCH_RUNES,
                            alley_north_arch_x + 58.0,
                            108.0,
                            ART_SCALE,
                            rune_pulse,
                        );
                        // Signpost to the right of the Back Street archway, above South archway (`ALLEY_SOUTH_ARCH_X = 1170`)
                        draw_hm_piece(c, hm, HM_SIGN_WEST, 1090.0 - cam, 152.0, ART_SCALE, 1.0);
                        // Sinda's blacksmith shop with furnace & striped awning behind Sinda (`x = 1455`)
                        draw_hm_piece(c, hm, HM_SINDA_HOUSE, 1258.0 - cam, 8.0, 0.96, 1.0);
                        // G.S.D's talisman-draped dark alley wall behind G.S.D (`x = 1835`)
                        draw_hm_piece(c, hm, HM_GSD_WALL, 1620.0 - cam, 34.0, 1.05, 1.0);
                    }
                    TownZone::GranFlorisEntrance => {
                        // Gran Floris Entrance (`格兰之森入口`, `D_Hendon.map` 4-tile 896px scene):
                        // Grass, low stone fence, red-banner tree, animated horse & blue-canopy carriage (`woowagon.img`)
                        // and Diplomatic Envoy Woo (`npc_woo.img`, `x = 333`).
                        const BRIDGE_BASE_Y: f32 = -20.0;
                        if let Some(gf) = sprites.get("granflorisEntrance") {
                            for (i, rect) in GF_BRIDGE_TILES.iter().enumerate() {
                                let tx = (i as f32) * 224.0 - cam;
                                if tx + 224.0 >= 0.0 && tx <= vw {
                                    draw_hm_piece(
                                        c,
                                        gf,
                                        *rect,
                                        tx,
                                        BRIDGE_BASE_Y + GF_BRIDGE_Y_OFFSETS[i],
                                        1.0,
                                        1.0,
                                    );
                                }
                            }
                            let widx = ((view.time * 5.0) as usize) % GF_WOOWAGON_FRAMES.len();
                            draw_hm_piece(
                                c,
                                gf,
                                GF_WOOWAGON_FRAMES[widx],
                                395.0 - cam,
                                190.0,
                                1.0,
                                1.0,
                            );
                        }
                    }
                    TownZone::Plaza => {
                        // West edge (`x = 0..252`): authentic `HM_BRTILE01` diagonal white stone curb -> Gran Floris
                        let trx = -cam;
                        if trx + TILE_W >= 0.0 && trx <= vw {
                            draw_hm_piece(c, hm, HM_BRTILE01, trx, WALL_Y, ART_SCALE, 1.0);
                        }

                        // Pure red-brick plaza (`x = 252..PLAZA_WIDTH`, matches `00003-过去的城镇1.mp4` @ 02:44-04:32)
                        let brick_top_y = WALL_Y + 118.0 * ART_SCALE;
                        let brick_h = HM_TILEEX[3] as f32 * ART_SCALE;
                        let brick_body = [
                            HM_TILEEX[0],
                            HM_TILEEX[1] + 22,
                            HM_TILEEX[2],
                            HM_TILEEX[3] - 22,
                        ];
                        let mut px = PLAZA_BRICK_START_X;
                        while px < PLAZA_WIDTH as f32 {
                            let sx = px - cam;
                            if sx + TILE_W >= 0.0 && sx <= vw {
                                draw_hm_piece(c, hm, HM_WALL, sx, WALL_Y, ART_SCALE, 1.0);
                                draw_hm_piece(c, hm, HM_TILEEX, sx, brick_top_y, ART_SCALE, 1.0);
                                draw_hm_piece(
                                    c,
                                    hm,
                                    brick_body,
                                    sx,
                                    brick_top_y + brick_h - 1.0,
                                    ART_SCALE,
                                    1.0,
                                );
                            }
                            px += TILE_W;
                        }

                        // Center Street landmarks matching `00003-过去的城镇1.mp4` left-to-right:
                        // West banner + Fire Pot (`x=306`) -> Feng Zhen (`x=656`, right of blueWindowHouse door)
                        // -> Norton (`x=940`, rothonHouse) -> Signpost (`x=1152`) -> North/South arch (`x=1445`)
                        // -> Seria's glowing tree portal (`x=1755`, seriaHouse) -> Kiri (`x=2110`, kiriHouse)
                        draw_hm_piece(c, hm, HM_BANNER, 118.0 - cam, 52.0, ART_SCALE, 1.0);
                        draw_hm_piece(c, hm, HM_BLUE_WINDOW_HOUSE, 425.0 - cam, 92.0, 1.08, 1.0);
                        draw_hm_piece(c, hm, HM_ROTHON_HOUSE, 740.0 - cam, 69.0, 1.04, 1.0);
                        // Signpost stands to the LEFT of the north archway (matching `00003` @ 03:45)
                        draw_hm_piece(c, hm, HM_SIGN_EAST, 1152.0 - cam, 118.0, ART_SCALE, 1.0);
                        // Ornate stone archway (`PLAZA_NORTH_ARCH_X = 1445`, walkable UP -> Alley / DOWN -> SouthPlaza)
                        let north_arch_x = (PLAZA_NORTH_ARCH_X as f32)
                            - (HM_EAST_ARCH[2] as f32 * ART_SCALE * 0.5)
                            - cam;
                        draw_hm_piece(c, hm, HM_EAST_ARCH, north_arch_x, 88.0, ART_SCALE, 1.0);
                        draw_hm_piece(
                            c,
                            hm,
                            HM_ARCH_RUNES,
                            north_arch_x + 58.0,
                            108.0,
                            ART_SCALE,
                            rune_pulse,
                        );
                        // Seria's glowing tree portal (`PLAZA_SERIA_ARCH_X = 1755`, walkable UP -> Seria's Room)
                        let seria_x = (PLAZA_SERIA_ARCH_X as f32)
                            - (HM_SERIA_HOUSE[2] as f32 * 0.78 * 0.5)
                            - cam;
                        draw_hm_piece(c, hm, HM_SERIA_HOUSE, seria_x, -3.0, 0.78, 1.0);
                        // Kiri's workshop + reinforcer behind Kiri (`x = 2110`)
                        draw_hm_piece(c, hm, HM_KIRI_HOUSE, 1920.0 - cam, 23.0, 0.98, 1.0);
                        // East extension matching `(r)hendon.map` & `00003-过去的城镇1.mp4` @ 04:56:
                        // Colosseum (`热血斗兽场`, `hmplaza.img` + mosaic plaza pavement + pedestal + Bead/Aisha)
                        // -> Moonlight Tavern (`月光酒馆`, `pub1.img` + purple portal `pub.img`)
                        // -> Streetlamp & green castle flag pillar (`hmpoll.img:1`)
                        if let Some(wc) = sprites.get("westcoast") {
                            draw_hm_piece(c, wc, HM_PLAZA_FLOOR_L, 2320.0 - cam, 272.0, 0.92, 1.0);
                            draw_hm_piece(c, wc, HM_PLAZA_FLOOR_R, 2895.0 - cam, 272.0, 0.92, 1.0);
                            let plaza_x = (PLAZA_ARENA_DOOR_X as f32)
                                - (HM_PLAZA[2] as f32 * 0.94 * 0.5)
                                - cam;
                            draw_hm_piece(c, wc, HM_PLAZA, plaza_x, -26.0, 0.94, 1.0);
                            draw_hm_piece(c, wc, HM_PLAZA_PEDESTAL, 2960.0 - cam, 212.0, 1.0, 1.0);
                            let pub_x =
                                (PLAZA_PUB_DOOR_X as f32) - (HM_PUB[2] as f32 * 1.04 * 0.5) - cam;
                            draw_hm_piece(c, wc, HM_PUB, pub_x, 56.0, 1.04, 1.0);
                            // Native `pub.img` offset inside `pub1.img` is `(147, 175)` across all 4 frames.
                            let pidx = ((view.time * 7.0) as usize) % HM_PUB_PORTAL_FRAMES.len();
                            draw_hm_piece(
                                c,
                                wc,
                                HM_PUB_PORTAL_FRAMES[pidx],
                                pub_x + 147.0 * 1.04,
                                56.0 + 175.0 * 1.04,
                                1.04,
                                1.0,
                            );
                            draw_hm_piece(c, wc, WC_STREET_LAMP, 3380.0 - cam, 12.0, 0.98, 1.0);
                            draw_hm_piece(c, wc, HM_GREEN_PILLAR, 3398.0 - cam, 86.0, 1.0, 1.0);
                        }
                    }
                    TownZone::SouthPlaza => {
                        // Lower Hendon Myre Plaza (`赫顿玛尔广场`, matches `00003-过去的城镇1.mp4` @ 00:48-02:15):
                        // Grandis (`x=420`, basilica cathedral) -> North arch (`x=840`) -> Bucken (`x=1320`, cityHall1+2)
                        // -> Notice board (`x=1635`) -> Albert (`x=1880`, albertHouse)
                        let mut wx = -cam.rem_euclid(TILE_W);
                        while wx < vw {
                            draw_hm_piece(c, hm, HM_WALL, wx, WALL_Y, ART_SCALE, 1.0);
                            wx += TILE_W;
                        }
                        let mut tx = -cam.rem_euclid(TILE_W);
                        while tx < vw {
                            draw_hm_piece(c, hm, HM_TILE, tx, TILE_Y, ART_SCALE, 1.0);
                            tx += TILE_W;
                        }
                        draw_hm_piece(c, hm, HM_BANNER, 48.0 - cam, 52.0, ART_SCALE, 1.0);
                        // Grandis's Gothic Cathedral (`basilica.img`, centered behind `x = 420`)
                        draw_hm_piece(c, hm, HM_BASILICA, 120.0 - cam, -2.0, 0.90, 1.0);
                        // North archway (`▲ 赫顿玛尔中心街道`, centered at `SOUTH_PLAZA_NORTH_ARCH_X = 840`)
                        let north_arch_x = (SOUTH_PLAZA_NORTH_ARCH_X as f32)
                            - (HM_EAST_ARCH[2] as f32 * ART_SCALE * 0.5)
                            - cam;
                        draw_hm_piece(c, hm, HM_EAST_ARCH, north_arch_x, 88.0, ART_SCALE, 1.0);
                        draw_hm_piece(
                            c,
                            hm,
                            HM_ARCH_RUNES,
                            north_arch_x + 58.0,
                            108.0,
                            ART_SCALE,
                            rune_pulse,
                        );
                        // Hendon Myre City Hall (`hmcityhall1 + hmcityhall2`) behind Bucken (`x = 1320`)
                        let hall1_x = 975.0 - cam;
                        let hall1_w = HM_CITY_HALL1[2] as f32 * 0.85;
                        draw_hm_piece(c, hm, HM_CITY_HALL1, hall1_x, -4.0, 0.85, 1.0);
                        draw_hm_piece(c, hm, HM_CITY_HALL2, hall1_x + hall1_w, -4.0, 0.85, 1.0);
                        // Notice board + tree between City Hall and Albert
                        draw_hm_piece(c, hm, HM_BOARD, 1605.0 - cam, 196.0, 1.0, 1.0);
                        draw_hm_piece(c, hm, HM_TREE_TALL, 1735.0 - cam, 24.0, ART_SCALE, 1.0);
                        // Albert's house behind Albert (`x = 1880`)
                        draw_hm_piece(c, hm, HM_ALBERT_HOUSE, 1730.0 - cam, 88.0, 0.96, 1.0);
                    }
                    TownZone::WestCoast => {
                        // West Coast main street (`西海岸`, 1:1 `Script_70.pvf :: map/hendonmyre/(r)westcoast.map`):
                        // Seamless low sand wall (`HM_WALL`) + cobblestone road (`HM_TILE`) without closed blue-door overlays.
                        // Left-to-right: Tree -> North arch to Mage Guild (`x=375`) -> West Coast signpost (`x=465`)
                        // -> Seria's glowing tree portal (`x=784`) -> Lorianne's shop & pottery stall (`x=1040`, Lorianne `x=1206`)
                        // -> Gap tree (`x=1465`) -> Kagon's forge (`x=1625`, Kagon `x=1876` centered on blue double doors)
                        // -> Streetlamp (`x=2055`) -> Roger/Daphne merchant carriage (`goldencart` + `horsemane` @ `x=2110`)
                        // -> Tree (`x=2405`) -> Wood Pot (`x=2492`) -> East Sky Tower red-banner pillar (`x=2560`).
                        let mut wx = -cam.rem_euclid(TILE_W);
                        while wx < vw {
                            draw_hm_piece(c, hm, HM_WALL, wx, WALL_Y, ART_SCALE, 1.0);
                            wx += TILE_W;
                        }
                        let mut tx = -cam.rem_euclid(TILE_W);
                        while tx < vw {
                            draw_hm_piece(c, hm, HM_TILE, tx, TILE_Y, ART_SCALE, 1.0);
                            tx += TILE_W;
                        }
                        if let Some(wc) = sprites.get("westcoast") {
                            draw_hm_piece(c, wc, WC_TREE01, 95.0 - cam, 18.0, 1.0, 1.0);
                        }
                        // North archway (`▲ 魔导师公会 / 莎兰`, `gate02.ani` @ `WEST_COAST_NORTH_ARCH_X = 375`)
                        let north_arch_x = (WEST_COAST_NORTH_ARCH_X as f32)
                            - (HM_EAST_ARCH[2] as f32 * ART_SCALE * 0.5)
                            - cam;
                        draw_hm_piece(c, hm, HM_EAST_ARCH, north_arch_x, 88.0, ART_SCALE, 1.0);
                        draw_hm_piece(
                            c,
                            hm,
                            HM_ARCH_RUNES,
                            north_arch_x + 58.0,
                            108.0,
                            ART_SCALE,
                            rune_pulse,
                        );
                        if let Some(wc) = sprites.get("westcoast") {
                            // West Coast main-street signpost (`hendonsign07.ani` @ x=470)
                            draw_hm_piece(c, wc, WC_SIGN_WEST, 465.0 - cam, 136.0, ART_SCALE, 1.0);
                        }
                        // Seria's glowing tree portal east of Mage Guild arch (`gate00.ani` @ `WEST_COAST_SERIA_ARCH_X = 784`)
                        let wc_seria_x = (WEST_COAST_SERIA_ARCH_X as f32)
                            - (HM_SERIA_HOUSE[2] as f32 * 0.78 * 0.5)
                            - cam;
                        draw_hm_piece(c, hm, HM_SERIA_HOUSE, wc_seria_x, -3.0, 0.78, 1.0);
                        // Tree behind the pottery-stall gap between Lorianne and Kagon (`tree01.ani` @ x=1450)
                        if let Some(wc) = sprites.get("westcoast") {
                            draw_hm_piece(c, wc, WC_TREE01, 1455.0 - cam, 12.0, 1.02, 1.0);
                        }
                        // Lorianne's shop + yellow-brown striped pottery stall (`str03.ani`, Lorianne @ `x = 1206`)
                        draw_hm_piece(c, hm, HM_KANNA_HOUSE, 1040.0 - cam, 2.0, 0.98, 1.0);
                        // Kagon's blacksmith shop (`str06.ani`, 125px clear of Lorianne's stall; blue double doors centered at `x = 1876`)
                        draw_hm_piece(c, hm, HM_SINDA_HOUSE, 1625.0 - cam, 4.0, 0.98, 1.0);
                        // Streetlamp, Roger & Daphne's golden horse + covered merchant carriage (`goldencart` + `horsemane`),
                        // and tree behind Wood Pot (`x = 2492`)
                        if let Some(wc) = sprites.get("westcoast") {
                            draw_hm_piece(c, wc, WC_STREET_LAMP, 2055.0 - cam, 12.0, 0.98, 1.0);
                            draw_hm_piece(c, wc, WC_GOLDENCART, 2110.0 - cam, 146.0, 1.04, 1.0);
                            // Native `horsemane.img` shares `(0, 0)` origin with `goldencart.img`:
                            // bottom of every mane frame meets `goldencart` neck cut at `y = 63` (scaled 1.04).
                            let midx = ((view.time * 6.0) as usize) % WC_HORSEMANE_FRAMES.len();
                            let mane = WC_HORSEMANE_FRAMES[midx];
                            let mane_y = 146.0 + (63.0 - mane[3] as f32) * 1.04;
                            draw_hm_piece(c, wc, mane, 2110.0 - cam, mane_y, 1.04, 1.0);
                            draw_hm_piece(c, wc, WC_TREE01, 2405.0 - cam, 12.0, 1.02, 1.0);
                        }
                        // East Sky Tower red-banner pillar right of Wood Pot
                        draw_hm_piece(c, hm, HM_BANNER, 2560.0 - cam, 52.0, ART_SCALE, 1.0);

                        let north_label_x = WEST_COAST_NORTH_ARCH_X as f32 - cam;
                        if north_label_x > -120.0 && north_label_x < vw + 120.0 {
                            c.fill_text(
                                "▲ 魔导师公会 · 莎兰",
                                north_label_x,
                                84.0,
                                11.0,
                                Rgba::new(248, 238, 200, 245),
                                TextAlign::Center,
                                Some(Rgba::new(0, 0, 0, 220)),
                            );
                        }
                    }
                    TownZone::WestCoastNorth => {
                        // West Coast North (`魔导师公会 / 海岸三番街`, 1:1 `Script_70.pvf :: map/hendonmyre/(r)westcoast_magic.map`):
                        // Seamless low sand wall (`HM_WALL`) + cobblestone road (`HM_TILE`) with unbroken sky & mountains behind.
                        // Left-to-right: Left red-banner pillar (`x=40`) -> Streetlamp (`x=228`)
                        // -> Open stone archway with red crossed-swords banner (`x=375`, `hendonpath.img:2`)
                        // -> Sharan's blue-domed Mage Guild (`x=630`) -> West Coast signpost (`x=840`)
                        // -> Tree (`x=1015`) behind Iris (`x=1059`) -> Open rune archway with red banner (`x=1271`)
                        // -> Streetlamp (`x=1385`) -> Water Pot (`x=1527`, blue pot head) -> East banner (`x=1600`).
                        let mut wx = -cam.rem_euclid(TILE_W);
                        while wx < vw {
                            draw_hm_piece(c, hm, HM_WALL, wx, WALL_Y, ART_SCALE, 1.0);
                            wx += TILE_W;
                        }
                        let mut tx = -cam.rem_euclid(TILE_W);
                        while tx < vw {
                            draw_hm_piece(c, hm, HM_TILE, tx, TILE_Y, ART_SCALE, 1.0);
                            tx += TILE_W;
                        }
                        if let Some(wc) = sprites.get("westcoast") {
                            draw_hm_piece(c, hm, HM_BANNER, 40.0 - cam, 52.0, ART_SCALE, 1.0);
                            draw_hm_piece(c, wc, WC_STREET_LAMP, 220.0 - cam, 12.0, 0.98, 1.0);
                            // Open archway flanked by red crossed-swords banner left of Sharan (`gate02_1.ani` @ x=375)
                            let left_arch_x =
                                375.0 - (WC_OPEN_ARCH_BANNER[2] as f32 * ART_SCALE * 0.5) - cam;
                            draw_hm_piece(
                                c,
                                wc,
                                WC_OPEN_ARCH_BANNER,
                                left_arch_x,
                                88.0,
                                ART_SCALE,
                                1.0,
                            );
                            // Sharan's blue-domed Mage Guild (`hmobj01.img:22`, centered behind `x = 630`)
                            let guild_x = 630.0 - (WC_MAGE_GUILD[2] as f32 * 0.92 * 0.5) - cam;
                            draw_hm_piece(c, wc, WC_MAGE_GUILD, guild_x, -4.0, 0.92, 1.0);
                            // Localized West Coast signpost between Sharan (`630`) and Iris (`1059`)
                            draw_hm_piece(c, wc, WC_SIGN, 835.0 - cam, 148.0, ART_SCALE, 1.0);
                            // Green tree directly behind Iris (`x = 1059`)
                            draw_hm_piece(c, wc, WC_TREE01, 1005.0 - cam, 12.0, 1.02, 1.0);
                            // Open rune archway with red banner right of Iris (`gate02_1.ani` @ x=1271)
                            let right_arch_x =
                                1271.0 - (WC_OPEN_ARCH_BANNER[2] as f32 * ART_SCALE * 0.5) - cam;
                            draw_hm_piece(
                                c,
                                wc,
                                WC_OPEN_ARCH_BANNER,
                                right_arch_x,
                                88.0,
                                ART_SCALE,
                                1.0,
                            );
                            draw_hm_piece(c, wc, WC_STREET_LAMP, 1385.0 - cam, 12.0, 0.98, 1.0);
                        } else {
                            draw_hm_piece(c, hm, HM_BANNER, 48.0 - cam, 52.0, ART_SCALE, 1.0);
                            draw_hm_piece(c, hm, HM_ALBERT_HOUSE, 450.0 - cam, 74.0, 1.12, 1.0);
                        }
                        // East red-banner pillar right of Water Pot (`x = 1527`)
                        draw_hm_piece(c, hm, HM_BANNER, 1600.0 - cam, 52.0, ART_SCALE, 1.0);

                        let guild_label_x = 630.0 - cam;
                        if guild_label_x > -140.0 && guild_label_x < vw + 140.0 {
                            c.fill_text(
                                "西海岸 · 魔导师公会（海岸三番街）",
                                guild_label_x,
                                92.0,
                                11.0,
                                Rgba::new(248, 238, 200, 245),
                                TextAlign::Center,
                                Some(Rgba::new(0, 0, 0, 220)),
                            );
                        }
                    }
                    TownZone::SeriaRoom => unreachable!(),
                }
            }
        }
    }

    // Actors: Zone NPCs + Player, sorted far (large z) to near (small z)
    let zone_npcs = town_npcs_for_zone(view.zone);
    let mut order: Vec<(f32, Option<usize>)> = zone_npcs
        .iter()
        .enumerate()
        .map(|(i, n)| (n.z as f32, Some(i)))
        .collect();
    order.push((view.player_z as f32, None));
    order.sort_by(|a, b| b.0.total_cmp(&a.0));

    let npc_sheet = sprites.get("npc");
    let seria_sheet = sprites.get("seriaroom");
    let sunderland_npc_sheet = sprites.get("sunderlandNpcs");
    let hendonmyre_npc_sheet = sprites.get("hendonmyreNpcs");
    let granfloris_entrance_sheet = sprites.get("granflorisEntrance");
    let mut near_hint: Option<String> = None;
    for (_, npc_idx_opt) in order {
        if let Some(ni) = npc_idx_opt {
            let npc = &zone_npcs[ni];
            let vis = npc_visual(npc.id);
            let sx = npc.x as f32 - cam;
            let bottom = ground_y - npc.z as f32;
            if (npc.x - view.player_x).abs() < 72.0 && (npc.z - view.player_z).abs() < 52.0 {
                let action = match npc.action {
                    TownNpcAction::Loadout => "配置技能",
                    TownNpcAction::Quest if npc.id == "sharan" => "查看/交付主线任务",
                    TownNpcAction::Quest => "查看任务",
                    TownNpcAction::DanjiMenu => "打开商店/罐子/修理",
                    TownNpcAction::Shop => "打开商店",
                    TownNpcAction::Bag if npc.id == "storage" => "打开仓库/背包",
                    TownNpcAction::Bag => "打开背包/分解",
                    TownNpcAction::Mail => "查看邮件",
                    TownNpcAction::Dialogue(_) => "对话",
                    TownNpcAction::Region => "进入地下城",
                };
                near_hint = Some(format!("按 [Space/Enter] 与 {} {action}", npc.label));
            }
            if sx < -120.0 || sx > vw + 120.0 {
                continue;
            }
            c.fill_ellipse(sx, bottom, 18.0, 5.0, Rgba::new(0, 0, 0, 105));
            let sheet_opt = match vis.atlas {
                NpcAtlas::Npc => npc_sheet,
                NpcAtlas::SeriaRoom => seria_sheet,
                NpcAtlas::SunderlandNpcs => sunderland_npc_sheet.or(seria_sheet),
                NpcAtlas::HendonMyreNpcs => hendonmyre_npc_sheet.or(npc_sheet),
                NpcAtlas::GranFlorisEntrance => granfloris_entrance_sheet,
            };
            if let Some(nsh) = sheet_opt {
                if npc.id == "oran" {
                    // Authentic companion pets (`smallbear.img` left + `bigrabbit.img` right)
                    // positioned by native client offsets relative to `npc_or.img` (center x=94, bottom y=111).
                    let pet_idx = ((view.time * 4.0) as usize) % ORAN_SMALLBEAR_FRAMES.len();
                    let [bx, by, bw, bh] = ORAN_SMALLBEAR_FRAMES[pet_idx];
                    let bdw = bw as f32 * vis.scale;
                    let bdh = bh as f32 * vis.scale;
                    let bear_x = sx + (12.0 - 94.0) * vis.scale;
                    let bear_y = bottom + (50.0 - 111.0) * vis.scale;
                    c.fill_ellipse(
                        bear_x + bdw * 0.5,
                        bear_y + bdh - 2.0,
                        24.0,
                        5.0,
                        Rgba::new(0, 0, 0, 88),
                    );
                    c.draw_image(
                        nsh, bx, by, bw, bh, bear_x, bear_y, bdw, bdh, false, 1.0, 0.0,
                    );

                    let [rx, ry, rw, rh] = ORAN_BIGRABBIT_FRAMES[pet_idx];
                    let rdw = rw as f32 * vis.scale;
                    let rdh = rh as f32 * vis.scale;
                    let rab_x = sx + (91.0 - 94.0) * vis.scale;
                    let rab_y = bottom + (30.0 - 111.0) * vis.scale;
                    c.fill_ellipse(
                        rab_x + rdw * 0.5,
                        rab_y + rdh - 2.0,
                        22.0,
                        5.0,
                        Rgba::new(0, 0, 0, 88),
                    );
                    c.draw_image(nsh, rx, ry, rw, rh, rab_x, rab_y, rdw, rdh, false, 1.0, 0.0);
                }
                let fidx = ((view.time * 6.0) as usize) % vis.frames.len();
                let [fx, fy, fw, fh] = vis.frames[fidx];
                let dw = fw as f32 * vis.scale;
                let dh = fh as f32 * vis.scale;
                let flip = vis.atlas == NpcAtlas::HendonMyreNpcs && npc.facing > 0;
                c.draw_image(
                    nsh,
                    fx,
                    fy,
                    fw,
                    fh,
                    sx - dw * 0.5,
                    bottom - dh,
                    dw,
                    dh,
                    flip,
                    1.0,
                    0.0,
                );
                c.fill_text(
                    npc.label,
                    sx,
                    bottom - dh - 8.0,
                    11.0,
                    Rgba::new(240, 230, 207, 255),
                    TextAlign::Center,
                    Some(Rgba::new(8, 10, 16, 230)),
                );
                if vis.overhead_paw_icon {
                    draw_oran_paw_icon(c, sx, bottom - dh - 32.0, view.time);
                }
            }
        } else {
            let px = view.player_x as f32 - cam;
            let py = ground_y - view.player_z as f32;
            c.fill_ellipse(px, py + 1.0, 22.0, 6.0, Rgba::new(0, 0, 0, 96));

            // Bright neon-green oval foot ring under player boots (matches 00002 @ 2s / 415s)
            c.fill_ellipse(px, py, 33.0, 10.5, Rgba::new(165, 255, 110, 92));
            c.stroke_ellipse(px, py, 32.0, 10.0, Rgba::new(145, 255, 95, 215), 2.0);
            if let Some(ui) = sprites.get("ui") {
                let fw = 64.0;
                let fh = 22.0;
                for _ in 0..2 {
                    c.draw_image_additive(
                        ui,
                        1175,
                        2901,
                        81,
                        28,
                        px - fw * 0.5,
                        py - fh * 0.48,
                        fw,
                        fh,
                        false,
                        0.75,
                        0.0,
                    );
                }
            }

            if let Some(sh) = sprites.slayer_sheet(weapon_kind, false) {
                // Anchor-stabilized `slayer-reference.png` matches Dungeon (`draw_player`):
                // draw directly at `(px, py)` with no legacy root offset table so walking is smooth.
                let cell_w = 208u32;
                let cell_h = 176u32;
                let anchor_x = 88.0f32;
                let anchor_y = 156.0f32;
                let walking = view.moving && view.walk > 0.0;
                let row = if walking { TOWN_WALK_ROW } else { 0 };
                let col = if walking {
                    ((view.walk * 10.0) as u32) % 8
                } else {
                    ((view.time * 4.0) as u32) % 4
                };
                let flip = view.facing < 0;
                let draw_x = if flip {
                    px - (cell_w as f32 - anchor_x) * PLAYER_SCALE
                } else {
                    px - anchor_x * PLAYER_SCALE
                };
                c.draw_image(
                    sh,
                    col * cell_w,
                    row * cell_h,
                    cell_w,
                    cell_h,
                    draw_x,
                    py - anchor_y * PLAYER_SCALE,
                    cell_w as f32 * PLAYER_SCALE,
                    cell_h as f32 * PLAYER_SCALE,
                    flip,
                    1.0,
                    0.0,
                );
            } else {
                c.fill_round_rect(
                    px - 14.0,
                    py - 60.0,
                    28.0,
                    60.0,
                    5.0,
                    Rgba::new(220, 72, 68, 255),
                );
            }
            c.fill_text(
                &format!("Lv.{} {}", view.player_level, view.player_name),
                px,
                py - 142.0,
                11.5,
                Rgba::new(252, 250, 244, 255),
                TextAlign::Center,
                Some(Rgba::new(10, 12, 18, 245)),
            );
            if let Some(dir) = door_dwell_dir {
                draw_door_dwell_bubble(c, px + 26.0, py - 116.0, dir, view.time, 1.15);
            }
        }
    }

    // Contextual doorway / exit hints
    if near_hint.is_none() {
        match view.zone {
            TownZone::SeriaRoom
                if view.player_z <= 28.0 && (view.player_x - SERIA_DOOR_X).abs() <= 105.0 =>
            {
                near_hint = Some("向下走出房间 → 返回城镇街道".to_string());
            }
            TownZone::Alley
                if view.player_z <= 26.0 && (view.player_x - ALLEY_SOUTH_ARCH_X).abs() <= 84.0 =>
            {
                near_hint = Some("向下步入拱门 → 前往赫顿玛尔中心街道".to_string());
            }
            TownZone::Plaza
                if view.player_z >= 72.0 && (view.player_x - PLAZA_NORTH_ARCH_X).abs() <= 78.0 =>
            {
                near_hint = Some("向上步入拱门 → 前往赫顿玛尔小巷".to_string());
            }
            TownZone::Plaza
                if view.player_z >= 72.0 && (view.player_x - PLAZA_SERIA_ARCH_X).abs() <= 72.0 =>
            {
                near_hint = Some("向上步入传送门 → 进入赛丽亚的房间".to_string());
            }
            TownZone::Plaza
                if view.player_z <= 26.0 && (view.player_x - PLAZA_SOUTH_ARCH_X).abs() <= 84.0 =>
            {
                near_hint = Some("向下步入拱门 → 前往赫顿玛尔广场".to_string());
            }
            TownZone::Plaza if (view.player_x - TOWN_GATE_X).abs() < 120.0 => {
                near_hint = Some("向左前行或按 [Space/Enter] 进入格兰之森副本选择".to_string());
            }
            TownZone::Plaza if view.player_x >= PLAZA_WIDTH - 140.0 => {
                near_hint = Some("向右前行 → 前往西海岸".to_string());
            }
            TownZone::SouthPlaza
                if view.player_z >= 72.0
                    && (view.player_x - SOUTH_PLAZA_NORTH_ARCH_X).abs() <= 78.0 =>
            {
                near_hint = Some("向上步入拱门 → 返回赫顿玛尔中心街道".to_string());
            }
            TownZone::WestCoast if view.player_x <= TOWN_MIN_X + 60.0 => {
                near_hint = Some("向左前行 → 返回赫顿玛尔中心街道".to_string());
            }
            TownZone::WestCoast
                if view.player_z >= 72.0
                    && (view.player_x - WEST_COAST_SERIA_ARCH_X).abs() <= 72.0 =>
            {
                near_hint = Some("向上步入传送门 → 进入赛丽亚的房间".to_string());
            }
            TownZone::WestCoast
                if view.player_z >= 72.0
                    && (view.player_x - WEST_COAST_NORTH_ARCH_X).abs() <= 78.0 =>
            {
                near_hint = Some("向上步入拱门 → 前往魔导师公会（莎兰）".to_string());
            }
            TownZone::WestCoastNorth
                if view.player_z <= 26.0
                    && (view.player_x - WEST_COAST_NORTH_SOUTH_ARCH_X).abs() <= 84.0 =>
            {
                near_hint = Some("向下步入拱门 → 返回西海岸主街".to_string());
            }
            _ => {
                near_hint = core_rs::town::town_unopened_boundary_hint(
                    view.zone,
                    view.player_x,
                    view.player_z,
                )
                .map(str::to_string);
            }
        }
    }

    // Foreground architectural layer
    match view.zone {
        TownZone::SeriaRoom => {
            if let Some(sr) = sprites.get("seriaroom") {
                // Two pink lollipop pillars flanking the purple carpet exit (matches V1 @ 6s)
                draw_hm_piece(
                    c,
                    sr,
                    SR_GATEPILLAR,
                    SERIA_DOOR_X as f32 - SR_GATEPILLAR[2] as f32 * 0.5,
                    372.0,
                    1.0,
                    1.0,
                );
            }
        }
        TownZone::Alley => {
            if let Some(hm) = sprites.get("hendonmyre") {
                // Bottom-center ornate foreground portal archway (`▼ 赫顿玛尔市区`, matches V1 @ 12s & 18s)
                let pax = (ALLEY_SOUTH_ARCH_X as f32)
                    - (HM_PORTAL_ARCH[2] as f32 * ART_SCALE * 0.5)
                    - cam;
                if pax > -180.0 && pax < vw + 180.0 {
                    draw_hm_piece(c, hm, HM_PORTAL_ARCH, pax, 408.0, ART_SCALE, 1.0);
                    draw_hm_piece(
                        c,
                        hm,
                        HM_ARCH_RUNES,
                        pax + 22.0,
                        422.0,
                        ART_SCALE,
                        rune_pulse,
                    );
                }
            }
        }
        TownZone::Plaza => {
            if let Some(hm) = sprites.get("hendonmyre") {
                // Foreground south portal archway (`▼ 赫顿玛尔广场`)
                let pax = (PLAZA_SOUTH_ARCH_X as f32)
                    - (HM_PORTAL_ARCH[2] as f32 * ART_SCALE * 0.5)
                    - cam;
                if pax > -180.0 && pax < vw + 180.0 {
                    draw_hm_piece(c, hm, HM_PORTAL_ARCH, pax, 408.0, ART_SCALE, 1.0);
                    draw_hm_piece(
                        c,
                        hm,
                        HM_ARCH_RUNES,
                        pax + 22.0,
                        422.0,
                        ART_SCALE,
                        rune_pulse,
                    );
                }
            }
        }
        TownZone::GranFlorisEntrance => {
            if let Some(gf) = sprites.get("granflorisEntrance") {
                // Foreground stone low wall along bottom-right (`brwall01.img` frames 0..1)
                draw_hm_piece(c, gf, GF_BRWALL_0, 525.0 - cam, 434.0, 1.0, 1.0);
                draw_hm_piece(c, gf, GF_BRWALL_1, 672.0 - cam, 434.0, 1.0, 1.0);
            }
        }
        TownZone::SouthPlaza | TownZone::WestCoast => {}
        TownZone::WestCoastNorth => {
            if let Some(hm) = sprites.get("hendonmyre") {
                // Foreground south return portal archway (`▼ 西海岸主街`)
                let pax = (WEST_COAST_NORTH_SOUTH_ARCH_X as f32)
                    - (HM_PORTAL_ARCH[2] as f32 * ART_SCALE * 0.5)
                    - cam;
                if pax > -180.0 && pax < vw + 180.0 {
                    draw_hm_piece(c, hm, HM_PORTAL_ARCH, pax, 408.0, ART_SCALE, 1.0);
                    draw_hm_piece(
                        c,
                        hm,
                        HM_ARCH_RUNES,
                        pax + 22.0,
                        422.0,
                        ART_SCALE,
                        rune_pulse,
                    );
                }
            }
        }
    }

    c.restore();

    // Fading `赫顿玛尔 / HendonMyre`, `西海岸 / West-Coast`, or `魔导师公会 / West-Coast North` entry title
    if view.title_alpha > 0.01 {
        if matches!(view.zone, TownZone::WestCoast | TownZone::WestCoastNorth) {
            let a = view.title_alpha.clamp(0.0, 1.0);
            let cx = (ARENA_WIDTH * 0.5) as f32;
            let (cn, en) = if view.zone == TownZone::WestCoastNorth {
                ("魔导师公会", "West-Coast North")
            } else {
                ("西海岸", "West-Coast")
            };
            c.fill_text(
                cn,
                cx,
                220.0,
                34.0,
                Rgba::new(250, 246, 235, (255.0 * a) as u8),
                TextAlign::Center,
                Some(Rgba::new(0, 0, 0, (220.0 * a) as u8)),
            );
            c.fill_text(
                en,
                cx,
                244.0,
                16.0,
                Rgba::new(225, 234, 248, (240.0 * a) as u8),
                TextAlign::Center,
                Some(Rgba::new(0, 0, 0, (200.0 * a) as u8)),
            );
        } else {
            draw_hendonmyre_entry_title(c, view.title_alpha);
        }
    }

    if let Some(hint) = near_hint {
        c.fill_text(
            &hint,
            (ARENA_WIDTH * 0.5) as f32,
            crate::hud_classic::native_y(crate::hud_classic::HUD_TOP_Y) - 14.0,
            12.0,
            Rgba::new(255, 228, 140, 255),
            TextAlign::Center,
            Some(Rgba::new(0, 0, 0, 230)),
        );
    }

    // Smooth black fade overlay during internal zone switches; shows native illustrated
    // district cutscene ONLY when crossing between Hendon Myre and West Coast.
    if view.zone_fade_alpha > 0.01 {
        let fade_a = view.zone_fade_alpha.clamp(0.0, 1.0);
        let cutscene_rects = match view.active_cutscene {
            Some(TownCutscene::WestCoast) => Some((WC_CUTSCENE, WC_TITLE)),
            Some(TownCutscene::HendonMyre) => Some((HM_CUTSCENE, HM_TITLE)),
            None => None,
        };
        if let (Some((rect, title_rect)), Some(wc)) = (cutscene_rects, sprites.get("westcoast")) {
            c.fill_rect(
                0.0,
                0.0,
                ARENA_WIDTH as f32,
                ARENA_HEIGHT as f32,
                Rgba::new(0, 0, 0, (220.0 * fade_a) as u8),
            );
            c.draw_image(
                wc,
                rect[0],
                rect[1],
                rect[2],
                rect[3],
                0.0,
                0.0,
                ARENA_WIDTH as f32,
                ARENA_HEIGHT as f32,
                false,
                fade_a,
                0.0,
            );
            // Native Simplified Chinese district title (`sprite_map_title(简体补丁).NPK`)
            let t_scale = (ARENA_WIDTH as f32) / 800.0;
            let tw = title_rect[2] as f32 * t_scale;
            let th = title_rect[3] as f32 * t_scale;
            let tx = (ARENA_WIDTH as f32 - tw) * 0.5;
            let ty = ARENA_HEIGHT as f32 * 0.56 - th * 0.5;
            c.draw_image(
                wc,
                title_rect[0],
                title_rect[1],
                title_rect[2],
                title_rect[3],
                tx,
                ty,
                tw,
                th,
                false,
                fade_a,
                0.0,
            );
        } else {
            c.fill_rect(
                0.0,
                0.0,
                ARENA_WIDTH as f32,
                ARENA_HEIGHT as f32,
                Rgba::new(0, 0, 0, (255.0 * fade_a) as u8),
            );
        }
    }
}

/// Draw the single-player town HUD overlay:
/// 1. Classic 60/70 shared bottom HUD (`hud_classic::draw_bottom_hud`)
/// 2. Top-right single-player `城镇地图(N)` button
pub fn draw_town_hud(
    c: &mut Canvas<'_>,
    state: &State,
    sprites: &SpriteStore,
    meta: &crate::hud::RenderMeta<'_>,
) {
    crate::hud_classic::draw_bottom_hud(c, state, sprites, meta);
    draw_town_top_right_ui(c);
}

const TOWN_MAP_BTN_NX: f32 = 690.0;
const TOWN_MAP_BTN_NY: f32 = 12.0;
const TOWN_MAP_BTN_NW: f32 = 104.0;
const TOWN_MAP_BTN_NH: f32 = 28.0;

fn draw_town_top_right_ui(c: &mut Canvas<'_>) {
    use crate::hud_classic::{native_size, native_x, native_y};

    // Single-player top-right `城镇地图(N)` button (all multiplayer/social menus & channel banner removed)
    let icon_cx = native_x(TOWN_MAP_BTN_NX + 16.0);
    let icon_cy = native_y(TOWN_MAP_BTN_NY + TOWN_MAP_BTN_NH * 0.5);
    let r = native_size(11.5);

    // Dark rim + teal medallion badge
    c.fill_ellipse(
        icon_cx,
        icon_cy,
        r + native_size(1.5),
        r + native_size(1.5),
        Rgba::new(18, 20, 28, 225),
    );
    c.fill_ellipse(icon_cx, icon_cy, r, r, Rgba::new(46, 136, 152, 235));
    c.stroke_ellipse(
        icon_cx,
        icon_cy,
        r,
        r,
        Rgba::new(225, 196, 132, 230),
        native_size(1.2),
    );

    // Map frame + player dot emblem
    let ac = Rgba::new(250, 232, 160, 245);
    c.stroke_round_rect(
        icon_cx - native_size(5.0),
        icon_cy - native_size(4.0),
        native_size(10.0),
        native_size(8.0),
        native_size(1.5),
        ac,
        native_size(1.5),
    );
    c.fill_ellipse(icon_cx, icon_cy, native_size(2.0), native_size(2.0), ac);

    // Crisp outlined label to the right of the icon
    c.fill_text(
        "城镇地图(N)",
        native_x(TOWN_MAP_BTN_NX + 34.0),
        native_y(TOWN_MAP_BTN_NY + 19.0),
        native_size(13.0),
        Rgba::new(255, 248, 224, 255),
        TextAlign::Left,
        Some(Rgba::new(0, 0, 0, 255)),
    );
}

/// Hit-test the top-right `城镇地图(N)` button in view coordinates `(ax, ay)`.
pub fn hit_test_town_map_button(ax: f32, ay: f32) -> bool {
    let bx = VIEW_LEFT as f32 + TOWN_MAP_BTN_NX / crate::VIEW_TO_RENDER_SCALE;
    let by = TOWN_MAP_BTN_NY / crate::VIEW_TO_RENDER_SCALE;
    let bw = TOWN_MAP_BTN_NW / crate::VIEW_TO_RENDER_SCALE;
    let bh = TOWN_MAP_BTN_NH / crate::VIEW_TO_RENDER_SCALE;
    ax >= bx && ax <= bx + bw && ay >= by && ay <= by + bh
}

/// Hit-test any visible town NPC or interactive object (e.g., Seria's Room mailbox,
/// golden storage chest, Seria, or outdoor Hendon Myre / West Coast NPCs) in arena
/// view coordinates `(ax, ay)`. Matches the exact sprite + overhead nameplate geometry
/// rendered by `draw_town_view_with_weapon`.
pub fn hit_test_town_npc(zone: TownZone, camera_x: f64, ax: f32, ay: f32) -> Option<TownNpcAction> {
    let vx = ax - VIEW_LEFT as f32;
    let vw = VIEW_WIDTH as f32;
    if !(0.0..=vw).contains(&vx) {
        return None;
    }
    let ground_y = town_ground_y(zone);
    let cam = camera_x as f32;
    let mut npcs: Vec<_> = town_npcs_for_zone(zone).iter().collect();
    // Front-most (smallest z) first so foreground objects win any overlap.
    npcs.sort_by(|a, b| a.z.total_cmp(&b.z));
    for npc in npcs {
        let vis = npc_visual(npc.id);
        let [_, _, fw, fh] = vis.frames[0];
        let sx = npc.x as f32 - cam;
        if sx < -120.0 || sx > vw + 120.0 {
            continue;
        }
        let bottom = ground_y - npc.z as f32;
        let dw = fw as f32 * vis.scale;
        let dh = fh as f32 * vis.scale;
        let half_w = (dw * 0.5).max(28.0);
        let top = bottom - dh - 20.0;
        if vx >= sx - half_w && vx <= sx + half_w && ay >= top && ay <= bottom {
            return Some(npc.action);
        }
    }
    None
}

fn piecewise_linear_x(x: f64, knots: &[(f64, f32)]) -> f32 {
    if x <= knots[0].0 {
        return knots[0].1;
    }
    for pair in knots.windows(2) {
        let (x0, y0) = pair[0];
        let (x1, y1) = pair[1];
        if x <= x1 {
            let t = ((x - x0) / (x1 - x0).max(1e-6)).clamp(0.0, 1.0) as f32;
            return y0 + t * (y1 - y0);
        }
    }
    knots[knots.len() - 1].1
}

/// Map a walkable town `(zone, player_x)` to its native 800x600 Arad parchment road coordinate.
/// Open-zone streets use strictly monotonic mappings calibrated to the beige road boxes in
/// `assets/townmap.png` so every open-zone NPC portrait sits cleanly inside its street with
/// at least 16px center-to-center spacing (zero overlap) and walking up to any NPC places the blue
/// player marker directly on top of that NPC's portrait.
pub fn town_map_marker_native_pos(zone: TownZone, player_x: f64) -> (f32, f32) {
    let ratio =
        ((player_x - zone.min_x()) / (zone.max_x() - zone.min_x()).max(1.0)).clamp(0.0, 1.0) as f32;
    match zone {
        // 赛丽亚的房间: Seria's Gate alcove centered in the north bump of 赫顿玛尔 (x=280..315, y=272..286)
        TownZone::SeriaRoom => (290.0 + ratio * 15.0, 277.0),
        // 赫顿玛尔小巷 (上层): upper Hendon Myre alley (road box x=212..363, y=231..263; 4 NPCs: oran, kanna, sinda, gsd)
        TownZone::Alley => {
            const ALLEY_KNOTS: [(f64, f32); 6] = [
                (80.0, 220.0),
                (260.0, 236.0),  // oran
                (600.0, 272.0),  // kanna
                (1455.0, 308.0), // sinda
                (1835.0, 344.0), // gsd
                (1940.0, 354.0),
            ];
            (piecewise_linear_x(player_x, &ALLEY_KNOTS), 248.0)
        }
        // 格兰之森入口: western bulb between 赫顿玛尔中心街道 and 格兰之森 (x=158..198, y=293..323)
        TownZone::GranFlorisEntrance => (160.0 + ratio * 38.0, 306.0),
        // 赫顿玛尔中心街道 (中层): main 赫顿玛尔 horizontal avenue (shifted to y=295 to clear baked "赫顿玛尔" text at y=304..314)
        TownZone::Plaza => {
            const PLAZA_KNOTS: [(f64, f32); 8] = [
                (80.0, 212.0),
                (306.0, 232.0),  // firepot
                (656.0, 256.0),  // fengzhen
                (940.0, 280.0),  // norton
                (2110.0, 332.0), // kiri
                (2640.0, 366.0), // bead
                (2810.0, 394.0), // aisha
                (3480.0, 416.0),
            ];
            (piecewise_linear_x(player_x, &PLAZA_KNOTS), 295.0)
        }
        // 赫顿玛尔广场 (下层): lower 赫顿玛尔 plaza (road box x=180..418, y=345..375; 3 NPCs: grandis, birken, albert)
        TownZone::SouthPlaza => {
            const SOUTH_PLAZA_KNOTS: [(f64, f32); 5] = [
                (80.0, 200.0),
                (420.0, 242.0),  // grandis
                (1320.0, 296.0), // birken
                (1880.0, 354.0), // albert
                (2080.0, 368.0),
            ];
            (piecewise_linear_x(player_x, &SOUTH_PLAZA_KNOTS), 358.0)
        }
        // 西海岸: West Coast main harbor street east of 赫顿玛尔 (road box x=430..619, y=255..293; 5 NPCs: lorian, kagon, roger, daphne, woodpot)
        TownZone::WestCoast => {
            const WEST_COAST_KNOTS: [(f64, f32); 7] = [
                (80.0, 440.0),
                (1206.0, 500.0), // lorian
                (1876.0, 524.0), // kagon
                (2195.0, 550.0), // roger
                (2308.0, 574.0), // daphne
                (2492.0, 596.0), // woodpot
                (2640.0, 610.0),
            ];
            (piecewise_linear_x(player_x, &WEST_COAST_KNOTS), 268.0)
        }
        // 魔导师公会 / 西海岸西段北分支 (road box x=465..613, y=180..215; 3 NPCs: sharan, iris, waterpot)
        TownZone::WestCoastNorth => {
            const WEST_COAST_NORTH_KNOTS: [(f64, f32); 5] = [
                (80.0, 474.0),
                (630.0, 534.0),  // sharan
                (1059.0, 566.0), // iris
                (1527.0, 594.0), // waterpot
                (1680.0, 604.0),
            ];
            (piecewise_linear_x(player_x, &WEST_COAST_NORTH_KNOTS), 198.0)
        }
    }
}

const TOWN_MAP_ICON_STRIP_COLS: u32 = 35;

fn town_map_npc_icon_slot(npc_id: &str) -> Option<u32> {
    match npc_id {
        "seria" => Some(0),
        "oran" => Some(1),
        "sinda" => Some(2),
        "gsd" => Some(3),
        "firepot" => Some(4),
        "kanna" => Some(5),
        "fengzhen" => Some(6),
        "sharan" => Some(7),
        "shylock" => Some(8),
        "birken" => Some(9),
        "shusia" => Some(10),
        "norton" => Some(11),
        "kiri" => Some(12),
        "grandis" => Some(13),
        "albert" => Some(14),
        "lorian" => Some(15),
        "kagon" => Some(16),
        "roger" => Some(17),
        "daphne" => Some(18),
        "waterpot" => Some(19),
        "iris" => Some(20),
        "woodpot" => Some(21),
        "robato" => Some(22),
        _ => None,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct OuterRegionNpcPin {
    slot: u32,
    x: f32,
    y: f32,
}

/// Authentic static native NPC portraits for unopened outer regions of Arad Continent
/// matching `00003-过去的城镇1.mp4`, in 800x600 map space.
const OUTER_REGION_TOWN_MAP_NPCS: &[OuterRegionNpcPin] = &[
    // 斯顿雪域 (Storm Pass)
    OuterRegionNpcPin {
        slot: 45,
        x: 150.0,
        y: 162.0,
    }, // 巴尔雷娜 (Balena)
    OuterRegionNpcPin {
        slot: 44,
        x: 170.0,
        y: 162.0,
    }, // 奥尔卡 (Orca)
    OuterRegionNpcPin {
        slot: 0,
        x: 202.0,
        y: 146.0,
    }, // 斯顿雪域赛丽亚旅馆 (Seria Gate)
    OuterRegionNpcPin {
        slot: 46,
        x: 150.0,
        y: 194.0,
    }, // 雷诺 (Rino)
    OuterRegionNpcPin {
        slot: 43,
        x: 218.0,
        y: 182.0,
    }, // 敏泰 (Mintai)
    // 赫顿玛尔北郊 / 月光酒馆 / 王宫 / 亡者峡谷通道
    OuterRegionNpcPin {
        slot: 8,
        x: 266.0,
        y: 210.0,
    }, // 夏洛克 (Shylock, 斯顿雪域路口)
    OuterRegionNpcPin {
        slot: 10,
        x: 396.0,
        y: 238.0,
    }, // 索西雅 (Shusia, 月光酒馆)
    OuterRegionNpcPin {
        slot: 22,
        x: 296.0,
        y: 334.0,
    }, // 洛巴特 (Robato, 赫顿玛尔王宫)
    OuterRegionNpcPin {
        slot: 48,
        x: 438.0,
        y: 182.0,
    }, // 西莫娜 (Simona)
    // 西海岸外围 / 海岸三番街 / 陌路者要塞
    OuterRegionNpcPin {
        slot: 0,
        x: 478.0,
        y: 246.0,
    }, // 西海岸赛丽亚旅馆 (Seria Gate)
    OuterRegionNpcPin {
        slot: 52,
        x: 456.0,
        y: 138.0,
    }, // 露娜 (Runa)
    OuterRegionNpcPin {
        slot: 47,
        x: 584.0,
        y: 148.0,
    }, // 玛琳 (Marlene)
    OuterRegionNpcPin {
        slot: 37,
        x: 618.0,
        y: 198.0,
    }, // 奥菲利亚 (Ophelia)
    // 赫顿玛尔南街 (Hendon South)
    OuterRegionNpcPin {
        slot: 49,
        x: 380.0,
        y: 358.0,
    }, // 公告栏 (Board)
    OuterRegionNpcPin {
        slot: 50,
        x: 402.0,
        y: 358.0,
    }, // 军官 (BQM)
    // 艾尔文防线 (Elvenguard)
    OuterRegionNpcPin {
        slot: 35,
        x: 480.0,
        y: 344.0,
    }, // 林纳斯 (Linus)
    OuterRegionNpcPin {
        slot: 0,
        x: 512.0,
        y: 326.0,
    }, // 艾尔文防线赛丽亚旅馆 (Seria Gate)
    OuterRegionNpcPin {
        slot: 36,
        x: 544.0,
        y: 344.0,
    }, // 土罐 (Danjin)
    // 阿法利亚营地 (Alfhlyra)
    OuterRegionNpcPin {
        slot: 0,
        x: 468.0,
        y: 412.0,
    }, // 阿法利亚赛丽亚旅馆 (Seria Gate)
    OuterRegionNpcPin {
        slot: 42,
        x: 448.0,
        y: 430.0,
    }, // 米内特 (Minet)
    OuterRegionNpcPin {
        slot: 38,
        x: 510.0,
        y: 430.0,
    }, // 布莱斯 (Breeze)
    OuterRegionNpcPin {
        slot: 39,
        x: 542.0,
        y: 430.0,
    }, // 盖尔 (Gale)
    OuterRegionNpcPin {
        slot: 40,
        x: 574.0,
        y: 430.0,
    }, // 克伦特 (Klonter)
    OuterRegionNpcPin {
        slot: 41,
        x: 594.0,
        y: 430.0,
    }, // 铁罐/金罐 (Danjin4)
    OuterRegionNpcPin {
        slot: 51,
        x: 414.0,
        y: 480.0,
    }, // 暗黑城守卫 (Officer)
];

/// Render the native 60/70 Arad Continent parchment 城镇地图 (`assets/townmap.png`, 800x660)
/// baked from `sprite_interface2(ex).NPK` + `sprite_interface2_minimap_town(简体补丁).NPK`.
pub fn draw_town_map_overlay(
    c: &mut Canvas<'_>,
    sprites: &SpriteStore,
    current_zone: TownZone,
    player_x: f64,
) {
    let vl = VIEW_LEFT as f32;
    let vw = VIEW_WIDTH as f32;
    let vh = ARENA_HEIGHT as f32;
    let s = crate::VIEW_TO_RENDER_SCALE; // 800/720 = 600/540
    let nx_to_vx = |nx: f32| -> f32 { vl + nx / s };
    let ny_to_vy = |ny: f32| -> f32 { ny / s };

    // 1. Full-viewport 1:1 native 800x600 Arad parchment continent map + native top/bottom chrome
    if let Some(tm) = sprites.get("townmap") {
        let map_h = tm.height().min(600);
        c.draw_image(
            tm,
            0,
            0,
            tm.width().min(800),
            map_h,
            vl,
            0.0,
            vw,
            vh,
            false,
            1.0,
            0.0,
        );

        // 2. Native 15x15 NPC head icons:
        //    (a) Static outer-region Arad Continent NPCs (matching 00003)
        //    (b) Dynamic open-zone Hendon Myre & West Coast NPCs projected from actual town coords
        if tm.height() >= 640 {
            let icon_w = 15.0 / s;
            let icon_h = 15.0 / s;
            let draw_portrait = |c: &mut Canvas<'_>, slot: u32, nx: f32, ny: f32| {
                let ix = nx_to_vx(nx - 7.5);
                let iy = ny_to_vy(ny - 7.5);
                c.fill_rect(
                    ix - 1.0 / s,
                    iy - 1.0 / s,
                    icon_w + 2.0 / s,
                    icon_h + 2.0 / s,
                    Rgba::new(22, 16, 10, 235),
                );
                let col = slot % TOWN_MAP_ICON_STRIP_COLS;
                let row = slot / TOWN_MAP_ICON_STRIP_COLS;
                c.draw_image(
                    tm,
                    100 + col * 20,
                    600 + row * 20,
                    15,
                    15,
                    ix,
                    iy,
                    icon_w,
                    icon_h,
                    false,
                    1.0,
                    0.0,
                );
            };

            for pin in OUTER_REGION_TOWN_MAP_NPCS {
                draw_portrait(c, pin.slot, pin.x, pin.y);
            }

            const OPEN_ZONES: [TownZone; 6] = [
                TownZone::SeriaRoom,
                TownZone::Alley,
                TownZone::Plaza,
                TownZone::SouthPlaza,
                TownZone::WestCoast,
                TownZone::WestCoastNorth,
            ];
            for zone in OPEN_ZONES {
                for npc in core_rs::town::town_npcs_for_zone(zone) {
                    let Some(slot) = town_map_npc_icon_slot(npc.id) else {
                        continue;
                    };
                    let (nx, ny) = town_map_marker_native_pos(zone, npc.x);
                    draw_portrait(c, slot, nx, ny);
                }
            }
        }

        // 3. Player's native blue location marker (pulse ring + cyan glow + blue pin)
        let (px_n, py_n) = town_map_marker_native_pos(current_zone, player_x);
        if tm.height() >= 648 {
            // Cyan pulse ring (44x44 at 48, 600)
            c.draw_image(
                tm,
                48,
                600,
                44,
                44,
                nx_to_vx(px_n - 22.0),
                ny_to_vy(py_n - 22.0),
                44.0 / s,
                44.0 / s,
                false,
                0.85,
                0.0,
            );
            // Cyan glow (24x30 at 16, 600)
            c.draw_image(
                tm,
                16,
                600,
                24,
                30,
                nx_to_vx(px_n - 12.0),
                ny_to_vy(py_n - 16.0),
                24.0 / s,
                30.0 / s,
                false,
                0.95,
                0.0,
            );
            // Native blue pin (10x16 at 0, 600)
            c.draw_image(
                tm,
                0,
                600,
                10,
                16,
                nx_to_vx(px_n - 5.0),
                ny_to_vy(py_n - 10.0),
                10.0 / s,
                16.0 / s,
                false,
                1.0,
                0.0,
            );
        } else {
            let px = nx_to_vx(px_n);
            let py = ny_to_vy(py_n);
            c.fill_ellipse(px, py, 9.0, 9.0, Rgba::new(40, 210, 255, 160));
            c.fill_ellipse(px, py, 4.5, 6.5, Rgba::new(56, 178, 255, 255));
        }
    }

    // Subtle right-aligned hint in the native top bar (clear of Town Map badge & icons)
    c.fill_text(
        "阿拉德大陆 · 按 N / Esc 关闭",
        nx_to_vx(788.0),
        ny_to_vy(19.0),
        10.5,
        Rgba::new(246, 224, 156, 235),
        TextAlign::Right,
        Some(Rgba::new(0, 0, 0, 235)),
    );
}

#[cfg(test)]
mod town_map_tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn test_town_map_has_no_duplicate_unique_npc_portraits_and_includes_robato() {
        let mut seen_unique_slots = HashSet::new();
        for pin in OUTER_REGION_TOWN_MAP_NPCS {
            if pin.slot != 0 {
                assert!(
                    seen_unique_slots.insert(pin.slot),
                    "duplicate static outer-region NPC slot {} on Town Map",
                    pin.slot
                );
            }
        }
        const OPEN_ZONES: [TownZone; 6] = [
            TownZone::SeriaRoom,
            TownZone::Alley,
            TownZone::Plaza,
            TownZone::SouthPlaza,
            TownZone::WestCoast,
            TownZone::WestCoastNorth,
        ];
        for zone in OPEN_ZONES {
            for npc in core_rs::town::town_npcs_for_zone(zone) {
                if let Some(slot) = town_map_npc_icon_slot(npc.id) {
                    if slot != 0 {
                        assert!(
                            seen_unique_slots.insert(slot),
                            "NPC '{}' (slot {}) duplicated between static outer-region and dynamic open-zone Town Map pins",
                            npc.id,
                            slot
                        );
                    }
                }
            }
        }
        assert!(
            seen_unique_slots.contains(&22),
            "Robato (洛巴特) must be pinned on the Town Map (Palace)"
        );
        assert!(
            seen_unique_slots.contains(&10),
            "Shusia (索西雅) must be pinned on the Town Map (Moonlight Tavern)"
        );
        assert!(
            seen_unique_slots.contains(&8),
            "Shylock (夏洛克) must be pinned on the Town Map (Storm Pass approach)"
        );

        // Verify Plaza NPC portraits do not overlap (minimum 16px horizontal separation for 15px portraits)
        let plaza_xs: Vec<(&str, f32)> = core_rs::town::town_npcs_for_zone(TownZone::Plaza)
            .iter()
            .map(|n| (n.id, town_map_marker_native_pos(TownZone::Plaza, n.x).0))
            .collect();
        for pair in plaza_xs.windows(2) {
            let gap = (pair[1].1 - pair[0].1).abs();
            assert!(
                gap >= 16.0,
                "Plaza Town Map portraits '{}' ({:.1}) and '{}' ({:.1}) overlap (gap={:.1}px)",
                pair[0].0,
                pair[0].1,
                pair[1].0,
                pair[1].1,
                gap
            );
        }
    }
}
