use core_rs::{create_state, CreateStateOptions, StageDifficulty, NATIVE_SCALE};
use render_rs::{
    render_frame, Canvas, GlyphCache, MapMode, ModalOverlay, ProgressPanelKind, SceneContent,
    SceneFrame, SpriteStore, SystemMenuState, RENDER_HEIGHT, RENDER_WIDTH,
};
use std::path::PathBuf;
use tiny_skia::Pixmap;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("repo root")
}

fn render_dungeon_frame(
    state: &core_rs::State,
    sprites: &SpriteStore,
    fonts: &mut GlyphCache,
) -> Pixmap {
    let loadout = vec![Some("upSlash".to_string()); 6];
    let progress = progress_rs::defaults();
    let records = records_rs::empty_store();
    let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
    {
        let mut canvas = Canvas::new(&mut pix, fonts);
        let frame = SceneFrame {
            scene: SceneContent::Dungeon {
                state,
                paused: false,
                show_help: false,
                reward: None,
            },
            loadout: &loadout,
            progress: &progress,
            records: &records,
            region_selected: &state.stage_id,
            map_mode: MapMode::Window,
            overlay: ModalOverlay {
                progress_panel: ProgressPanelKind::None,
                character_info_open: false,
                character_info_tab: 0,
                character_info_offset: (0.0, 0.0),
                bag_tab: 0,
                mail_selected: 0,
                quest_scroll: 0,
                confirm_repair_all: false,
                shop_view: render_rs::ShopView::default(),
                loadout_open: false,
                loadout_slot: 0,
                town_map_open: false,
                system_menu: SystemMenuState::default(),
                hint: None,
                hover_view: None,
                drag_payload: None,
                panel_offset: (0.0, 0.0),
            },
        };
        render_frame(&mut canvas, sprites, &frame);
    }
    pix
}

/// Find the screen-space Y row where the Set 03 green ground grass begins for column `sx`.
/// Behind the grass border sits the dark purple/violet forest backdrop (`03mid1`, low green),
/// whereas the ground tiles (`03tile00..03`) are saturated forest green (`g > r && g >= 36`).
fn grass_top_y(pix: &Pixmap, sx: u32, y_min: u32, y_max: u32) -> Option<u32> {
    let w = pix.width();
    let h = pix.height();
    if sx >= w {
        return None;
    }
    let data = pix.data();
    // Require 3 consecutive green-grass pixels so isolated speckles don't trigger early.
    let mut run = 0u32;
    for sy in y_min..y_max.min(h) {
        let idx = ((sy * w + sx) * 4) as usize;
        let r = data[idx] as i32;
        let g = data[idx + 1] as i32;
        let b = data[idx + 2] as i32;
        // Even under translucent purple poison mist (`[120, 0, 150]`), grass pixels retain
        // noticeably higher green than the dark twilight `03mid1` backdrop (`g < 28`).
        if g >= 36 && g > r + 4 && g >= b - 12 {
            run += 1;
            if run >= 3 {
                return Some(sy - 2);
            }
        } else {
            run = 0;
        }
    }
    None
}

fn median_u32(mut vals: Vec<u32>) -> Option<u32> {
    if vals.is_empty() {
        return None;
    }
    vals.sort_unstable();
    Some(vals[vals.len() / 2])
}

#[test]
fn sunderlandpoison_ground_band_grass_border_has_no_vertical_step_at_tile_seams() {
    let root = repo_root();
    let sprites = SpriteStore::load_from_root(&root);
    let mut fonts = GlyphCache::new(None);

    let tile_world_w = 224.0 * NATIVE_SCALE;
    // Viewport world-to-screen mapping: VIEW_WIDTH = 720, CAMERA_ZOOM = (540 / (1080/265)) / 84,
    // and RENDER_WIDTH = 800 fills VIEW_WIDTH (720) -> scale_x = 800 / (720 / CAMERA_ZOOM).
    let win_w = core_rs::constants::window_width();
    let px_per_world_x = RENDER_WIDTH as f64 / win_w;

    let mut seams_checked = 0usize;
    for cell_idx in 0..4usize {
        let mut state = create_state(&CreateStateOptions {
            seed: Some(2026),
            stage: Some("sunderlandpoison"),
            difficulty: StageDifficulty::Normal,
            cell: Some(cell_idx),
            ..Default::default()
        });
        state.intro_t = None;
        state.transition = 0.0;
        state.time = 0.0;
        state.camera_x = 0.0;
        // Clear props and enemies so the ground-band grass edge is unobstructed.
        state.props.clear();
        state.enemies.clear();
        // Move player to the bottom-left foreground so player silhouette does not overlap seams.
        state.player.x = 40.0;
        state.player.z = 10.0;

        let pix = render_dungeon_frame(&state, &sprites, &mut fonts);

        // Check every tile seam k * tile_world_w visible inside the central screen region
        // (avoiding left/right gate frames and top-right minimap).
        for k in 1..6usize {
            let seam_world_x = k as f64 * tile_world_w;
            let seam_sx = ((seam_world_x - state.camera_x) * px_per_world_x).round() as i32;
            if !(90..=(RENDER_WIDTH as i32 - 170)).contains(&seam_sx) {
                continue;
            }
            let seam_sx = seam_sx as u32;
            let left_ys: Vec<u32> = (seam_sx - 8..=seam_sx - 2)
                .filter_map(|x| grass_top_y(&pix, x, 190, 360))
                .collect();
            let right_ys: Vec<u32> = (seam_sx + 2..=seam_sx + 8)
                .filter_map(|x| grass_top_y(&pix, x, 190, 360))
                .collect();

            let left_y = median_u32(left_ys).unwrap_or_else(|| {
                panic!(
                    "cell {cell_idx} seam #{k} (sx={seam_sx}): could not detect grass left of seam"
                )
            });
            let right_y = median_u32(right_ys).unwrap_or_else(|| {
                panic!("cell {cell_idx} seam #{k} (sx={seam_sx}): could not detect grass right of seam")
            });
            let step = left_y.abs_diff(right_y);
            assert!(
                step <= 8,
                "cell {cell_idx} seam #{k} (sx={seam_sx}): sharp vertical step in ground-band grass edge \
                 (left_y={left_y}, right_y={right_y}, step={step}px > 8px)"
            );
            seams_checked += 1;
        }
    }

    assert!(
        seams_checked >= 8,
        "expected at least 8 tile seams checked across 4 cells, got {seams_checked}"
    );
}

