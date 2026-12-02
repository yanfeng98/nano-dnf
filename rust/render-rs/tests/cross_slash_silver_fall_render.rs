//! Headless render tests for reworked `十字斩` (`crossSlash`) and `银光落刃` (`silverFall`):
//! - Native `.NPK` `silverFall` skill icon at slot 18 (`skills.png` & `skills-disabled.png`)
//! - Native `.NPK` `cross-slash-vfx.png` (slash arcs, crisp red blood cross, launched blood wave)
//! - Native `.NPK` `silver-fall-vfx.png` (aerial downward blade streak, landing circular shockwave)
//! - Visible world rendering of `crossSlash` opener blood cross, `crossSlash` wave projectile,
//!   and `silverFall` aerial plunge + landing `silverShockwave`.

use core_rs::{
    create_state, step, CreateStateOptions, Input, ARENA_GROUND_Y, ARENA_HEIGHT, ARENA_WIDTH,
    CAMERA_ZOOM, DEPTH_SCALE, TABLES, VIEW_LEFT,
};
use render_rs::{render, Canvas, GlyphCache, MapMode, ProgressPanelKind, RenderMeta, SpriteStore};
use std::path::PathBuf;
use tiny_skia::Pixmap;

const DT: f64 = 1.0 / 60.0;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

fn count_opaque_in_rect(pix: &Pixmap, x0: u32, y0: u32, w: u32, h: u32) -> usize {
    let mut n = 0usize;
    let pw = pix.width();
    let data = pix.data();
    for y in y0..(y0 + h).min(pix.height()) {
        for x in x0..(x0 + w).min(pw) {
            if data[((y * pw + x) * 4 + 3) as usize] > 16 {
                n += 1;
            }
        }
    }
    n
}

fn diff_pixel_count(a: &Pixmap, b: &Pixmap) -> usize {
    a.data()
        .chunks_exact(4)
        .zip(b.data().chunks_exact(4))
        .filter(|(p, q)| {
            (p[0] as i32 - q[0] as i32).abs()
                + (p[1] as i32 - q[1] as i32).abs()
                + (p[2] as i32 - q[2] as i32).abs()
                > 36
        })
        .count()
}

fn render_frame(state: &core_rs::State, sprites: &SpriteStore) -> Pixmap {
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
    let mut fonts = GlyphCache::new(None);
    let mut pix = Pixmap::new(ARENA_WIDTH as u32, ARENA_HEIGHT as u32).expect("pixmap");
    {
        let mut c = Canvas::new(&mut pix, &mut fonts);
        render(&mut c, state, sprites, &meta);
    }
    pix
}

#[test]
fn cross_slash_and_silver_fall_npk_assets_loaded_and_non_empty() {
    let sprites = SpriteStore::load_from_root(&repo_root());

    let idx = TABLES
        .skill_order
        .iter()
        .position(|s| s == "silverFall")
        .expect("silverFall in SKILL_ORDER") as u32;

    let skills = sprites.get("skills").expect("skills.png loaded");
    assert!(skills.width() >= (idx + 1) * 32);
    assert!(
        count_opaque_in_rect(skills, idx * 32, 0, 32, 32) > 400,
        "silverFall active icon must be non-empty"
    );

    let dis = sprites
        .get("skillsDisabled")
        .expect("skills-disabled.png loaded");
    assert!(dis.width() >= (idx + 1) * 32);
    assert!(
        count_opaque_in_rect(dis, idx * 32, 0, 32, 32) > 400,
        "silverFall disabled icon must be non-empty"
    );

    let cs = sprites
        .get("crossSlashVfx")
        .expect("cross-slash-vfx.png loaded");
    assert_eq!(cs.width(), 11 * 256);
    assert_eq!(cs.height(), 3 * 256);
    // Slash arc (row 0), blood cross (row 1 col 6), wave projectile (row 2 col 0)
    assert!(count_opaque_in_rect(cs, 256, 0, 256, 256) > 300);
    assert!(count_opaque_in_rect(cs, 6 * 256, 256, 256, 256) > 800);
    assert!(count_opaque_in_rect(cs, 0, 2 * 256, 256, 256) > 600);

    let sf = sprites
        .get("silverFallVfx")
        .expect("silver-fall-vfx.png loaded");
    assert_eq!(sf.width(), 5 * 512);
    assert_eq!(sf.height(), 2 * 256);
    // Aerial hold streak (row 0 col 0), landing flash (row 0 col 1), ground shockwave (row 1 col 2)
    assert!(count_opaque_in_rect(sf, 0, 0, 256, 256) > 500);
    assert!(count_opaque_in_rect(sf, 256, 0, 256, 256) > 500);
    assert!(count_opaque_in_rect(sf, 2 * 512, 256, 512, 256) > 2000);
}

