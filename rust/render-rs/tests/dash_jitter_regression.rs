//! Regression tests for Ticket T6 (#28): dungeon dash (105–112) & normal walk (180–187)
//! frame-to-frame anchor continuity (left & right facing) and camera follow smoothness.

use core_rs::{
    create_state, step, CreateStateOptions, Input, ARENA_GROUND_Y, ARENA_HEIGHT, ARENA_WIDTH, DT,
    TABLES,
};
use render_rs::{render, Canvas, GlyphCache, MapMode, ProgressPanelKind, RenderMeta, SpriteStore};
use std::path::PathBuf;
use tiny_skia::Pixmap;

const CELL_W: u32 = 208;
const CELL_H: u32 = 176;
const RUN_ROW: u32 = 1;
const WALK_ROW: u32 = 12;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

/// Compute (torso_cx, torso_cy, max_y) for a 208x176 cell in a slayer sprite sheet.
fn cell_torso_centroid(sheet: &Pixmap, row: u32, col: u32) -> (f64, f64, u32) {
    let pw = sheet.width();
    let data = sheet.data();
    let x0 = col * CELL_W;
    let y0 = row * CELL_H;
    let mut sum_x = 0.0f64;
    let mut sum_y = 0.0f64;
    let mut count = 0usize;
    let mut max_y = 0u32;
    for dy in 0..CELL_H {
        for dx in 0..CELL_W {
            let idx = (((y0 + dy) * pw + (x0 + dx)) * 4) as usize;
            if data[idx + 3] > 24 {
                max_y = max_y.max(dy);
                if (80..140).contains(&dy) {
                    sum_x += f64::from(dx);
                    sum_y += f64::from(dy);
                    count += 1;
                }
            }
        }
    }
    assert!(
        count > 50,
        "cell ({row},{col}) has too few opaque torso pixels ({count})"
    );
    (sum_x / count as f64, sum_y / count as f64, max_y)
}

fn span(vals: &[f64]) -> f64 {
    let min = vals.iter().copied().fold(f64::INFINITY, f64::min);
    let max = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    max - min
}

fn max_adjacent_delta(vals: &[f64]) -> f64 {
    let n = vals.len();
    let mut best = 0.0f64;
    for i in 0..n {
        let next = (i + 1) % n;
        best = best.max((vals[next] - vals[i]).abs());
    }
    best
}

#[test]
fn slayer_sheets_run_and_walk_rows_have_stable_frame_anchors() {
    let store = SpriteStore::load_from_root(&repo_root());
    for weapon in ["none", "katana", "shortsword", "greatsword"] {
        let sheet = store
            .slayer_sheet(weapon, false)
            .unwrap_or_else(|| panic!("slayer sheet for weapon={weapon} must load"));

        // 8-frame dash cycle (DNF frames 105..112, row 1)
        let mut run_xs = Vec::with_capacity(8);
        let mut run_ys = Vec::with_capacity(8);
        for col in 0..8 {
            let (cx, cy, _max_y) = cell_torso_centroid(sheet, RUN_ROW, col);
            run_xs.push(cx);
            run_ys.push(cy);
        }
        let run_x_span = span(&run_xs);
        let run_y_span = span(&run_ys);
        let run_x_step = max_adjacent_delta(&run_xs);
        assert!(
            run_x_span <= 8.0,
            "weapon={weapon} run row torso X jitters across 8 frames: span={run_x_span:.1}px > 8.0px (xs={run_xs:?})"
        );
        assert!(
            run_x_step <= 5.0,
            "weapon={weapon} run row frame-to-frame torso X jump too large: max_step={run_x_step:.1}px > 5.0px (xs={run_xs:?})"
        );
        assert!(
            run_y_span <= 4.0,
            "weapon={weapon} run row torso Y jitters across 8 frames: span={run_y_span:.1}px > 4.0px (ys={run_ys:?})"
        );

        // 8-frame normal walk cycle (DNF frames 180..187, row 12)
        let mut walk_xs = Vec::with_capacity(8);
        let mut walk_ys = Vec::with_capacity(8);
        for col in 0..8 {
            let (cx, cy, _max_y) = cell_torso_centroid(sheet, WALK_ROW, col);
            walk_xs.push(cx);
            walk_ys.push(cy);
        }
        let walk_x_span = span(&walk_xs);
        let walk_y_span = span(&walk_ys);
        let walk_x_step = max_adjacent_delta(&walk_xs);
        assert!(
            walk_x_span <= 6.0,
            "weapon={weapon} walk row torso X jitters across 8 frames: span={walk_x_span:.1}px > 6.0px (xs={walk_xs:?})"
        );
        assert!(
            walk_x_step <= 4.0,
            "weapon={weapon} walk row frame-to-frame torso X jump too large: max_step={walk_x_step:.1}px > 4.0px (xs={walk_xs:?})"
        );
        assert!(
            walk_y_span <= 4.0,
            "weapon={weapon} walk row torso Y jitters across 8 frames: span={walk_y_span:.1}px > 4.0px (ys={walk_ys:?})"
        );
    }
}