#[test]
fn sunderlandpoison_back_wall_uses_set03_leafy_and_apple_trees_not_bare_trunks() {
    let root = repo_root();
    let sprites = SpriteStore::load_from_root(&root);
    let mut fonts = GlyphCache::new(None);

    let init = create_state(&CreateStateOptions {
        seed: Some(2026),
        stage: Some("sunderlandpoison"),
        difficulty: StageDifficulty::Normal,
        ..Default::default()
    });
    let dun = init.dungeon.clone().expect("sunderlandpoison dungeon");
    let main_coords = [(0, 0), (1, 0), (1, 1), (2, 1), (3, 1), (3, 0), (2, 0)];

    for (room_no, &(col, row)) in main_coords.iter().enumerate() {
        let cell_idx = dun
            .cells
            .iter()
            .position(|c| c.col == col && c.row == row)
            .expect("main route cell");
        let state = create_state(&CreateStateOptions {
            seed: Some(2026),
            stage: Some("sunderlandpoison"),
            difficulty: StageDifficulty::Normal,
            cell: Some(cell_idx),
            ..Default::default()
        });
        let back_z_threshold = core_rs::constants::band_depth(state.band_back_y) * 0.75;
        let back_props: Vec<&str> = state
            .props
            .iter()
            .filter(|p| p.z >= back_z_threshold)
            .map(|p| p.piece.as_str())
            .collect();

        let bare_trunks = back_props
            .iter()
            .filter(|&&p| matches!(p, "trunkTall" | "trunkBent" | "trunkMossy"))
            .count();
        let leafy_trees = back_props
            .iter()
            .filter(|&&p| matches!(p, "treeLeafy" | "treeDeadTall" | "appleTree"))
            .count();

        assert_eq!(
            bare_trunks, 0,
            "sunderlandpoison R{room_no} ({col},{row}) must not place giant bare trunks on the back wall; found {back_props:?}"
        );
        assert!(
            leafy_trees >= 2,
            "sunderlandpoison R{room_no} ({col},{row}) must place at least 2 Set 03 leafy/apple trees on the back wall; found {back_props:?}"
        );
    }

    // Headless render check on R0: back-wall canopy band (y=60..220, x=40..620) must render
    // lush green Set 03 canopy foliage (treeLeafy / treeDeadTall / appleTree) rather than only
    // brown bare trunks over dark purple backdrop.
    let mut r0 = create_state(&CreateStateOptions {
        seed: Some(2026),
        stage: Some("sunderlandpoison"),
        difficulty: StageDifficulty::Normal,
        cell: Some(0),
        ..Default::default()
    });
    r0.intro_t = None;
    r0.transition = 0.0;
    r0.time = 1.0;
    r0.camera_x = 120.0;
    r0.enemies.clear();

    let pix = render_dungeon_frame(&r0, &sprites, &mut fonts);
    let w = pix.width();
    let data = pix.data();
    let mut canopy_green_px = 0usize;
    for sy in 40..220u32 {
        for sx in 40..620u32 {
            let idx = ((sy * w + sx) * 4) as usize;
            let r = data[idx] as i32;
            let g = data[idx + 1] as i32;
            let b = data[idx + 2] as i32;
            if g >= 64 && g > r + 14 && g > b + 14 {
                canopy_green_px += 1;
            }
        }
    }
    assert!(
        canopy_green_px >= 2500,
        "sunderlandpoison R0 back-wall canopy band must render lush Set 03 green canopy foliage, got only {canopy_green_px} px"
    );

    // Ensure `sunderland` (雷鸣废墟) is untouched and still keeps its original Set 03 tree set.
    let sl = create_state(&CreateStateOptions {
        seed: Some(2026),
        stage: Some("sunderland"),
        difficulty: StageDifficulty::Normal,
        cell: Some(0),
        ..Default::default()
    });
    assert!(
        !sl.props.is_empty(),
        "sunderland R0 must remain intact with its existing props"
    );
}
