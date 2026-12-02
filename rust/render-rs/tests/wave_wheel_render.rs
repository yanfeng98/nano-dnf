//! Headless render tests for `裂波斩` (`waveWheelSlasher`):
//! - Native `.NPK` skill icon (slot 17 in `skills.png` & `skills-disabled.png`)
//! - Native `.NPK` Slayer body (`wave-wheel-body.png`) & rotating wave wheel VFX (`wave-wheel-vfx.png`)
//! - Classic 2-row 12-slot HUD renders the `Q` slot icon & world renders the rotating wave wheel VFX.

use core_rs::{
    create_state, CreateStateOptions, ARENA_GROUND_Y, ARENA_HEIGHT, ARENA_WIDTH, TABLES,
};
use render_rs::{render, Canvas, GlyphCache, MapMode, ProgressPanelKind, RenderMeta, SpriteStore};
use std::path::PathBuf;
use tiny_skia::Pixmap;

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

#[test]
fn wave_wheel_native_npk_assets_loaded_and_non_empty() {
    let sprites = SpriteStore::load_from_root(&repo_root());

    let idx = TABLES
        .skill_order
        .iter()
        .position(|s| s == "waveWheelSlasher")
        .expect("waveWheelSlasher in SKILL_ORDER") as u32;

    let skills = sprites.get("skills").expect("skills.png loaded");
    assert!(
        skills.width() >= (idx + 1) * 32,
        "skills.png must include slot {idx}"
    );
    assert!(
        count_opaque_in_rect(skills, idx * 32, 0, 32, 32) > 400,
        "waveWheelSlasher active icon must be non-empty"
    );

    let dis = sprites
        .get("skillsDisabled")
        .expect("skills-disabled.png loaded");
    assert!(
        dis.width() >= (idx + 1) * 32,
        "skills-disabled.png must include slot {idx}"
    );
    assert!(
        count_opaque_in_rect(dis, idx * 32, 0, 32, 32) > 400,
        "waveWheelSlasher cooldown icon must be non-empty"
    );

    let body = sprites
        .get("waveWheelBody")
        .expect("wave-wheel-body.png loaded");
    assert_eq!(body.width(), 11 * 208);
    assert_eq!(body.height(), 176);
    assert!(count_opaque_in_rect(body, 0, 0, 208, 176) > 500);
    assert!(count_opaque_in_rect(body, 6 * 208, 0, 208, 176) > 500);

    let vfx = sprites
        .get("waveWheelVfx")
        .expect("wave-wheel-vfx.png loaded");
    assert_eq!(vfx.width(), 10 * 256);
    assert_eq!(vfx.height(), 3 * 256);
    // Forward slash (row 0 col 0) and rotating wave wheel (row 1 col 4)
    assert!(count_opaque_in_rect(vfx, 0, 0, 256, 256) > 500);
    assert!(count_opaque_in_rect(vfx, 4 * 256, 256, 256, 256) > 500);
}

#[test]
fn wave_wheel_vfx_and_q_slot_icon_render_visibly() {
    let sprites = SpriteStore::load_from_root(&repo_root());
    let mut state = create_state(&CreateStateOptions {
        stage: Some("sunderlandpoison"),
        ..Default::default()
    });
    state.transition = 0.0;
    state.enemies.clear();
    state.player.x = 320.0;
    state.player.y = ARENA_GROUND_Y;
    state.player.z = 0.0;
    state.player.facing = 1;
    state.player.on_ground = true;

    let valid: Vec<&str> = TABLES.skill_order.iter().map(|s| s.as_str()).collect();
    let loadout = loadout_rs::create(&valid, Some("sunderlandpoison"));
    assert_eq!(loadout[6].as_deref(), Some("waveWheelSlasher"));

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
    let mut idle_pix = Pixmap::new(ARENA_WIDTH as u32, ARENA_HEIGHT as u32).expect("pixmap");
    {
        let mut c = Canvas::new(&mut idle_pix, &mut fonts);
        render(&mut c, &state, &sprites, &meta);
    }

    // Active wave wheel grab-spin frame
    state.player.skill_id = Some("waveWheelSlasher".to_string());
    state.player.skill_timer = 0.45;
    state.player.wave_wheel_phase = 1;
    state.player.wave_wheel_elapsed = 0.25;
    let mut active_pix = Pixmap::new(ARENA_WIDTH as u32, ARENA_HEIGHT as u32).expect("pixmap");
    {
        let mut c = Canvas::new(&mut active_pix, &mut fonts);
        render(&mut c, &state, &sprites, &meta);
    }

    let mut diff_pixels = 0usize;
    for (a, b) in idle_pix
        .data()
        .chunks_exact(4)
        .zip(active_pix.data().chunks_exact(4))
    {
        let d = (a[0] as i32 - b[0] as i32).abs()
            + (a[1] as i32 - b[1] as i32).abs()
            + (a[2] as i32 - b[2] as i32).abs();
        if d > 24 {
            diff_pixels += 1;
        }
    }
    assert!(
        diff_pixels > 2000,
        "rotating wave wheel VFX + Slayer grab pose must visibly render (diff_pixels={diff_pixels})"
    );
}