fn render_dungeon_frame(
    state: &core_rs::State,
    sprites: &SpriteStore,
    glyphs: &mut GlyphCache,
) -> Pixmap {
    let valid: Vec<&str> = TABLES.skill_order.iter().map(|s| s.as_str()).collect();
    let loadout = loadout_rs::create(&valid, Some("sunderlandpoison"));
    let progress = progress_rs::defaults();
    let records = records_rs::empty_store();
    let meta = RenderMeta {
        title: false,
        attract: false,
        paused: false,
        show_help: false,
        loadout: &loadout,
        loadout_open: false,
        progress_panel: ProgressPanelKind::None,
        progress: &progress,
        records: &records,
        reward: None,
        region_open: false,
        region_selected: "sunderlandpoison",
        hint: None,
        seed: state.seed,
        stage_id: &state.stage_id,
        map_mode: MapMode::default(),
        continue_hover: None,
        reward_card_hover: None,
    };
    let mut pix = Pixmap::new(ARENA_WIDTH as u32, ARENA_HEIGHT as u32).unwrap();
    let mut canvas = Canvas::new(&mut pix, glyphs);
    render(&mut canvas, state, sprites, &meta);
    pix
}

/// Measure screen-space (cx, cy) of the rendered player silhouette by diffing against a
/// baseline frame where the player stands far off-screen.
fn rendered_player_centroid(
    frame: &Pixmap,
    bg: &Pixmap,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
) -> (f64, f64) {
    let pw = frame.width();
    let fd = frame.data();
    let bd = bg.data();
    let mut sum_x = 0.0f64;
    let mut sum_y = 0.0f64;
    let mut count = 0usize;
    for y in y0..y1.min(frame.height()) {
        for x in x0..x1.min(pw) {
            let idx = ((y * pw + x) * 4) as usize;
            let dr = (i32::from(fd[idx]) - i32::from(bd[idx])).abs();
            let dg = (i32::from(fd[idx + 1]) - i32::from(bd[idx + 1])).abs();
            let db = (i32::from(fd[idx + 2]) - i32::from(bd[idx + 2])).abs();
            if dr + dg + db > 36 {
                sum_x += f64::from(x);
                sum_y += f64::from(y);
                count += 1;
            }
        }
    }
    assert!(
        count > 200,
        "expected visible player silhouette pixels in ROI ({x0},{y0})..({x1},{y1}), got {count}"
    );
    (sum_x / count as f64, sum_y / count as f64)
}

