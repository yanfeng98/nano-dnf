use core_rs::create_state;
use core_rs::enemy::create_enemy;
use core_rs::types::{CreateStateOptions, TargetState};
use render_rs::combat_info::draw_target_panel;
use render_rs::world::{champion_affix, draw_enemy, draw_player, feet_y_player};
use render_rs::{Canvas, GlyphCache, Rgba, SpriteStore, RENDER_HEIGHT, RENDER_WIDTH};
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

fn count_pixels_in_rect<F>(pixmap: &Pixmap, x0: u32, y0: u32, x1: u32, y1: u32, pred: F) -> usize
where
    F: Fn(u8, u8, u8, u8) -> bool,
{
    let w = pixmap.width();
    let h = pixmap.height();
    let data = pixmap.data();
    let mut count = 0usize;
    for y in y0.min(h)..y1.min(h) {
        for x in x0.min(w)..x1.min(w) {
            let idx = ((y * w + x) * 4) as usize;
            if pred(data[idx], data[idx + 1], data[idx + 2], data[idx + 3]) {
                count += 1;
            }
        }
    }
    count
}

#[test]
fn lugaru_sheets_load_and_render_distinct_family_sprites_and_champion_target_bar() {
    let root = repo_root();
    let sprites = SpriteStore::load_from_root(&root);
    let mut fonts = load_test_fonts(&root);

    let lugaru_sheet = sprites
        .get("lugaruMonsters")
        .expect("assets/lugaru-monsters.png must be registered as `lugaruMonsters`");
    assert_eq!(lugaru_sheet.width(), 360 * 32);
    assert_eq!(lugaru_sheet.height(), 420 * 4);

    let curse_sheet = sprites
        .get("curseVfx")
        .expect("assets/curse-vfx.png must be registered as `curseVfx`");
    assert!(curse_sheet.width() >= 9 && curse_sheet.height() >= 9);

    let mut state = create_state(&CreateStateOptions {
        stage: Some("sunderlandpoison"),
        seed: Some(20260915),
        ..Default::default()
    });
    let siro = create_enemy(&mut state, "sirogaru", 400.0, 20.0, Some(9), None);
    let kuro = create_enemy(&mut state, "kurogaru", 400.0, 20.0, Some(9), None);
    let lug = create_enemy(&mut state, "lugaru", 400.0, 20.0, Some(8), None);
    let champ = create_enemy(&mut state, "kurogaruChampion", 400.0, 20.0, Some(9), None);

    assert_eq!(champion_affix(&champ), Some("诅咒"));

    let mut render_one = |enemy: &core_rs::types::Enemy| -> Pixmap {
        let mut pm = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        let mut c = Canvas::new(&mut pm, &mut fonts);
        c.clear(Rgba::new(10, 12, 18, 255));
        draw_enemy(&mut c, &state, enemy, &sprites);
        pm
    };

    let pm_siro = render_one(&siro);
    let pm_kuro = render_one(&kuro);
    let pm_lug = render_one(&lug);
    let pm_champ = render_one(&champ);

    assert_ne!(
        pm_siro.data(),
        pm_kuro.data(),
        "sirogaru and kurogaru must render distinct native Lugaru sprites"
    );
    assert_ne!(
        pm_kuro.data(),
        pm_lug.data(),
        "kurogaru and lugaru must render distinct native Lugaru sprites"
    );
    assert_ne!(
        pm_kuro.data(),
        pm_champ.data(),
        "kurogaruChampion must render champion aura & green name distinct from normal kurogaru"
    );

    // kurogaruChampion renders green overhead name + dark purple champion aura
    let green_name_px =
        count_pixels_in_rect(&pm_champ, 320, 0, 480, RENDER_HEIGHT, |r, g, b, _| {
            g >= 180 && g > r.saturating_add(50) && g > b.saturating_add(40)
        });
    assert!(
        green_name_px >= 10,
        "kurogaruChampion should render green-named champion overhead label (found {green_name_px} green px)"
    );

    // Target panel for kurogaruChampion renders golden champion frame + MonsterFace #13 + green name
    state.target = Some(TargetState {
        enemy: kuro.clone(),
        share: 1.0,
        ghost: None,
        dying: 0.0,
    });
    let mut pm_hud_normal = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
    {
        let mut c = Canvas::new(&mut pm_hud_normal, &mut fonts);
        c.clear(Rgba::new(10, 12, 18, 255));
        draw_target_panel(&mut c, &state, &sprites);
    }

    state.target = Some(TargetState {
        enemy: champ.clone(),
        share: 1.0,
        ghost: None,
        dying: 0.0,
    });
    let mut pm_hud_champ = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
    {
        let mut c = Canvas::new(&mut pm_hud_champ, &mut fonts);
        c.clear(Rgba::new(10, 12, 18, 255));
        draw_target_panel(&mut c, &state, &sprites);
    }
    // Champion frame differs visibly from normal frame in portrait frame region (x: 120..180, y: 40..95)
    let w = pm_hud_champ.width();
    let mut frame_diff = 0usize;
    for y in 40..95 {
        for x in 120..180 {
            let idx = ((y * w + x) * 4) as usize;
            if pm_hud_normal.data()[idx..idx + 4] != pm_hud_champ.data()[idx..idx + 4] {
                frame_diff += 1;
            }
        }
    }
    assert!(
        frame_diff >= 100,
        "kurogaruChampion target panel must render golden champion portrait frame distinct from normal frame (found {frame_diff} diff px)"
    );
    let hud_green_px = count_pixels_in_rect(&pm_hud_champ, 165, 40, 380, 85, |r, g, b, _| {
        g >= 180 && g > r.saturating_add(50) && g > b.saturating_add(40)
    });
    assert!(
        hud_green_px >= 10,
        "kurogaruChampion target panel must render green-named champion label (found {hud_green_px} green px)"
    );
}

