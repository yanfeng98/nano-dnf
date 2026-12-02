//! Headless render tests for `猛毒雷鸣废墟` (`sunderlandpoison`) monster
//! `.NPK` sprites, equipment overlays, and target-panel labels (Ticket #16).
//!
//! Seams under test:
//! - `render_rs::SpriteStore` + `render_rs::world::draw_enemy` + `render_rs::combat_info::draw_target_panel`

use core_rs::create_state;
use core_rs::enemy::create_enemy;
use core_rs::types::{CreateStateOptions, TargetState};
use render_rs::combat_info::draw_target_panel;
use render_rs::world::draw_enemy;
use render_rs::{Canvas, GlyphCache, SpriteStore, RENDER_HEIGHT, RENDER_WIDTH};
use std::path::{Path, PathBuf};
use tiny_skia::Pixmap;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("rust dir")
        .parent()
        .expect("repo root")
        .to_path_buf()
}

fn load_test_fonts(root: &Path) -> GlyphCache {
    let candidates = [
        root.join("assets/font.ttf"),
        PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"),
        PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Medium.ttc"),
        PathBuf::from("/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"),
        PathBuf::from("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf"),
    ];
    let blobs: Vec<Vec<u8>> = candidates
        .into_iter()
        .filter_map(|p| std::fs::read(p).ok())
        .collect();
    let refs: Vec<&[u8]> = blobs.iter().map(Vec::as_slice).collect();
    GlyphCache::from_font_blobs(&refs)
}

fn diff_pixels(a: &Pixmap, b: &Pixmap) -> usize {
    a.data()
        .chunks_exact(4)
        .zip(b.data().chunks_exact(4))
        .filter(|(p, q)| p != q)
        .count()
}

#[test]
fn sunderlandpoison_goblins_use_distinct_native_npk_equipment_and_labels() {
    let root = repo_root();
    let sprites = SpriteStore::load_from_root(&root);
    let mut fonts = load_test_fonts(&root);

    // 1. throwerReference (`投掷十夫长`) must include native stone basket (`acc2.img`) behind body6.
    // Anchor in 360x420 cell is (180, 260); facing right, the basket sits behind the upper back
    // at x in [140..170], y in [180..235].
    let thrower_sheet = sprites
        .get("throwerReference")
        .expect("assets/thrower-reference.png must be registered as `throwerReference`");
    let mut basket_opaque = 0usize;
    let mut basket_grey_stones = 0usize;
    let tw = thrower_sheet.width();
    let tdata = thrower_sheet.data();
    for y in 180..235u32 {
        for x in 140..170u32 {
            let idx = ((y * tw + x) * 4) as usize;
            let (r, g, b, a) = (tdata[idx], tdata[idx + 1], tdata[idx + 2], tdata[idx + 3]);
            if a > 32 {
                basket_opaque += 1;
                // Grey stones in top of basket have balanced neutral RGB
                let max_c = r.max(g).max(b);
                let min_c = r.min(g).min(b);
                if max_c >= 70 && max_c - min_c <= 28 {
                    basket_grey_stones += 1;
                }
            }
        }
    }
    assert!(
        basket_opaque >= 250,
        "throwerElite must bake native acc2.img stone basket behind back (found only {basket_opaque} opaque px)"
    );
    assert!(
        basket_grey_stones >= 40,
        "throwerElite stone basket must contain grey stones from acc2.img (found only {basket_grey_stones} px)"
    );

    // 2. goblinBlue (`青哥布林`, monsters.png row 6) must carry SeaGab native equipment
    // (including purple hair `hcc2.img` near head y in [180..215]).
    let monsters_sheet = sprites
        .get("monsters")
        .expect("assets/monsters.png must be registered as `monsters`");
    let mw = monsters_sheet.width();
    let mdata = monsters_sheet.data();
    let row6_y = 6 * 420u32;
    let mut purple_hair_px = 0usize;
    for y in (row6_y + 180)..(row6_y + 215) {
        for x in 155..205u32 {
            let idx = ((y * mw + x) * 4) as usize;
            let (r, g, b, a) = (mdata[idx], mdata[idx + 1], mdata[idx + 2], mdata[idx + 3]);
            if a > 32 && r >= 65 && b >= 85 && g.saturating_add(20) < r.min(b) {
                purple_hair_px += 1;
            }
        }
    }
    assert!(
        purple_hair_px >= 15,
        "goblinBlue must bake SeaGab native equipment including purple hair hcc2.img (found {purple_hair_px} px)"
    );

    // 3. Render throwerElite, goblinBlue, and frostGoblin via draw_enemy and assert pairwise distinctness.
    let mut state = create_state(&CreateStateOptions {
        stage: Some("sunderlandpoison"),
        seed: Some(20260916),
        ..Default::default()
    });
    let mut thrower = create_enemy(&mut state, "throwerElite", 400.0, 20.0, Some(10), None);
    let mut blue = create_enemy(&mut state, "goblinBlue", 400.0, 20.0, Some(6), None);
    let mut frost = create_enemy(&mut state, "frostGoblin", 400.0, 20.0, Some(9), None);
    thrower.facing = 1;
    blue.facing = 1;
    frost.facing = 1;

    let render_one = |enemy: &core_rs::types::Enemy, fonts: &mut GlyphCache| -> Pixmap {
        let mut pm = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        let mut canvas = Canvas::new(&mut pm, fonts);
        draw_enemy(&mut canvas, &state, enemy, &sprites);
        pm
    };

    let pm_thrower = render_one(&thrower, &mut fonts);
    let pm_blue = render_one(&blue, &mut fonts);
    let pm_frost = render_one(&frost, &mut fonts);

    assert!(
        diff_pixels(&pm_thrower, &pm_blue) > 1500,
        "throwerElite and goblinBlue must render distinct sprites"
    );
    assert!(
        diff_pixels(&pm_blue, &pm_frost) > 1200,
        "goblinBlue (SeaGab) and frostGoblin (FlagSeaGab) must render distinct sprites"
    );
    assert!(
        diff_pixels(&pm_thrower, &pm_frost) > 1500,
        "throwerElite and frostGoblin must render distinct sprites"
    );

    // 4. Target panel for frostGoblin (`冰霜哥布林`) must differ from goblinBlue (`青哥布林`).
    let render_target = |enemy: core_rs::types::Enemy, fonts: &mut GlyphCache| -> Pixmap {
        let mut st = state.clone();
        st.target = Some(TargetState {
            enemy,
            dying: 0.0,
            share: 1.0,
            ghost: None,
        });
        let mut pm = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        let mut canvas = Canvas::new(&mut pm, fonts);
        draw_target_panel(&mut canvas, &st, &sprites);
        pm
    };
    let hud_blue = render_target(blue, &mut fonts);
    let hud_frost = render_target(frost, &mut fonts);
    assert!(
        diff_pixels(&hud_blue, &hud_frost) > 150,
        "frostGoblin target panel (`冰霜哥布林` + MonsterFace #8) must differ from goblinBlue (`青哥布林` + MonsterFace #7)"
    );
}