#[test]
fn rendered_dash_and_walk_cycles_are_jitter_free_both_facings() {
    let sprites = SpriteStore::load_from_root(&repo_root());
    let mut glyphs = GlyphCache::new(None);

    let mut base_state = create_state(&CreateStateOptions {
        stage: Some("sunderlandpoison"),
        ..Default::default()
    });
    base_state.transition = 0.0;
    base_state.enemies.clear();
    base_state.effects.clear();
    base_state.camera_x = 120.0;
    base_state.camera_y = 0.0;
    base_state.player.y = ARENA_GROUND_Y;
    base_state.player.z = 110.0;
    base_state.player.on_ground = true;

    // Render background with player hidden far off-screen.
    let mut bg_state = base_state.clone();
    bg_state.player.x = -2000.0;
    let bg = render_dungeon_frame(&bg_state, &sprites, &mut glyphs);

    for (mode_name, dashing, fps, max_x_span, max_x_step, max_y_span) in [
        ("dash", true, 10.5f64, 14.0f64, 8.5f64, 8.0f64),
        ("walk", false, 10.0f64, 10.0f64, 6.0f64, 8.0f64),
    ] {
        for facing in [1i32, -1i32] {
            let mut xs = Vec::with_capacity(8);
            let mut ys = Vec::with_capacity(8);
            for col in 0..8 {
                let mut st = base_state.clone();
                st.player.x = 420.0;
                st.player.facing = facing;
                st.player.dashing = dashing;
                st.player.vx = f64::from(facing) * if dashing { 300.0 } else { 190.0 };
                st.time = (f64::from(col) + 0.5) / fps;
                let frame = render_dungeon_frame(&st, &sprites, &mut glyphs);
                // ROI around player screen position, excluding bottom HUD (y < 480)
                let (cx, cy) = rendered_player_centroid(&frame, &bg, 220, 120, 680, 470);
                xs.push(cx);
                ys.push(cy);
            }
            let x_span = span(&xs);
            let y_span = span(&ys);
            let x_step = max_adjacent_delta(&xs);
            assert!(
                x_span <= max_x_span,
                "rendered {mode_name} (facing={facing}) horizontal centroid jitters: span={x_span:.1}px > {max_x_span:.1}px (xs={xs:?})"
            );
            assert!(
                x_step <= max_x_step,
                "rendered {mode_name} (facing={facing}) frame-to-frame X jump too large: step={x_step:.1}px > {max_x_step:.1}px (xs={xs:?})"
            );
            assert!(
                y_span <= max_y_span,
                "rendered {mode_name} (facing={facing}) vertical centroid jitters: span={y_span:.1}px > {max_y_span:.1}px (ys={ys:?})"
            );
        }
    }
}

#[test]
fn dungeon_walk_dash_turn_stop_and_camera_follow_are_smooth() {
    let mut state = create_state(&CreateStateOptions {
        stage: Some("sunderlandpoison"),
        ..Default::default()
    });
    state.transition = 0.0;
    state.enemies.clear();

    // 1. Walk right for 30 frames, verify constant velocity and monotonic non-oscillating camera.
    let mut prev_x = state.player.x;
    let mut prev_cam = state.camera_x;
    for _ in 0..30 {
        let inp = Input {
            right: true,
            ..Default::default()
        };
        step(&mut state, &inp, Some(DT));
        assert!(state.player.x > prev_x, "walk right must advance player.x");
        assert!(
            state.camera_x >= prev_cam - 1e-9,
            "camera_x must not oscillate backwards while walking right"
        );
        prev_x = state.player.x;
        prev_cam = state.camera_x;
    }

    // 2. Release long enough for any prior walk tap window (> 0.28s) to expire, then double-tap right.
    for _ in 0..20 {
        step(&mut state, &Input::default(), Some(DT));
    }
    step(
        &mut state,
        &Input {
            right: true,
            tap_right: 1,
            ..Default::default()
        },
        Some(DT),
    );
    step(&mut state, &Input::default(), Some(DT));
    step(
        &mut state,
        &Input {
            right: true,
            tap_right: 1,
            ..Default::default()
        },
        Some(DT),
    );
    assert!(state.player.dashing, "double-tap right must enter dash");

    // Track per-frame dx and camera_x deltas while dashing right.
    let mut dash_dxs = Vec::new();
    let mut prev_x = state.player.x;
    let mut prev_cam = state.camera_x;
    for _ in 0..24 {
        let inp = Input {
            right: true,
            ..Default::default()
        };
        step(&mut state, &inp, Some(DT));
        assert!(state.player.dashing, "holding right must sustain dash");
        let dx = state.player.x - prev_x;
        let dcam = state.camera_x - prev_cam;
        assert!(
            dcam >= -1e-9,
            "camera_x must not jump backward while dashing right (dcam={dcam})"
        );
        assert!(
            dcam <= dx + 1e-6,
            "camera_x must not overshoot player displacement (dcam={dcam}, dx={dx})"
        );
        dash_dxs.push(dx);
        prev_x = state.player.x;
        prev_cam = state.camera_x;
    }
    assert!(
        span(&dash_dxs) < 0.05,
        "dash horizontal displacement per frame should be smooth/constant: {dash_dxs:?}"
    );

    // 3. Reverse direction smoothly exits dash and turns left; releasing stops cleanly.
    step(
        &mut state,
        &Input {
            left: true,
            ..Default::default()
        },
        Some(DT),
    );
    assert!(
        !state.player.dashing,
        "reversing without double-tap exits dash"
    );
    assert_eq!(state.player.facing, -1);

    step(&mut state, &Input::default(), Some(DT));
    assert_eq!(state.player.vx, 0.0, "releasing movement stops cleanly");
}
