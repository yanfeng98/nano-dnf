//! Headless render tests for reworked `十字斩` (`crossSlash`) and `银光落刃` (`silverFall`):
//! - Native `.NPK` `silverFall` skill icon at slot 18 (`skills.png` & `skills-disabled.png`)
//! - Native `.NPK` `cross-slash-vfx.png` (slash arcs, crisp red blood cross, launched blood wave)
//! - Native `.NPK` `silver-fall-vfx.png` (aerial downward blade streak, landing circular shockwave)
//! - Visible world rendering of `crossSlash` opener blood cross, `crossSlash` wave projectile,
//!   and `silverFall` aerial plunge + landing `silverShockwave`.

use core_rs::{
    create_state, step, CreateStateOptions, Input, ARENA_GROUND_Y, ARENA_HEIGHT, ARENA_WIDTH,
    TABLES,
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