#[test]
fn cross_slash_blood_cross_and_silver_fall_shockwave_render_visibly() {
    let sprites = SpriteStore::load_from_root(&repo_root());
    let mut base = create_state(&CreateStateOptions {
        stage: Some("sunderlandpoison"),
        ..Default::default()
    });
    base.transition = 0.0;
    base.enemies.clear();
    base.props.clear();
    base.player.x = 340.0;
    base.player.y = ARENA_GROUND_Y;
    base.player.z = 50.0;
    base.player.facing = 1;
    base.player.on_ground = true;
    base.player.mp = base.player.max_mp;

    let idle_pix = render_frame(&base, &sprites);

    // 1. crossSlash opener renders bright red blood cross in front of player
    let mut cs_state = base.clone();
    let mut inp = Input::default();
    inp.set_skill("crossSlash", true);
    step(&mut cs_state, &inp, Some(DT));
    let idle = Input::default();
    for _ in 0..16 {
        step(&mut cs_state, &idle, Some(DT));
    }
    assert_eq!(cs_state.player.skill_id.as_deref(), Some("crossSlash"));
    let cs_pix = render_frame(&cs_state, &sprites);
    let cs_diff = diff_pixel_count(&idle_pix, &cs_pix);
    assert!(
        cs_diff > 1500,
        "crossSlash opener blood-cross VFX must render visibly (diff={cs_diff})"
    );

    // 2. silverFall landing renders circular silverShockwave on the ground
    let mut sf_state = base.clone();
    sf_state.player.on_ground = false;
    sf_state.player.y = ARENA_GROUND_Y - 115.0;
    let mut sf_inp = Input::default();
    sf_inp.set_skill("silverFall", true);
    step(&mut sf_state, &sf_inp, Some(DT));
    for _ in 0..12 {
        step(&mut sf_state, &idle, Some(DT));
        if sf_state.effects.iter().any(|e| e.kind == "silverShockwave") {
            break;
        }
    }
    assert!(
        sf_state.effects.iter().any(|e| e.kind == "silverShockwave"),
        "silverFall must spawn silverShockwave effect on landing"
    );
    let sf_pix = render_frame(&sf_state, &sprites);
    let sf_diff = diff_pixel_count(&idle_pix, &sf_pix);
    assert!(
        sf_diff > 2500,
        "silverFall landing circular silver shockwave must render visibly (diff={sf_diff})"
    );
}

fn world_to_screen(state: &core_rs::State, wx: f32, wy: f32) -> (f32, f32) {
    let zoom = CAMERA_ZOOM as f32;
    let ground_y = ARENA_GROUND_Y as f32;
    let sx = VIEW_LEFT as f32 + (wx - state.camera_x as f32) * zoom;
    let sy = ground_y + (wy - state.camera_y as f32 - ground_y) * zoom;
    (sx, sy)
}

