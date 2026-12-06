use core_rs::create_state;
use core_rs::types::CreateStateOptions;
use render_rs::{
    draw_town_hud, draw_town_view, Canvas, GlyphCache, MapMode, ProgressPanelKind, RenderMeta,
    SpriteStore, TownView, TownZone, RENDER_HEIGHT, RENDER_WIDTH,
};
use std::path::{Path, PathBuf};
use tiny_skia::Pixmap;

fn find_font() -> Option<Vec<u8>> {
    let candidates = [
        "/mnt/c/dnf/地下城与勇士/Fonts/msjh.ttf",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc",
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
    ];
    for p in candidates {
        if let Ok(bytes) = std::fs::read(p) {
            return Some(bytes);
        }
    }
    None
}

fn main() {
    let out_dir = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp/hm_render"));
    std::fs::create_dir_all(&out_dir).expect("create out_dir");

    let repo_root = Path::new("..");
    let sprites = SpriteStore::load_from_root(repo_root);
    let font_bytes = find_font();
    let mut fonts = GlyphCache::new(font_bytes.as_deref());
    let progress = progress_rs::defaults();
    let records = records_rs::empty_store();
    let loadout = vec![
        Some("upSlash".to_string()),
        Some("ghostSlash".to_string()),
        Some("normalWave".to_string()),
        None,
        None,
        None,
    ];
    let state = create_state(&CreateStateOptions {
        seed: Some(1),
        stage: Some("mirkwood"),
        reference_profile: true,
        ..Default::default()
    });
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
        region_selected: "mirkwood",
        hint: None,
        seed: state.seed,
        stage_id: &state.stage_id,
        map_mode: MapMode::Radar,
        continue_hover: None,
        reward_card_hover: None,
    };

    let shots = [
        (
            "seria_6s.png",
            TownZone::SeriaRoom,
            360.0,
            36.0,
            0.0,
            false,
            0.0,
            1,
            0.0,
        ),
        (
            "alley_12s.png",
            TownZone::Alley,
            432.0,
            46.0,
            110.0,
            false,
            0.0,
            1,
            1.0,
        ),
        (
            "alley_22s_sinda_gsd.png",
            TownZone::Alley,
            1120.0,
            36.0,
            780.0,
            false,
            0.0,
            1,
            0.0,
        ),
        (
            "plaza_16s_firepot.png",
            TownZone::Plaza,
            212.0,
            32.0,
            122.0,
            true,
            0.35,
            -1,
            0.0,
        ),
        (
            "south_plaza.png",
            TownZone::SouthPlaza,
            820.0,
            32.0,
            460.0,
            true,
            0.45,
            -1,
            0.0,
        ),
        (
            "gf_entrance.png",
            TownZone::GranFlorisEntrance,
            480.0,
            34.0,
            88.0,
            false,
            0.0,
            1,
            0.0,
        ),
        (
            "plaza_colosseum.png",
            TownZone::Plaza,
            2640.0,
            34.0,
            2300.0,
            false,
            0.0,
            1,
            0.0,
        ),
        (
            "plaza_pub.png",
            TownZone::Plaza,
            3200.0,
            34.0,
            2840.0,
            false,
            0.0,
            1,
            0.0,
        ),
        (
            "wc_west_seria.png",
            TownZone::WestCoast,
            600.0,
            34.0,
            240.0,
            false,
            0.0,
            1,
            0.0,
        ),
        (
            "wc_lorian_kagon.png",
            TownZone::WestCoast,
            1580.0,
            34.0,
            1220.0,
            false,
            0.0,
            1,
            0.0,
        ),
        (
            "wc_roger_woodpot.png",
            TownZone::WestCoast,
            2300.0,
            34.0,
            1940.0,
            false,
            0.0,
            1,
            0.0,
        ),
        (
            "wcn_sharan.png",
            TownZone::WestCoastNorth,
            500.0,
            34.0,
            140.0,
            false,
            0.0,
            1,
            0.0,
        ),
        (
            "wcn_iris_waterpot.png",
            TownZone::WestCoastNorth,
            1220.0,
            34.0,
            860.0,
            false,
            0.0,
            1,
            0.0,
        ),
    ];

    for (filename, zone, px, pz, cam_x, moving, walk, facing, title_alpha) in shots {
        let mut pixmap = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600");
        {
            let mut canvas = Canvas::new(&mut pixmap, &mut fonts);
            draw_town_view(
                &mut canvas,
                &TownView {
                    zone,
                    player_x: px,
                    player_z: pz,
                    facing,
                    camera_x: cam_x,
                    time: 1.5,
                    moving,
                    walk,
                    player_level: 3,
                    player_name: "阿努纳奇",
                    zone_fade_alpha: 0.0,
                    active_cutscene: None,
                    title_alpha,
                },
                &sprites,
            );
            draw_town_hud(&mut canvas, &state, &sprites, &meta);
        }
        pixmap
            .save_png(out_dir.join(filename))
            .expect("save hendonmyre png");
    }
    println!("Saved 3 Hendon Myre snapshots to {}", out_dir.display());
}
