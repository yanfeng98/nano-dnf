use core_rs::create_state;
use core_rs::enemy::create_enemy;
use core_rs::types::{CreateStateOptions, Effect, TargetState};
use render_rs::combat_info::{boss_hp_layers, draw_target_panel};
use render_rs::tables::rect_at;
use render_rs::world::{draw_effect, draw_enemy, draw_player};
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
fn penril_boss_renders_row3_sprite_native_portrait_x2_hp_bar_grab_vfx_and_death_sequence() {
    let root = repo_root();
    let sprites = SpriteStore::load_from_root(&root);
    let mut fonts = load_test_fonts(&root);

    // 1. Native MonsterFace.img #14 portrait rect & x2 boss HP layers
    assert_eq!(boss_hp_layers("penrilBoss"), &["alertRed", "alertOrange"]);
    let penril_rect = rect_at(&["PORTRAITS", "penrilBoss"])
        .expect("PORTRAITS.penrilBoss must be baked from native MonsterFace.img #14");
    let lugaru_rect = rect_at(&["PORTRAITS", "lugaruBoss"]).expect("PORTRAITS.lugaruBoss");
    assert_ne!(
        penril_rect, lugaru_rect,
        "penrilBoss must have its own dedicated MonsterFace.img #14 portrait"
    );
    let portraits = sprites
        .get("portraits")
        .expect("portraits-reference.png must load");
    assert!(
        penril_rect[0] + penril_rect[2] <= portraits.width(),
        "portraits sheet must contain penrilBoss rect"
    );

    // 2. Penril Row 3 sprite is distinct from normal kurogaru Row 1 & renders purple boss title
    let mut state = create_state(&CreateStateOptions {
        stage: Some("sunderlandpoison"),
        seed: Some(20260915),
        cell: Some(2),
        ..Default::default()
    });
    let penril = create_enemy(&mut state, "penrilBoss", 400.0, 120.0, Some(11), None);
    let kuro = create_enemy(&mut state, "kurogaru", 400.0, 120.0, Some(9), None);

    let mut penril_sil = penril.clone();
    penril_sil.dead = true;
    penril_sil.silhouette = true;
    let (pm_penril, pm_kuro, pm_sil) = {
        let mut render_enemy = |enemy: &core_rs::types::Enemy| -> Pixmap {
            let mut pm = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            let mut c = Canvas::new(&mut pm, &mut fonts);
            c.clear(Rgba::new(10, 12, 18, 255));
            draw_enemy(&mut c, &state, enemy, &sprites);
            pm
        };
        (
            render_enemy(&penril),
            render_enemy(&kuro),
            render_enemy(&penril_sil),
        )
    };
    assert_ne!(
        pm_penril.data(),
        pm_kuro.data(),
        "penrilBoss (Row 3) must render distinct from kurogaru (Row 1)"
    );

    // 3. Target panel x2 HP bar transitions from orange (80% HP) to red (25% HP)
    let (pm_hp80, pm_hp25) = {
        let mut render_target_at_hp = |ratio: f64| -> Pixmap {
            let mut boss = penril.clone();
            boss.hp = boss.max_hp * ratio;
            let mut st = state.clone();
            st.target = Some(TargetState {
                enemy: boss,
                share: ratio,
                ghost: None,
                dying: 0.0,
            });
            let mut pm = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            let mut c = Canvas::new(&mut pm, &mut fonts);
            c.clear(Rgba::new(8, 10, 14, 255));
            draw_target_panel(&mut c, &st, &sprites);
            pm
        };
        (render_target_at_hp(0.80), render_target_at_hp(0.25))
    };
    assert_ne!(
        pm_hp80.data(),
        pm_hp25.data(),
        "penrilBoss x2 HP bar must visibly transition from orange (80%) to red (25%)"
    );

    // 4. Bite grab renders distinct purple-crimson VFX around pinned player
    let mut st_normal = state.clone();
    st_normal.player.x = 360.0;
    st_normal.player.z = 160.0;
    st_normal.player.grabbed_timer = 0.0;
    let mut st_grab = st_normal.clone();
    st_grab.player.grabbed_timer = 1.0;

    let (pm_p_norm, pm_p_grab) = {
        let mut render_player_pm = |st: &core_rs::types::State| -> Pixmap {
            let mut pm = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            let mut c = Canvas::new(&mut pm, &mut fonts);
            c.clear(Rgba::new(10, 12, 18, 255));
            draw_player(&mut c, st, &sprites);
            pm
        };
        (render_player_pm(&st_normal), render_player_pm(&st_grab))
    };
    assert_ne!(
        pm_p_norm.data(),
        pm_p_grab.data(),
        "grabbed player must render distinct bite-grab VFX & break-free prompt"
    );

    // 5. Boss death white silhouette & deathburst (chunks + rising soul orb)
    let white_px = count_pixels_in_rect(&pm_sil, 300, 150, 500, 480, |r, g, b, _| {
        r >= 240 && g >= 240 && b >= 240
    });
    assert!(
        white_px >= 120,
        "penrilBoss death white silhouette must render bright white pixels (got {white_px})"
    );

    let mut eff = Effect::new("deathburst", 3.0);
    eff.life = 2.4;
    eff.x = 400.0;
    eff.z = 120.0;
    eff.seed = penril.id;
    eff.enemy_type = "penrilBoss".to_string();
    eff.height = penril.height;
    let mut pm_burst = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
    {
        let mut c = Canvas::new(&mut pm_burst, &mut fonts);
        c.clear(Rgba::new(0, 0, 0, 255));
        draw_effect(&mut c, &state, &eff, &sprites);
    }
    let lit_px = count_pixels_in_rect(&pm_burst, 220, 80, 580, 500, |r, g, b, _| {
        r > 20 || g > 20 || b > 20
    });
    assert!(
        lit_px >= 200,
        "penrilBoss deathburst must render flying chunks and glowing soul orb (got {lit_px} px)"
    );
}