#[test]
fn cursed_player_renders_native_overhead_curse_sigil() {
    let root = repo_root();
    let sprites = SpriteStore::load_from_root(&root);
    let mut fonts = load_test_fonts(&root);

    let mut state = create_state(&CreateStateOptions {
        stage: Some("sunderlandpoison"),
        seed: Some(20260915),
        ..Default::default()
    });
    state.player.x = 400.0;
    state.player.z = 20.0;
    state.player.curse_timer = 0.0;

    let mut pm_clean = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
    {
        let mut c = Canvas::new(&mut pm_clean, &mut fonts);
        c.clear(Rgba::new(220, 224, 232, 255));
        draw_player(&mut c, &state, &sprites);
    }

    state.player.curse_timer = 5.0;
    let mut pm_cursed = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
    {
        let mut c = Canvas::new(&mut pm_cursed, &mut fonts);
        c.clear(Rgba::new(220, 224, 232, 255));
        draw_player(&mut c, &state, &sprites);
    }

    // Count changed pixels in the overhead region above the player's head
    // (logical 960x540 maps to RENDER_WIDTH x RENDER_HEIGHT)
    let sx = RENDER_WIDTH as f32 / 960.0;
    let sy = RENDER_HEIGHT as f32 / 540.0;
    let cx = (state.player.x as f32 * sx).round() as u32;
    let cy = (feet_y_player(&state.player) * sy).round() as u32;
    let x0 = cx.saturating_sub(45);
    let x1 = (cx + 45).min(RENDER_WIDTH);
    let y0 = cy.saturating_sub(170);
    let y1 = cy.saturating_sub(95);
    let w = pm_clean.width();
    let mut overhead_diff = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let idx = ((y * w + x) * 4) as usize;
            if pm_clean.data()[idx..idx + 4] != pm_cursed.data()[idx..idx + 4] {
                overhead_diff += 1;
            }
        }
    }
    assert!(
        overhead_diff >= 60,
        "cursed player must visibly render native overhead curse sigil above head (found {overhead_diff} changed px in x={x0}..{x1}, y={y0}..{y1})"
    );
}