#[test]
fn silver_fall_airborne_immediately_enters_downward_blade_plunge_pose() {
    let sprites = SpriteStore::load_from_root(&repo_root());
    let mut base = create_state(&CreateStateOptions {
        stage: Some("sunderlandpoison"),
        ..Default::default()
    });
    base.transition = 0.0;
    base.enemies.clear();
    base.props.clear();
    base.player.x = 340.0;
    base.player.z = 50.0;
    base.player.facing = 1;
    base.player.mp = base.player.max_mp;

    // Background reference with player parked far away so camera stays identical
    let mut bg = base.clone();
    bg.player.x = 340.0;
    bg.player.y = ARENA_GROUND_Y - 115.0;
    bg.player.on_ground = false;
    let mut sf_state = bg.clone();
    let mut sf_inp = Input::default();
    sf_inp.set_skill("silverFall", true);
    step(&mut sf_state, &sf_inp, Some(DT));
    assert_eq!(sf_state.player.skill_id.as_deref(), Some("silverFall"));
    assert!(
        !sf_state.player.silver_fall_landed,
        "must still be airborne on frame 1 of plunge"
    );

    // Move bg player off-screen horizontally while keeping the exact same camera_x/y
    bg.camera_x = sf_state.camera_x;
    bg.camera_y = sf_state.camera_y;
    bg.player.x = -500.0;

    let bg_pix = render_frame(&bg, &sprites);
    let sf_pix = render_frame(&sf_state, &sprites);

    // Front-below blade plunge zone (facing right): sword & downward slash arc extend down-right
    // from player's waist/legs toward the ground in front of him.
    let feet_y = (sf_state.player.y - sf_state.player.z * DEPTH_SCALE) as f32;
    let (x0, y0) = world_to_screen(&sf_state, sf_state.player.x as f32 + 16.0, feet_y - 26.0);
    let (x1, y1) = world_to_screen(&sf_state, sf_state.player.x as f32 + 68.0, feet_y + 18.0);
    let rx0 = (x0.floor().max(0.0) as u32).min(sf_pix.width() - 1);
    let ry0 = (y0.floor().max(0.0) as u32).min(sf_pix.height() - 1);
    let rx1 = (x1.ceil().max(0.0) as u32).min(sf_pix.width());
    let ry1 = (y1.ceil().max(0.0) as u32).min(sf_pix.height());

    let pw = sf_pix.width();
    let sdata = sf_pix.data();
    let bdata = bg_pix.data();
    let mut bright_blade_px = 0usize;
    for y in ry0..ry1 {
        for x in rx0..rx1 {
            let idx = ((y * pw + x) * 4) as usize;
            let dr = (sdata[idx] as i32 - bdata[idx] as i32).abs();
            let dg = (sdata[idx + 1] as i32 - bdata[idx + 1] as i32).abs();
            let db = (sdata[idx + 2] as i32 - bdata[idx + 2] as i32).abs();
            let lum =
                (sdata[idx] as u32 * 3 + sdata[idx + 1] as u32 * 6 + sdata[idx + 2] as u32) / 10;
            if dr + dg + db > 60 && lum >= 175 {
                bright_blade_px += 1;
            }
        }
    }
    assert!(
        bright_blade_px >= 120,
        "airborne silverFall must immediately render downward-angled blade & slash arc in front-below player on frame 1 (got {bright_blade_px} bright px)"
    );
}

#[test]
fn silver_fall_shockwave_is_silver_white_and_visual_edge_matches_hitbox_radius() {
    let sprites = SpriteStore::load_from_root(&repo_root());
    let sf = sprites
        .get("silverFallVfx")
        .expect("silver-fall-vfx.png loaded");

    // 1. Native shockwave & plunge VFX cells must be crisp silver-white (no rainbow magenta/orange)
    let check_silver_cell = |label: &str, x0: u32, y0: u32, w: u32, h: u32| {
        let pw = sf.width();
        let data = sf.data();
        let mut sat_sum = 0.0f64;
        let mut count = 0usize;
        for y in y0..(y0 + h) {
            for x in x0..(x0 + w) {
                let idx = ((y * pw + x) * 4) as usize;
                let a = data[idx + 3];
                if a > 24 {
                    // tiny-skia Pixmap stores premultiplied RGBA; unpremultiply to inspect true chroma
                    let af = f64::from(a) / 255.0;
                    let r = (f64::from(data[idx]) / af).min(255.0);
                    let g = (f64::from(data[idx + 1]) / af).min(255.0);
                    let b = (f64::from(data[idx + 2]) / af).min(255.0);
                    let sat = r.max(g).max(b) - r.min(g).min(b);
                    sat_sum += sat;
                    count += 1;
                }
            }
        }
        assert!(count > 300, "{label} must be non-empty (count={count})");
        let mean_sat = sat_sum / count as f64;
        assert!(
            mean_sat < 32.0,
            "{label} must be crisp silver-white rather than rainbow/magenta (mean_sat={mean_sat:.1})"
        );
    };
    check_silver_cell("hold", 0, 0, 256, 256);
    check_silver_cell("wave_u0", 256, 0, 256, 256);
    check_silver_cell("wave_u1", 512, 0, 256, 256);
    for col in 0..5u32 {
        check_silver_cell(&format!("wave_d{col}"), col * 512, 256, 512, 256);
    }

    // 2. Rendered ground shockwave at peak expansion (wave_d3, elapsed_ratio ~ 0.65)
    //    must scale with jump height and match the actual AoE hitbox radius in world space.
    let measure_shockwave_ring = |height: f64| -> (f32, f32, f32) {
        let mut s = create_state(&CreateStateOptions {
            stage: Some("sunderlandpoison"),
            ..Default::default()
        });
        s.transition = 0.0;
        s.enemies.clear();
        s.props.clear();
        s.player.x = 340.0;
        s.player.y = ARENA_GROUND_Y - height;
        s.player.z = 50.0;
        s.player.facing = 1;
        s.player.on_ground = false;
        s.player.mp = s.player.max_mp;

        let mut sf_inp = Input::default();
        sf_inp.set_skill("silverFall", true);
        let idle = Input::default();
        step(&mut s, &sf_inp, Some(DT));
        for _ in 0..30 {
            step(&mut s, &idle, Some(DT));
            if s.effects.iter().any(|e| e.kind == "silverShockwave") {
                break;
            }
        }
        let eff_radius = s
            .effects
            .iter()
            .find(|e| e.kind == "silverShockwave")
            .expect("silverShockwave spawned")
            .radius as f32;

        // Advance shockwave to peak ground ring frame (col 3: elapsed_ratio = 0.65)
        if let Some(eff) = s.effects.iter_mut().find(|e| e.kind == "silverShockwave") {
            eff.life = eff.max_life * 0.35;
        }
        // Build clean reference without the shockwave effect
        let mut bg = s.clone();
        bg.effects.retain(|e| e.kind != "silverShockwave");

        let bg_pix = render_frame(&bg, &sprites);
        let sw_pix = render_frame(&s, &sprites);

        let floor_world_y = (ARENA_GROUND_Y - s.player.z * DEPTH_SCALE) as f32;
        let (cx, cy) = world_to_screen(&s, s.player.x as f32, floor_world_y);
        let pw = sw_pix.width();
        let ph = sw_pix.height();
        let sdata = sw_pix.data();
        let bdata = bg_pix.data();

        let mut max_dx_screen = 0.0f32;
        let mut max_dy_screen = 0.0f32;
        for y in 0..ph {
            for x in 0..pw {
                let idx = ((y * pw + x) * 4) as usize;
                let diff = (sdata[idx] as i32 - bdata[idx] as i32).abs()
                    + (sdata[idx + 1] as i32 - bdata[idx + 1] as i32).abs()
                    + (sdata[idx + 2] as i32 - bdata[idx + 2] as i32).abs();
                if diff > 90 {
                    let dx = (x as f32 - cx).abs();
                    let dy = (y as f32 - cy).abs();
                    if dy < 90.0 {
                        max_dx_screen = max_dx_screen.max(dx);
                        max_dy_screen = max_dy_screen.max(dy);
                    }
                }
            }
        }
        let vis_world_r = max_dx_screen / CAMERA_ZOOM as f32;
        let vis_world_half_h = max_dy_screen / CAMERA_ZOOM as f32;
        (eff_radius, vis_world_r, vis_world_half_h)
    };

    let (low_r, low_vis_r, low_vis_h) = measure_shockwave_ring(24.0);
    let (high_r, high_vis_r, high_vis_h) = measure_shockwave_ring(130.0);

    assert!(
        high_vis_r > low_vis_r + 25.0,
        "high-jump visual shockwave radius must scale larger than low-hop (high={high_vis_r:.1} vs low={low_vis_r:.1})"
    );
    assert!(
        (low_vis_r - low_r).abs() <= 16.0,
        "low-hop visual shockwave radius ({low_vis_r:.1}) must match AoE hitbox radius ({low_r:.1})"
    );
    assert!(
        (high_vis_r - high_r).abs() <= 16.0,
        "high-jump visual shockwave radius ({high_vis_r:.1}) must match AoE hitbox radius ({high_r:.1})"
    );
    // Ground-hugging perspective ellipse height (should stay close to r * DEPTH_SCALE, not a huge saucer)
    let high_expected_h = high_r * DEPTH_SCALE as f32;
    assert!(
        high_vis_h <= high_expected_h * 1.45 && low_vis_h <= low_r * DEPTH_SCALE as f32 * 1.45,
        "ground shockwave must hug the floor plane (high_h={high_vis_h:.1} vs expected~{high_expected_h:.1}, low_h={low_vis_h:.1})"
    );
}
