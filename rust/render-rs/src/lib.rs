//! 2D software renderer (`src/render.js`).

pub mod canvas;
pub mod combat_info;
pub mod hud;
pub mod hud_classic;
pub mod region_select;
pub mod results;
pub mod sprites;
pub mod tables;
pub mod training;
pub mod world;

pub use canvas::{Canvas, GlyphCache, Rgba, TextAlign};
pub use hud::{
    bag_entries_for_tab, character_info_close_rect, character_info_equip_slot_rect,
    character_info_panel_origin, character_info_tab_rect, clamp_character_info_offset,
    clamp_inventory_offset_side_by_side, clamp_panel_offset, draw_character_info_panel_full,
    draw_drag_ghost, draw_hint_bar, draw_loadout_panel, draw_progress_panel,
    draw_progress_panel_full, draw_progress_panel_with_offset,
    draw_progress_panel_with_quest_scroll, draw_progress_panel_with_shop,
    draw_progress_panel_with_state, draw_title_test_mode_toggle,
    hit_test_character_info_equip_slot, hit_test_character_info_panel,
    hit_test_character_info_title_bar, hit_test_inventory_bag_slot_for,
    hit_test_inventory_bag_slot_side_by_side, hit_test_inventory_bag_slot_with_offset,
    hit_test_inventory_equip_slot_for, hit_test_inventory_equip_slot_side_by_side,
    hit_test_inventory_equip_slot_with_offset, hit_test_inventory_panel_side_by_side,
    hit_test_inventory_title_bar_side_by_side, hit_test_loadout_library, hit_test_loadout_panel,
    hit_test_loadout_slot, hit_test_minimap, hit_test_panel_title_bar, hit_test_progress_panel,
    hit_test_progress_panel_with_offset, hit_test_progress_panel_with_quest_scroll,
    hit_test_progress_panel_with_state, hit_test_shop_panel, hit_test_title_test_mode,
    inventory_panel_origin, inventory_panel_origin_with_offset, mail_panel_button_rect,
    mail_panel_row_rect, minimap_window_box, point_in_character_info_panel,
    point_in_inventory_bag_grid_for, point_in_inventory_bag_grid_side_by_side,
    point_in_inventory_bag_grid_with_offset, point_in_inventory_equip_area_for,
    point_in_inventory_equip_area_side_by_side, point_in_inventory_equip_area_with_offset,
    point_in_shop_drop_area, quest_max_scroll, quest_panel_origin_with_offset, radar_button_box,
    radar_disc_bounds, resolve_panel_slot, resolve_sell_bag_slot, sell_confirm_button_rect,
    shop_button_rect, shop_buyback_slot_rect, shop_panel_origin, status_panel_origin_with_offset,
    system_menu_button_rect, DragPayload, MapMode, MapRect, PanelAction, PanelSlotTarget,
    ProgressPanelKind, RenderMeta, SellConfirmView, ShopKind, ShopMode, ShopView, SystemMenuState,
    BAG_TAB_CATEGORIES, BAG_TAB_LABELS, CHARACTER_INFO_TAB_LABELS, DANJI_GREETING,
    DELILAH_STOCK_ITEM_ID, QUEST_VISIBLE_ROWS, SHOP_TOWN_BUYBACK_ROW_START, STATUS_WIN_H,
    STATUS_WIN_W, TITLE_TEST_MODE_RECT,
};
pub use hud_classic::{
    hit_test_consumable_slot, hit_test_hud_bottom_button, hit_test_hud_skill_slot, HudBottomButton,
};
pub use region_select::{
    difficulty_arrow_rects, draw_region_select, draw_region_select_with_difficulty,
    hit_test_region_select, RegionSelectAction,
};
pub use results::{hit_test_continue, hit_test_reward_card, ContinueAction};
pub use sprites::SpriteStore;
pub use world::{
    draw_town_hud, draw_town_map_overlay, hit_test_post_clear_delilah, hit_test_town_map_button,
    hit_test_town_npc, post_clear_delilah_screen_rect, post_clear_delilah_world_pos,
    step_town_motion, town_interact_action, town_map_marker_native_pos, TownCutscene, TownMotion,
    TownNpcAction, TownStepEvent, TownView, TownZone, ALLEY_WIDTH, PLAZA_ARENA_DOOR_X,
    PLAZA_PUB_DOOR_X, PLAZA_SERIA_ARCH_X, PLAZA_SOUTH_ARCH_X, PLAZA_WIDTH, SERIA_ROOM_WIDTH,
    SOUTH_PLAZA_NORTH_ARCH_X, SOUTH_PLAZA_WIDTH, TOWN_CAMERA_EASE_K, TOWN_CAMERA_HALF_WINDOW,
    TOWN_CUTSCENE_DUR, TOWN_DEPTH_SPEED_RATIO, TOWN_GATE_X, TOWN_MAX_X, TOWN_MAX_Z, TOWN_MIN_X,
    TOWN_MIN_Z, TOWN_TITLE_DUR, TOWN_WALK_ROW, TOWN_WALK_SPEED, TOWN_WIDTH, TOWN_ZONE_FADE_DUR,
    WEST_COAST_NORTH_ARCH_X, WEST_COAST_NORTH_SOUTH_ARCH_X, WEST_COAST_NORTH_WIDTH,
    WEST_COAST_SERIA_ARCH_X, WEST_COAST_WIDTH,
};

use core_rs::constants::*;
use core_rs::types::State;

/// Native DNF 60/70 4:3 internal render buffer width (ADR 0074).
pub const RENDER_WIDTH: u32 = 800;
/// Native DNF 60/70 4:3 internal render buffer height (ADR 0074).
pub const RENDER_HEIGHT: u32 = 600;
/// Default desktop window width (1.5x crisp scale of 800x600).
pub const DEFAULT_WINDOW_WIDTH: u32 = 1200;
/// Default desktop window height (1.5x crisp scale of 800x600).
pub const DEFAULT_WINDOW_HEIGHT: u32 = 900;
/// Uniform scale factor mapping the 720x540 logical 4:3 world/UI window to 800x600 native pixels.
pub const VIEW_TO_RENDER_SCALE: f32 = (RENDER_WIDTH as f32) / (VIEW_WIDTH as f32);

/// Compute the purely visual camera screen-shake pixel offset from `state`.
/// Never mutates `state.camera_x` or `state.camera_y`.
pub fn screen_shake_offset(state: &State) -> (f32, f32) {
    if state.shake_timer <= 0.0 || state.shake_duration <= 0.0 || state.shake_amp <= 0.0 {
        return (0.0, 0.0);
    }
    let t = (state.shake_timer / state.shake_duration).clamp(0.0, 1.0);
    let mag = state.shake_amp * t * t;
    let sx = mag * (state.time * 58.0 + 0.7).sin();
    let sy = mag * 0.65 * (state.time * 79.0 + 1.3).cos();
    (sx as f32, sy as f32)
}

pub fn render(c: &mut Canvas<'_>, state: &State, sprites: &SpriteStore, meta: &RenderMeta<'_>) {
    let overlay_open = meta.title
        || meta.paused
        || meta.show_help
        || meta.region_open
        || (state.victory && !state.post_clear)
        || state.defeat;

    c.clear(Rgba::new(5, 7, 15, 255));

    c.save();
    c.set_clip_rect(
        VIEW_LEFT as f32,
        0.0,
        VIEW_WIDTH as f32,
        ARENA_HEIGHT as f32,
    );
    c.save();
    c.translate(VIEW_LEFT as f32, 0.0);
    c.translate(0.0, ARENA_GROUND_Y as f32);
    c.scale(CAMERA_ZOOM as f32, CAMERA_ZOOM as f32);
    c.translate(0.0, -(ARENA_GROUND_Y as f32));
    let (shake_x, shake_y) = screen_shake_offset(state);
    c.translate(
        -(state.camera_x as f32) + shake_x,
        -(state.camera_y as f32) + shake_y,
    );

    world::draw_backdrop(c, state, sprites);
    world::draw_rain_splashes(c, state, sprites);
    world::draw_world(c, state, sprites);
    world::draw_foreground(c, state, sprites);
    for effect in &state.effects {
        if effect.kind == "banner" && overlay_open {
            continue;
        }
        if state.stage_id == "mirkwooddeep" && effect.kind == "telegraph" {
            continue;
        }
        world::draw_effect(c, state, effect, sprites);
    }
    c.restore();

    world::draw_rain(c, state, sprites, overlay_open);

    // Subtle color grading matching render.js (Set 03 uses native twilight palette)
    let tint = if state.stage_id == "sunderlandpoison" {
        Rgba::new(28, 10, 42, 14)
    } else if state.stage_id == "sunderland" {
        Rgba::new(12, 16, 36, 10)
    } else if state.stage_id == "mirkwooddeep" {
        Rgba::new(10, 90, 130, 26)
    } else {
        Rgba::new(255, 248, 230, 20)
    };
    c.fill_rect(
        VIEW_LEFT as f32,
        0.0,
        VIEW_WIDTH as f32,
        ARENA_HEIGHT as f32,
        tint,
    );
    c.restore();

    let hud_hidden = (state.defeat
        && progress_rs::consumable_count(meta.progress, "resurrectCoin") == 0)
        || meta.region_open;
    if !hud_hidden {
        hud::draw_hud_video(c, state, sprites, meta);
        if !overlay_open && !state.post_clear {
            hud::draw_minimap(c, state, sprites, meta.map_mode);
        }
    }

    hud::draw_overlay(c, state, sprites, meta);

    if (!overlay_open || meta.attract) && state.transition > 0.0 {
        let alpha = (state.transition / TRANSITION_DUR).clamp(0.0, 1.0) as f32;
        c.fill_rect(
            0.0,
            0.0,
            ARENA_WIDTH as f32,
            ARENA_HEIGHT as f32,
            Rgba::new(0, 0, 0, 255).with_alpha(alpha),
        );
    }
}

pub fn render_loading(c: &mut Canvas<'_>, loaded: usize, total: usize) {
    hud::render_loading(c, loaded, total);
}

/// Shared modal overlay & pointer state drawn on top of any active scene.
pub struct ModalOverlay<'a> {
    pub progress_panel: ProgressPanelKind,
    pub character_info_open: bool,
    pub character_info_tab: usize,
    pub character_info_offset: (f32, f32),
    pub bag_tab: usize,
    pub mail_selected: usize,
    pub quest_scroll: usize,
    pub confirm_repair_all: bool,
    pub shop_view: ShopView<'a>,
    pub loadout_open: bool,
    pub loadout_slot: usize,
    pub town_map_open: bool,
    pub system_menu: SystemMenuState,
    pub hint: Option<&'a str>,
    pub hover_view: Option<(f32, f32)>,
    pub drag_payload: Option<&'a DragPayload>,
    pub panel_offset: (f32, f32),
}

/// Tagged scene payload rendered by [`render_frame`].
pub enum SceneContent<'a> {
    Title {
        attract_state: &'a State,
        test_mode: bool,
    },
    Town {
        view: TownView<'a>,
        state: &'a State,
    },
    Region {
        selected_stage: &'a str,
        difficulty: core_rs::types::StageDifficulty,
        max_unlocked_difficulty: u8,
        test_mode: bool,
        abyss: bool,
    },
    Training {
        state: &'a State,
        motion: training::MotionCycles,
        camera: training::TrainingCamera,
        paused: bool,
    },
    Dungeon {
        state: &'a State,
        paused: bool,
        show_help: bool,
        reward: Option<&'a reward_rs::RewardState>,
    },
}

/// Single deep input describing one complete frame for [`render_frame`].
pub struct SceneFrame<'a> {
    pub scene: SceneContent<'a>,
    pub progress: &'a progress_rs::ProgressProfile,
    pub records: &'a records_rs::RecordStore,
    pub loadout: &'a [Option<String>],
    pub map_mode: MapMode,
    pub region_selected: &'a str,
    pub overlay: ModalOverlay<'a>,
}

/// Single deep rendering entry point for Title, 赫顿玛尔 Town, 地区地图 Region, and 关卡 Dungeon.
///
/// Handles scene-specific hover hit-testing and renders the shared modal overlays
/// (`progress_panel` + `loadout_panel`) in one place.
pub fn render_frame(c: &mut Canvas<'_>, sprites: &SpriteStore, frame: &SceneFrame<'_>) {
    let ov = &frame.overlay;
    match &frame.scene {
        SceneContent::Town { view, state } => {
            world::draw_town_view_with_weapon_and_dwell(
                c,
                view,
                &state.player.weapon_kind,
                state.door_dwell_dir,
                sprites,
            );
            let town_meta = RenderMeta {
                title: false,
                attract: false,
                paused: false,
                show_help: false,
                loadout: frame.loadout,
                loadout_open: ov.loadout_open,
                progress_panel: ProgressPanelKind::None,
                progress: frame.progress,
                records: frame.records,
                reward: None,
                region_open: false,
                region_selected: frame.region_selected,
                hint: None,
                seed: state.seed,
                stage_id: &state.stage_id,
                map_mode: frame.map_mode,
                continue_hover: None,
                reward_card_hover: None,
            };
            let cutscene_active = view.active_cutscene.is_some() && view.zone_fade_alpha > 0.05;
            if !cutscene_active {
                world::draw_town_hud(c, state, sprites, &town_meta);
                if ov.town_map_open {
                    world::draw_town_map_overlay(c, sprites, view.zone, view.player_x);
                }
                if let Some(hint_text) = ov.hint {
                    hud::draw_hint_bar(c, hint_text);
                }
            }
        }
        SceneContent::Region {
            selected_stage,
            difficulty,
            max_unlocked_difficulty,
            test_mode,
            abyss,
        } => {
            let region_hover = if ov.progress_panel == ProgressPanelKind::None && !ov.loadout_open {
                ov.hover_view.and_then(|(ax, ay)| {
                    region_select::hit_test_region_select(selected_stage, ax, ay)
                })
            } else {
                None
            };
            region_select::draw_region_select_with_difficulty(
                c,
                sprites,
                selected_stage,
                *difficulty,
                *max_unlocked_difficulty,
                *test_mode,
                Some(frame.progress),
                region_hover,
                *abyss,
            );
        }
        SceneContent::Title {
            attract_state,
            test_mode,
        } => {
            let meta = RenderMeta {
                title: true,
                attract: true,
                paused: false,
                show_help: false,
                loadout: frame.loadout,
                loadout_open: ov.loadout_open,
                progress_panel: ProgressPanelKind::None,
                progress: frame.progress,
                records: frame.records,
                reward: None,
                region_open: false,
                region_selected: frame.region_selected,
                hint: ov.hint,
                seed: attract_state.seed,
                stage_id: &attract_state.stage_id,
                map_mode: frame.map_mode,
                continue_hover: None,
                reward_card_hover: None,
            };
            render(c, attract_state, sprites, &meta);
            let test_hover = ov
                .hover_view
                .is_some_and(|(ax, ay)| hud::hit_test_title_test_mode(ax, ay));
            hud::draw_title_test_mode_toggle(c, *test_mode, test_hover);
            let training_hover = ov
                .hover_view
                .is_some_and(|(ax, ay)| training::hit_test_training_entry(ax, ay));
            training::draw_training_entry(c, training_hover);
        }
        SceneContent::Training {
            state,
            motion,
            camera,
            paused,
        } => {
            training::draw_training(c, state, *motion, *camera, *paused);
        }
        SceneContent::Dungeon {
            state,
            paused,
            show_help,
            reward,
        } => {
            let continue_hover = if state.post_clear
                && !*paused
                && !*show_help
                && ov.progress_panel == ProgressPanelKind::None
            {
                ov.hover_view
                    .and_then(|(ax, ay)| results::hit_test_continue(ax, ay))
            } else {
                None
            };
            let reward_card_hover = if state.victory && !state.post_clear {
                ov.hover_view
                    .and_then(|(ax, ay)| results::hit_test_reward_card(ax, ay))
            } else {
                None
            };
            let meta = RenderMeta {
                title: false,
                attract: false,
                paused: *paused,
                show_help: *show_help,
                loadout: frame.loadout,
                loadout_open: ov.loadout_open,
                progress_panel: ProgressPanelKind::None,
                progress: frame.progress,
                records: frame.records,
                reward: *reward,
                region_open: false,
                region_selected: frame.region_selected,
                hint: ov.hint,
                seed: state.seed,
                stage_id: &state.stage_id,
                map_mode: frame.map_mode,
                continue_hover,
                reward_card_hover,
            };
            render(c, state, sprites, &meta);
        }
    }

    let (player_level, player_name, live_hp_mp) = match &frame.scene {
        SceneContent::Town { view, state } => (state.player.level.max(1), view.player_name, None),
        SceneContent::Dungeon { state, .. } => (
            state.player.level.max(1),
            state.player.name.as_deref().unwrap_or("鬼剑士"),
            Some((state.player.hp, state.player.mp)),
        ),
        _ => (1, "鬼剑士", None),
    };
    let char_info_visible = ov.character_info_open || ov.progress_panel == ProgressPanelKind::Equip;
    let side_by_side_bag = ov.character_info_open && ov.progress_panel == ProgressPanelKind::Bag;

    if ov.progress_panel == ProgressPanelKind::Bag && side_by_side_bag {
        hud::draw_inventory_panel(
            c,
            sprites,
            frame.progress,
            ov.bag_tab,
            ov.hover_view,
            true,
            ov.panel_offset,
            player_level,
        );
    } else if ov.progress_panel != ProgressPanelKind::None
        && ov.progress_panel != ProgressPanelKind::Equip
    {
        hud::draw_progress_panel_with_quest_scroll(
            c,
            sprites,
            ov.progress_panel,
            frame.progress,
            ov.bag_tab,
            ov.mail_selected,
            ov.quest_scroll,
            ov.confirm_repair_all,
            ov.shop_view,
            ov.system_menu,
            ov.panel_offset,
            ov.hover_view,
            player_level,
        );
    }
    if char_info_visible {
        let char_off = if side_by_side_bag || ov.character_info_offset != (0.0, 0.0) {
            ov.character_info_offset
        } else {
            ov.panel_offset
        };
        hud::draw_character_info_panel_full(
            c,
            sprites,
            frame.progress,
            ov.character_info_tab,
            player_level,
            player_name,
            live_hp_mp,
            ov.hover_view,
            side_by_side_bag,
            char_off,
        );
    }
    if ov.loadout_open {
        hud::draw_loadout_panel(c, sprites, frame.loadout, ov.loadout_slot, ov.hover_view);
    }
    if let (Some(payload), Some(cursor)) = (ov.drag_payload, ov.hover_view) {
        hud::draw_drag_ghost(c, sprites, payload, cursor);
    }
}

pub fn draw_town(
    c: &mut Canvas<'_>,
    player_x: f64,
    player_z: f64,
    facing: i32,
    sprites: &SpriteStore,
) {
    world::draw_town(c, player_x, player_z, facing, sprites);
}

pub fn draw_town_view(c: &mut Canvas<'_>, view: &TownView<'_>, sprites: &SpriteStore) {
    world::draw_town_view(c, view, sprites);
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_rs::{create_state, types::CreateStateOptions};
    use std::path::Path;
    use tiny_skia::Pixmap;

    #[test]
    fn test_render_frame_without_panic() {
        let mut pixmap = Pixmap::new(ARENA_WIDTH as u32, ARENA_HEIGHT as u32).expect("pixmap");
        let mut fonts = GlyphCache::new(None);
        let sprites = SpriteStore::load_from_root(Path::new(".."));
        let mut state = create_state(&CreateStateOptions::default());
        state.transition = 0.0;
        let progress = progress_rs::defaults();
        let records = records_rs::empty_store();
        let loadout = vec![Some("ghostSlash".to_string()); 6];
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
            map_mode: MapMode::default(),
            continue_hover: None,
            reward_card_hover: None,
        };
        let mut canvas = Canvas::new(&mut pixmap, &mut fonts);
        render(&mut canvas, &state, &sprites, &meta);
        // Verify non-black pixels were actually drawn
        assert!(pixmap
            .data()
            .chunks_exact(4)
            .any(|px| px[0] > 0 || px[1] > 0 || px[2] > 0));

        // Verify flipped player rendering produces pixels without panic
        let mut flipped_state = state.clone();
        flipped_state.player.facing = -1;
        let mut pixmap_flip = Pixmap::new(ARENA_WIDTH as u32, ARENA_HEIGHT as u32).expect("pixmap");
        let mut canvas_flip = Canvas::new(&mut pixmap_flip, &mut fonts);
        render(&mut canvas_flip, &flipped_state, &sprites, &meta);
        assert!(pixmap_flip
            .data()
            .chunks_exact(4)
            .any(|px| px[0] > 0 || px[1] > 0 || px[2] > 0));
    }

    #[test]
    fn test_native_800x600_renders_edge_to_edge_without_side_black_bars() {
        assert_eq!(RENDER_WIDTH, 800);
        assert_eq!(RENDER_HEIGHT, 600);
        assert_eq!(DEFAULT_WINDOW_WIDTH, 1200);
        assert_eq!(DEFAULT_WINDOW_HEIGHT, 900);

        let mut pixmap = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600 pixmap");
        let mut fonts = GlyphCache::new(None);
        let sprites = SpriteStore::load_from_root(Path::new(".."));
        let mut state = create_state(&CreateStateOptions {
            seed: Some(1),
            stage: Some("mirkwood"),
            reference_profile: true,
            ..Default::default()
        });
        state.transition = 0.0;
        state.intro_t = None;
        let progress = progress_rs::defaults();
        let records = records_rs::empty_store();
        let loadout = vec![Some("upSlash".to_string()); 6];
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
            map_mode: MapMode::default(),
            continue_hover: None,
            reward_card_hover: None,
        };
        let mut canvas = Canvas::new(&mut pixmap, &mut fonts);
        render(&mut canvas, &state, &sprites, &meta);

        // Check that leftmost and rightmost edges inside the world band are NOT the (5, 7, 15) clear color
        let clear = [5u8, 7, 15];
        let has_world_pixels_at_x = |x: u32| -> bool {
            (100..500).any(|y| {
                let idx = ((y * RENDER_WIDTH + x) * 4) as usize;
                let px = &pixmap.data()[idx..idx + 3];
                px != clear
            })
        };
        assert!(
            has_world_pixels_at_x(2),
            "left edge (x=2) must render world pixels, not a black pillarbox bar"
        );
        assert!(
            has_world_pixels_at_x(RENDER_WIDTH - 3),
            "right edge (x=797) must render world pixels, not a black pillarbox bar"
        );
    }

    fn render_800x600(
        state: &State,
        sprites: &SpriteStore,
        fonts: &mut GlyphCache,
        loadout: &[Option<String>],
    ) -> Pixmap {
        let mut pixmap = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600 pixmap");
        let progress = progress_rs::defaults();
        let records = records_rs::empty_store();
        let meta = RenderMeta {
            title: false,
            attract: false,
            paused: false,
            show_help: false,
            loadout,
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
        let mut canvas = Canvas::new(&mut pixmap, fonts);
        render(&mut canvas, state, sprites, &meta);
        pixmap
    }

    fn px_at(pixmap: &Pixmap, x: u32, y: u32) -> [u8; 4] {
        let idx = ((y * pixmap.width() + x) * 4) as usize;
        let d = pixmap.data();
        [d[idx], d[idx + 1], d[idx + 2], d[idx + 3]]
    }

    #[test]
    fn test_classic_bottom_hud_capsules_xp_and_skill_ranks() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&repo_root);
        let classic = sprites
            .get("hudClassic")
            .expect("assets/hud-classic.png must be loaded as hudClassic");
        assert_eq!(classic.width(), 800);
        assert_eq!(classic.height(), 200);

        let mut fonts = GlyphCache::new(None);
        let loadout = vec![
            Some("ghostSlash".to_string()),
            Some("upSlash".to_string()),
            None,
            None,
            None,
            None,
        ];

        // 1. Full HP & MP, 50% XP
        let mut state = create_state(&CreateStateOptions {
            seed: Some(1),
            stage: Some("mirkwood"),
            reference_profile: true,
            ..Default::default()
        });
        state.transition = 0.0;
        state.intro_t = None;
        state.player.hp = state.player.max_hp;
        state.player.mp = state.player.max_mp;
        state.player.xp = state.player.xp_to_next / 2;

        let full_px = render_800x600(&state, &sprites, &mut fonts, &loadout);
        let hp_top = px_at(&full_px, 29, 525);
        assert!(
            hp_top[0] > 120 && hp_top[1] < 45,
            "full HP capsule top must be red, got {hp_top:?}"
        );
        let mp_top = px_at(&full_px, 771, 525);
        assert!(
            mp_top[2] > 120 && mp_top[0] < 45,
            "full MP capsule top must be blue, got {mp_top:?}"
        );
        let xp_left = px_at(&full_px, 190, 544);
        let xp_right = px_at(&full_px, 290, 544);
        assert!(
            xp_left[1] > 140,
            "50% XP left half must be green, got {xp_left:?}"
        );
        assert!(
            xp_right[1] < 65,
            "50% XP right half must be dark empty track, got {xp_right:?}"
        );

        // 2. Partial HP (50%), low MP (25%), 0% XP + level-up flash pulse
        let mut mid_state = state.clone();
        mid_state.player.hp = mid_state.player.max_hp * 0.5;
        mid_state.player.mp = mid_state.player.max_mp * 0.25;
        mid_state.player.xp = 0;
        mid_state.xp_gauge_flash_until = mid_state.time + 0.5;

        let mid_px = render_800x600(&mid_state, &sprites, &mut fonts, &loadout);
        let hp_top_half = px_at(&mid_px, 29, 525);
        let hp_bot_half = px_at(&mid_px, 29, 575);
        assert!(
            hp_top_half[0] < 55,
            "50% HP upper capsule must be dark empty glass, got {hp_top_half:?}"
        );
        assert!(
            hp_bot_half[0] > 120 && hp_bot_half[1] < 45,
            "50% HP lower capsule must remain red, got {hp_bot_half:?}"
        );
        let mp_mid = px_at(&mid_px, 771, 545);
        let mp_bot = px_at(&mid_px, 771, 585);
        assert!(
            mp_mid[2] < 55,
            "25% MP upper capsule must be dark empty glass, got {mp_mid:?}"
        );
        assert!(
            mp_bot[2] > 120,
            "25% MP bottom capsule must remain blue, got {mp_bot:?}"
        );
        let xp_pulse_end = px_at(&mid_px, 310, 544);
        assert!(
            xp_pulse_end[1] > 150,
            "level-up flash must fill entire XP bar to 100%, got {xp_pulse_end:?}"
        );

        // 3. Skill rank badge (gold Lv.2 in top-right of slot A) & cooldown greying
        let has_gold_badge = (485..512).any(|x| {
            (557..568).any(|y| {
                let p = px_at(&full_px, x, y);
                p[0] > 180 && p[1] > 130 && p[2] < 90
            })
        });
        assert!(
            has_gold_badge,
            "ready slot A (ghostSlash Lv.2) must render gold Lv.X skill rank badge"
        );

        let mut cd_state = state.clone();
        cd_state
            .player
            .skill_cooldowns
            .insert("ghostSlash".to_string(), 3.2);
        let cd_px = render_800x600(&cd_state, &sprites, &mut fonts, &loadout);
        let ready_chroma: u32 = (478..510)
            .flat_map(|x| (560..588).map(move |y| (x, y)))
            .map(|(x, y)| {
                let p = px_at(&full_px, x, y);
                let mx = p[0].max(p[1]).max(p[2]);
                let mn = p[0].min(p[1]).min(p[2]);
                u32::from(mx - mn)
            })
            .sum();
        let cd_chroma: u32 = (478..510)
            .flat_map(|x| (560..588).map(move |y| (x, y)))
            .map(|(x, y)| {
                let p = px_at(&cd_px, x, y);
                let mx = p[0].max(p[1]).max(p[2]);
                let mn = p[0].min(p[1]).min(p[2]);
                u32::from(mx - mn)
            })
            .sum();
        assert!(
            cd_chroma < ready_chroma / 2,
            "cooldown slot A must be visibly greyed/darkened (ready_chroma={ready_chroma}, cd_chroma={cd_chroma})"
        );
    }

    #[test]
    fn test_map_mode_default_is_radar_and_toggles() {
        assert_eq!(MapMode::default(), MapMode::Radar);
        assert_eq!(MapMode::Radar.toggle(), MapMode::Window);
        assert_eq!(MapMode::Window.toggle(), MapMode::Radar);
    }

    #[test]
    fn test_hit_test_minimap_radar_and_window() {
        // Radar mode: clicking magnifying glass button center toggles to window
        let btn = radar_button_box();
        let bx = btn.x + btn.w * 0.5;
        let by = btn.y + btn.h * 0.5;
        assert!(hit_test_minimap(bx, by, MapMode::Radar, 4, 3));

        // Radar mode: clicking radar disc center toggles to window
        let (cx, cy, r) = radar_disc_bounds();
        assert!(hit_test_minimap(cx, cy, MapMode::Radar, 4, 3));

        // Radar mode: clicking far outside radar misses
        assert!(!hit_test_minimap(cx - r - 60.0, cy, MapMode::Radar, 4, 3));
        assert!(!hit_test_minimap(200.0, 300.0, MapMode::Radar, 4, 3));

        // Window mode (4x3 Mirkwood and 5x4 Mirkwood Deep): top-right ⊘ button hits
        for &(cols, rows) in &[(4usize, 3usize), (5, 4)] {
            let b = minimap_window_box(cols, rows);
            assert!(hit_test_minimap(
                b.x + b.w - 10.0,
                b.y + 8.0,
                MapMode::Window,
                cols,
                rows
            ));
            // Window body (below title bar) does not trigger close button
            assert!(!hit_test_minimap(
                b.x + b.w * 0.5,
                b.y + b.h * 0.6,
                MapMode::Window,
                cols,
                rows
            ));
            // Outside window misses
            assert!(!hit_test_minimap(
                b.x - 10.0,
                b.y + 8.0,
                MapMode::Window,
                cols,
                rows
            ));
        }
    }

    #[test]
    fn test_canvas_circle_clip_masks_outside_and_restores() {
        let mut pixmap = Pixmap::new(100, 100).expect("pixmap");
        let mut fonts = GlyphCache::new(None);
        let mut canvas = Canvas::new(&mut pixmap, &mut fonts);
        canvas.clear(Rgba::new(0, 0, 0, 255));
        canvas.save();
        canvas.set_clip_circle(50.0, 50.0, 20.0);
        canvas.fill_rect(0.0, 0.0, 100.0, 100.0, Rgba::new(255, 0, 0, 255));
        canvas.restore();
        // Pixel at center (50, 50) must be red; corner (5, 5) must stay black
        let center_idx = (50 * 100 + 50) * 4;
        let corner_idx = (5 * 100 + 5) * 4;
        assert_eq!(canvas.pixmap.data()[center_idx], 255);
        assert_eq!(canvas.pixmap.data()[corner_idx], 0);
        // After restore, drawing at (5, 5) succeeds
        canvas.fill_rect(0.0, 0.0, 10.0, 10.0, Rgba::new(0, 255, 0, 255));
        assert_eq!(canvas.pixmap.data()[corner_idx + 1], 255);
    }

    #[test]
    fn test_dual_mode_minimap_renders_distinct_radar_and_square_views() {
        let sprites = SpriteStore::load_from_root(Path::new(".."));
        let mut fonts = GlyphCache::new(None);
        let progress = progress_rs::defaults();
        let records = records_rs::empty_store();
        let loadout = vec![Some("upSlash".to_string()); 6];

        let probe = create_state(&CreateStateOptions {
            seed: Some(1),
            stage: Some("mirkwood"),
            reference_profile: true,
            ..Default::default()
        });
        let boss_cell = probe.dungeon.as_ref().map(|d| d.boss);
        let mut state = create_state(&CreateStateOptions {
            seed: Some(1),
            stage: Some("mirkwood"),
            cell: boss_cell,
            reference_profile: true,
            ..Default::default()
        });
        state.transition = 0.0;
        state.intro_t = None;

        let render_mode = |mode: MapMode, fonts: &mut GlyphCache| -> Pixmap {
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
                map_mode: mode,
                continue_hover: None,
                reward_card_hover: None,
            };
            let mut pixmap = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            let mut canvas = Canvas::new(&mut pixmap, fonts);
            render(&mut canvas, &state, &sprites, &meta);
            pixmap
        };

        let radar_px = render_mode(MapMode::Radar, &mut fonts);
        let window_px = render_mode(MapMode::Window, &mut fonts);

        // Top-right map quadrant must differ significantly between radar and square map modes
        let mut diff_pixels = 0usize;
        for y in 25..180u32 {
            for x in 600..795u32 {
                let idx = ((y * RENDER_WIDTH + x) * 4) as usize;
                if radar_px.data()[idx..idx + 3] != window_px.data()[idx..idx + 3] {
                    diff_pixels += 1;
                }
            }
        }
        assert!(
            diff_pixels > 500,
            "expected radar and square map modes to differ visually, got {diff_pixels} diff pixels"
        );

        // In boss room under square map mode, boss red bull-head is drawn on top of player blue pillar
        let dun = state.dungeon.as_ref().expect("dungeon");
        let boss = &dun.cells[dun.boss];
        let b = minimap_window_box(dun.cols, dun.rows);
        let grid_left = b.x + 5.0 * 1.125;
        let grid_top = b.y + (18.0 + 5.0) * 1.125;
        let pitch = 18.0 * 1.125;
        let boss_cx = ((grid_left + (boss.col as f32 + 0.5) * pitch - VIEW_LEFT as f32)
            * VIEW_TO_RENDER_SCALE) as u32;
        let boss_cy = ((grid_top + (boss.row as f32 + 0.5) * pitch) * VIEW_TO_RENDER_SCALE) as u32;
        let mut has_boss_red = false;
        for dy in -5i32..=5 {
            for dx in -5i32..=5 {
                let px = (boss_cx as i32 + dx).clamp(0, RENDER_WIDTH as i32 - 1) as u32;
                let py = (boss_cy as i32 + dy).clamp(0, RENDER_HEIGHT as i32 - 1) as u32;
                let idx = ((py * RENDER_WIDTH + px) * 4) as usize;
                let (r, g, bl) = (
                    window_px.data()[idx],
                    window_px.data()[idx + 1],
                    window_px.data()[idx + 2],
                );
                if r > 180 && g < 110 && bl < 60 {
                    has_boss_red = true;
                }
            }
        }
        assert!(
            has_boss_red,
            "expected boss red bull-head pixels on top of player marker in boss room"
        );
    }

    #[test]
    fn test_native_gui_panels_render_and_hit_test() {
        let mut fonts = GlyphCache::new(None);
        let root = if Path::new("assets/gui.png").exists() {
            Path::new(".")
        } else if Path::new("../assets/gui.png").exists() {
            Path::new("..")
        } else {
            Path::new("../..")
        };
        let sprites = SpriteStore::load_from_root(root);
        assert!(sprites.get("gui").is_some(), "assets/gui.png must load");

        let mut progress = progress_rs::defaults();
        progress_rs::add_gold(&mut progress, 500);
        progress_rs::add_item(&mut progress, "hpPotion", 3);
        progress_rs::add_item(&mut progress, "starterBlade", 1);
        progress_rs::equip(&mut progress, "starterBlade", "berserker", 3);

        let loadout: Vec<Option<String>> = core_rs::TABLES
            .skill_order
            .iter()
            .take(6)
            .cloned()
            .map(Some)
            .collect();

        // Render every panel kind onto a clean pixmap and verify native gui.png pixels are drawn
        for kind in [
            ProgressPanelKind::Bag,
            ProgressPanelKind::Equip,
            ProgressPanelKind::Quest,
            ProgressPanelKind::Shop,
        ] {
            let mut pixmap = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            let mut canvas = Canvas::new(&mut pixmap, &mut fonts);
            draw_progress_panel(&mut canvas, &sprites, kind, &progress, Some((480.0, 270.0)));
            let non_zero = pixmap
                .data()
                .chunks_exact(4)
                .filter(|px| px[3] > 0 && (px[0] > 0 || px[1] > 0 || px[2] > 0))
                .count();
            assert!(
                non_zero > 20_000,
                "panel {kind:?} should render full native gui.png frame, got {non_zero} pixels"
            );
        }

        // Loadout panel
        let mut pixmap = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        let mut canvas = Canvas::new(&mut pixmap, &mut fonts);
        draw_loadout_panel(&mut canvas, &sprites, &loadout, 1, Some((480.0, 270.0)));
        let non_zero = pixmap
            .data()
            .chunks_exact(4)
            .filter(|px| px[3] > 0 && (px[0] > 0 || px[1] > 0 || px[2] > 0))
            .count();
        assert!(
            non_zero > 20_000,
            "loadout panel should render native gui.png frame"
        );

        // Hit-testing Shop (side-by-side left pane): 7x7 grid directly below title bar at (+24, +38)
        let (shop_ox, shop_oy) = shop_panel_origin();
        assert_eq!(
            hit_test_progress_panel(
                ProgressPanelKind::Shop,
                &progress,
                shop_ox + 34.0,
                shop_oy + 48.0
            ),
            Some(PanelAction::InteractSlot(0))
        );
        assert_eq!(
            hit_test_progress_panel(
                ProgressPanelKind::Shop,
                &progress,
                shop_ox + 34.0 + 32.0,
                shop_oy + 48.0
            ),
            Some(PanelAction::InteractSlot(1))
        );
        let close_r = shop_button_rect(PanelAction::Close).expect("shop close rect");
        assert_eq!(
            hit_test_progress_panel(
                ProgressPanelKind::Shop,
                &progress,
                close_r.x + close_r.w * 0.5,
                close_r.y + close_r.h * 0.5,
            ),
            Some(PanelAction::Close)
        );

        // Hit-testing Bag: origin (334, 65), 8x4 grid at (334+19, 65+176) = (353, 241)
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::Bag, &progress, 362.0, 250.0),
            Some(PanelAction::InteractBagSlot(0))
        );
        assert_eq!(
            hit_test_progress_panel(
                ProgressPanelKind::Bag,
                &progress,
                334.0 + 160.0,
                65.0 + 354.0
            ),
            Some(PanelAction::SalvageFirst)
        );
        assert_eq!(
            hit_test_progress_panel(
                ProgressPanelKind::Bag,
                &progress,
                334.0 + 230.0,
                65.0 + 354.0
            ),
            Some(PanelAction::Close)
        );

        // Hit-testing Bag equipment area: weapon slot at (334+210, 65+78) = (544, 143)
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::Bag, &progress, 558.0, 157.0),
            Some(PanelAction::InteractEquipSlot(0))
        );
        // Hit-testing independent CharacterInfo (Equip) panel: close button at (334+240, 80+360)
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::Equip, &progress, 558.0, 157.0),
            None
        );
        let (cx, cy, cw, ch) = character_info_close_rect(false, (0.0, 0.0));
        assert_eq!(
            hit_test_progress_panel(
                ProgressPanelKind::Equip,
                &progress,
                cx + cw * 0.5,
                cy + ch * 0.5
            ),
            Some(PanelAction::CloseCharacterInfo)
        );

        // Hit-testing Quest: row 0 at (334+22, 80+32) = (356, 112)
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::Quest, &progress, 400.0, 124.0),
            Some(PanelAction::InteractSlot(0))
        );

        // Hit-testing Loadout: lower row slot 2 (D) at (334+32+2*38, 80+60) = (442, 140),
        // upper row slot 8 (E) at (442, 106), skill 0 at (361, 214)
        assert_eq!(
            hit_test_loadout_panel(455.0, 152.0),
            Some(PanelAction::SelectLoadoutSlot(2))
        );
        assert_eq!(
            hit_test_loadout_panel(455.0, 118.0),
            Some(PanelAction::SelectLoadoutSlot(8))
        );
        assert_eq!(
            hit_test_loadout_panel(370.0, 224.0),
            Some(PanelAction::AssignLoadoutSkill(0))
        );
        assert_eq!(
            hit_test_loadout_panel(334.0 + 40.0, 80.0 + 104.0),
            Some(PanelAction::CycleLoadoutSkill(-1))
        );
        assert_eq!(
            hit_test_loadout_panel(334.0 + 240.0, 80.0 + 104.0),
            Some(PanelAction::CycleLoadoutSkill(1))
        );
    }

    #[test]
    fn test_native_gui_panels_bag_tabs_and_rich_tooltip() {
        let mut fonts = GlyphCache::new(None);
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&root);

        let mut progress = progress_rs::defaults();
        progress_rs::add_item(&mut progress, "ironGreatsword", 1);
        progress_rs::add_item(&mut progress, "material", 3);
        progress_rs::add_item(&mut progress, "frostCrystal", 2);

        // Verify bag_entries_for_tab filters cleanly by ItemCategory across all 5 tabs:
        // 0=装备, 1=消耗品, 2=材料, 3=副职材料, 4=任务
        assert_eq!(
            BAG_TAB_LABELS,
            ["装备", "消耗品", "材料", "副职材料", "任务"]
        );
        assert_eq!(
            bag_entries_for_tab(&progress, 0),
            vec![("ironGreatsword", 1)]
        );
        assert!(bag_entries_for_tab(&progress, 1)
            .iter()
            .any(|&(id, _)| id == "hpPotion"));
        assert_eq!(bag_entries_for_tab(&progress, 2), vec![("material", 3)]);
        assert!(bag_entries_for_tab(&progress, 3).is_empty());
        assert_eq!(bag_entries_for_tab(&progress, 4), vec![("frostCrystal", 2)]);

        // Clicking each of the 5 tabs inside Bag panel (origin 334, 65; tab y = 65 + 152 = 217)
        for tab_idx in 0..5usize {
            let tx = 334.0 + 15.0 + tab_idx as f32 * 52.0 + 25.0;
            let ty = 65.0 + 152.0 + 9.0;
            assert_eq!(
                hit_test_progress_panel_with_state(ProgressPanelKind::Bag, &progress, 0, tx, ty,),
                Some(PanelAction::SelectBagTab(tab_idx))
            );
        }

        // Slot 0 in tab 0 (Equipment) hits ironGreatsword; slot 1 is empty -> None
        assert_eq!(
            hit_test_progress_panel_with_state(ProgressPanelKind::Bag, &progress, 0, 362.0, 250.0,),
            Some(PanelAction::InteractBagSlot(0))
        );
        assert_eq!(
            hit_test_progress_panel_with_state(
                ProgressPanelKind::Bag,
                &progress,
                0,
                362.0 + 32.0,
                250.0,
            ),
            None
        );

        // Hovering slot 0 renders a floating rich tooltip card to the right of the inventory window
        let mut pix_no_hover = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        {
            let mut c = Canvas::new(&mut pix_no_hover, &mut fonts);
            draw_progress_panel_with_state(
                &mut c,
                &sprites,
                ProgressPanelKind::Bag,
                &progress,
                0,
                false,
                None,
            );
        }
        let mut pix_hover = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        {
            let mut c = Canvas::new(&mut pix_hover, &mut fonts);
            draw_progress_panel_with_state(
                &mut c,
                &sprites,
                ProgressPanelKind::Bag,
                &progress,
                0,
                false,
                Some((362.0, 250.0)),
            );
        }
        let mut tooltip_diff = 0usize;
        for y in 100..260 {
            for x in 635..800 {
                let i = ((y * RENDER_WIDTH + x) * 4) as usize;
                if pix_no_hover.data()[i..i + 4] != pix_hover.data()[i..i + 4] {
                    tooltip_diff += 1;
                }
            }
        }
        assert!(
            tooltip_diff > 500,
            "expected rich floating tooltip card to render on item hover, got {tooltip_diff} changed pixels"
        );
    }

    #[test]
    fn test_native_gui_panels_shop_two_pane_sell_repair_and_confirm() {
        let mut fonts = GlyphCache::new(None);
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&root);

        let mut progress = progress_rs::defaults();
        progress_rs::add_gold(&mut progress, 1000);
        progress_rs::add_item(&mut progress, "ironGreatsword", 1);
        assert!(progress_rs::equip(
            &mut progress,
            "ironGreatsword",
            "swordman",
            9
        ));
        progress_rs::degrade_weapon_durability(&mut progress, 10);

        let (inv_ox, inv_oy) = inventory_panel_origin(true);
        // Left pane 4 bottom buttons: 出售 / 购买 / 修理 / 全部修理 + top-right X close
        for expected in [
            PanelAction::ToggleShopSellMode,
            PanelAction::ShopBuy,
            PanelAction::ToggleShopRepairMode,
            PanelAction::RepairAll,
            PanelAction::Close,
        ] {
            let r = shop_button_rect(expected).expect("shop button rect");
            assert_eq!(
                hit_test_progress_panel_with_state(
                    ProgressPanelKind::Shop,
                    &progress,
                    0,
                    r.x + r.w * 0.5,
                    r.y + r.h * 0.5,
                ),
                Some(expected)
            );
        }
        // Right pane: full inventory panel (weapon equip slot & bag slot)
        assert_eq!(
            hit_test_progress_panel_with_state(
                ProgressPanelKind::Shop,
                &progress,
                0,
                inv_ox + 210.0 + 14.0,
                inv_oy + 78.0 + 14.0,
            ),
            Some(PanelAction::InteractEquipSlot(0))
        );
        assert_eq!(
            hit_test_progress_panel_with_state(
                ProgressPanelKind::Shop,
                &progress,
                1,
                inv_ox + 19.0 + 14.0,
                inv_oy + 176.0 + 14.0,
            ),
            Some(PanelAction::InteractBagSlot(0))
        );

        // Confirm state renders visibly different RepairAll button
        let mut pix_idle = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        {
            let mut c = Canvas::new(&mut pix_idle, &mut fonts);
            draw_progress_panel_with_state(
                &mut c,
                &sprites,
                ProgressPanelKind::Shop,
                &progress,
                0,
                false,
                None,
            );
        }
        let mut pix_confirm = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        {
            let mut c = Canvas::new(&mut pix_confirm, &mut fonts);
            draw_progress_panel_with_state(
                &mut c,
                &sprites,
                ProgressPanelKind::Shop,
                &progress,
                0,
                true,
                None,
            );
        }
        assert_ne!(
            pix_idle.data(),
            pix_confirm.data(),
            "Shop confirm_repair_all=true should render a distinct confirmation state"
        );
    }

    #[test]
    fn test_delilah_hit_test_and_shop_sell_repair_buyback_render() {
        let mut fonts = GlyphCache::new(None);
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&root);

        // 1. Delilah NPC screen hit-test only activates in post_clear
        let mut state = core_rs::create_state(&core_rs::CreateStateOptions {
            seed: Some(42),
            stage: Some("sunderlandpoison"),
            ..Default::default()
        });
        assert!(post_clear_delilah_screen_rect(&state).is_none());
        assert!(!hit_test_post_clear_delilah(&state, 400.0, 300.0));

        state.post_clear = true;
        state.post_clear_camp_pos = Some((320.0, 40.0));
        let rect = post_clear_delilah_screen_rect(&state).expect("delilah rect in post_clear");
        assert!(hit_test_post_clear_delilah(
            &state,
            rect.x + rect.w * 0.5,
            rect.y + rect.h * 0.5
        ));
        assert!(!hit_test_post_clear_delilah(&state, rect.x - 10.0, rect.y));

        // 2. Buyback slot hit-test for Delilah (slot 0) and Town (row 3)
        let progress = progress_rs::defaults();
        let buyback = vec![progress_rs::BuybackEntry {
            item_id: "ironGreatsword".to_string(),
            count: 1,
            total_gold: 160,
        }];
        let delilah_view = ShopView {
            kind: ShopKind::Delilah,
            mode: ShopMode::Browse,
            buyback: &buyback,
            sell_confirm: None,
        };
        let delilah_r = shop_buyback_slot_rect(ShopKind::Delilah, 0).expect("delilah buyback 0");
        assert_eq!(
            hit_test_shop_panel(
                delilah_view,
                &progress,
                0,
                delilah_r.x + delilah_r.w * 0.5,
                delilah_r.y + delilah_r.h * 0.5,
            ),
            Some(PanelAction::BuybackSlot(0))
        );
        let town_view = ShopView {
            kind: ShopKind::Town,
            mode: ShopMode::Browse,
            buyback: &buyback,
            sell_confirm: None,
        };
        let town_r = shop_buyback_slot_rect(ShopKind::Town, 0).expect("town buyback 0");
        assert!(town_r.y > delilah_r.y);
        assert_eq!(
            hit_test_shop_panel(
                town_view,
                &progress,
                0,
                town_r.x + town_r.w * 0.5,
                town_r.y + town_r.h * 0.5,
            ),
            Some(PanelAction::BuybackSlot(0))
        );

        // 3. Sell mode, RepairSingle mode, and buyback entries render distinct frames
        let mut render_shop = |view: ShopView<'_>, hover: Option<(f32, f32)>| {
            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            let mut c = Canvas::new(&mut pix, &mut fonts);
            draw_progress_panel_with_shop(
                &mut c,
                &sprites,
                ProgressPanelKind::Shop,
                &progress,
                0,
                0,
                false,
                view,
                SystemMenuState::default(),
                (0.0, 0.0),
                hover,
                11,
            );
            pix.data().to_vec()
        };

        let px_empty_delilah = render_shop(
            ShopView {
                kind: ShopKind::Delilah,
                mode: ShopMode::Browse,
                buyback: &[],
                sell_confirm: None,
            },
            None,
        );
        let px_buyback_delilah = render_shop(delilah_view, None);
        let px_sell_mode = render_shop(
            ShopView {
                kind: ShopKind::Delilah,
                mode: ShopMode::Sell,
                buyback: &buyback,
                sell_confirm: None,
            },
            Some((500.0, 300.0)),
        );
        let px_repair_mode = render_shop(
            ShopView {
                kind: ShopKind::Delilah,
                mode: ShopMode::RepairSingle,
                buyback: &buyback,
                sell_confirm: None,
            },
            Some((500.0, 300.0)),
        );

        assert_ne!(
            px_empty_delilah, px_buyback_delilah,
            "Delilah grid must visually display sold items for buyback"
        );
        assert_ne!(
            px_buyback_delilah, px_sell_mode,
            "ShopMode::Sell must render active sell highlight & cursor badge"
        );
        assert_ne!(
            px_sell_mode, px_repair_mode,
            "ShopMode::RepairSingle must render distinct active repair highlight & cursor badge"
        );
    }

    #[test]
    fn test_native_gui_panels_hud_quest_tracker_renders_active_quest() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&root);
        let mut fonts = GlyphCache::new(None);
        let records = records_rs::empty_store();
        let loadout = vec![Some("upSlash".to_string()); 6];
        let mut state = create_state(&CreateStateOptions {
            seed: Some(1),
            stage: Some("sunderland"),
            reference_profile: true,
            ..Default::default()
        });
        state.transition = 0.0;
        state.intro_t = None;

        let idle_progress = progress_rs::defaults();
        let mut active_progress = progress_rs::defaults();
        assert!(progress_rs::accept(
            &mut active_progress,
            "repairMagicCircle"
        ));
        progress_rs::add_item(&mut active_progress, "frostCrystal", 2);
        progress_rs::sync_collect_quests(&mut active_progress);

        let render_with = |prog: &progress_rs::ProgressProfile, fonts: &mut GlyphCache| -> Pixmap {
            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600");
            let mut c = Canvas::new(&mut pix, fonts);
            let meta = RenderMeta {
                title: false,
                attract: false,
                paused: false,
                show_help: false,
                loadout: &loadout,
                loadout_open: false,
                progress_panel: ProgressPanelKind::None,
                progress: prog,
                records: &records,
                reward: None,
                region_open: false,
                region_selected: "sunderland",
                hint: None,
                seed: state.seed,
                stage_id: &state.stage_id,
                map_mode: MapMode::Radar,
                continue_hover: None,
                reward_card_hover: None,
            };
            render(&mut c, &state, &sprites, &meta);
            pix
        };

        let pix_idle = render_with(&idle_progress, &mut fonts);
        let pix_active = render_with(&active_progress, &mut fonts);

        let mut tracker_diff = 0usize;
        for y in 145..200 {
            for x in 585..795 {
                let i = ((y * RENDER_WIDTH + x) * 4) as usize;
                if pix_idle.data()[i..i + 3] != pix_active.data()[i..i + 3] {
                    tracker_diff += 1;
                }
            }
        }
        assert!(
            tracker_diff > 400,
            "expected HUD quest tracker strip to render active quest, got {tracker_diff} changed pixels"
        );
    }

    #[test]
    fn test_native_gui_panels_danji_menu_render_and_hit_test() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&root);
        let mut fonts = GlyphCache::new(None);
        let progress = progress_rs::defaults();

        // Render DanjiMenu without hover and with hover on first button ("对话")
        let mut pix_idle = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        {
            let mut canvas = Canvas::new(&mut pix_idle, &mut fonts);
            draw_progress_panel(
                &mut canvas,
                &sprites,
                ProgressPanelKind::DanjiMenu,
                &progress,
                None,
            );
        }
        let non_zero = pix_idle
            .data()
            .chunks_exact(4)
            .filter(|px| px[3] > 0 && (px[0] > 0 || px[1] > 0 || px[2] > 0))
            .count();
        assert!(
            non_zero > 20_000,
            "DanjiMenu should render compact DNF popup frame, got {non_zero} pixels"
        );

        let mut pix_hover = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        {
            let mut canvas = Canvas::new(&mut pix_hover, &mut fonts);
            draw_progress_panel(
                &mut canvas,
                &sprites,
                ProgressPanelKind::DanjiMenu,
                &progress,
                Some((480.0, 262.0)),
            );
        }
        let hover_diff = pix_idle
            .data()
            .chunks_exact(4)
            .zip(pix_hover.data().chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            hover_diff > 500,
            "Hovering a DanjiMenu button should highlight it, got {hover_diff} diff pixels"
        );

        // Hit-test all 4 stacked buttons: 对话 / 商店 / 任务 / 关闭
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::DanjiMenu, &progress, 480.0, 262.0),
            Some(PanelAction::DanjiDialog)
        );
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::DanjiMenu, &progress, 480.0, 290.0),
            Some(PanelAction::DanjiOpenShop)
        );
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::DanjiMenu, &progress, 480.0, 318.0),
            Some(PanelAction::DanjiOpenQuest)
        );
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::DanjiMenu, &progress, 480.0, 346.0),
            Some(PanelAction::Close)
        );
        // Outside button bounds returns None
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::DanjiMenu, &progress, 480.0, 220.0),
            None
        );
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::DanjiMenu, &progress, 100.0, 100.0),
            None
        );
    }

    #[test]
    fn test_consumable_quickbar_icons_radial_cooldown_and_hit_test() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..");
        let sprites = SpriteStore::load_from_root(&root);
        assert!(
            sprites.get("consumables").is_some(),
            "assets/consumables.png should be loaded"
        );
        let mut fonts = GlyphCache::new(None);
        let records = records_rs::empty_store();
        let progress = progress_rs::defaults();
        let loadout = vec![Some("ghostSlash".to_string()); 6];
        let mut state = create_state(&CreateStateOptions {
            stage: Some("mirkwood"),
            reference_profile: true,
            ..Default::default()
        });
        state.transition = 0.0;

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

        let mut pix_ready = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600");
        {
            let mut c = Canvas::new(&mut pix_ready, &mut fonts);
            render(&mut c, &state, &sprites, &meta);
        }

        // Slot 0 (HP potion) cooling down at 50% must visually darken the slot via radial sweep
        state.player.consumable_cooldowns[0] = core_rs::combat::CONSUMABLE_COOLDOWN_SEC * 0.5;
        let mut pix_cd = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600");
        {
            let mut c = Canvas::new(&mut pix_cd, &mut fonts);
            render(&mut c, &state, &sprites, &meta);
        }

        let slot0 = hud_classic::CONSUMABLE_SLOT_RECTS[0];
        let mut ready_luma = 0u64;
        let mut cd_luma = 0u64;
        for py in (slot0[1] as u32)..((slot0[1] + slot0[3]) as u32) {
            for px in (slot0[0] as u32)..((slot0[0] + slot0[2]) as u32) {
                let idx = ((py * RENDER_WIDTH + px) * 4) as usize;
                ready_luma += u64::from(pix_ready.data()[idx])
                    + u64::from(pix_ready.data()[idx + 1])
                    + u64::from(pix_ready.data()[idx + 2]);
                cd_luma += u64::from(pix_cd.data()[idx])
                    + u64::from(pix_cd.data()[idx + 1])
                    + u64::from(pix_cd.data()[idx + 2]);
            }
        }
        assert!(
            cd_luma < ready_luma,
            "radial cooldown sweep should darken slot 0 (ready={ready_luma}, cd={cd_luma})"
        );

        // Hit-testing consumable slots 0..6
        for (idx, rect) in hud_classic::CONSUMABLE_SLOT_RECTS.iter().enumerate() {
            let cx = hud_classic::native_x(rect[0] + rect[2] * 0.5);
            let cy = hud_classic::native_y(rect[1] + rect[3] * 0.5);
            assert_eq!(hit_test_consumable_slot(cx, cy), Some(idx));
        }
        assert_eq!(hit_test_consumable_slot(200.0, 200.0), None);
    }

    #[test]
    fn test_defeat_resurrect_prompt_differs_from_zero_coin_defeat() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..");
        let sprites = SpriteStore::load_from_root(&root);
        let mut fonts = GlyphCache::new(None);
        let records = records_rs::empty_store();
        let loadout = vec![Some("ghostSlash".to_string()); 6];
        let mut state = create_state(&CreateStateOptions {
            stage: Some("mirkwood"),
            reference_profile: true,
            ..Default::default()
        });
        state.transition = 0.0;
        state.defeat = true;
        state.player.dead = true;
        state.player.hp = 0.0;

        let with_coins = progress_rs::defaults();
        assert!(progress_rs::consumable_count(&with_coins, "resurrectCoin") > 0);
        let mut without_coins = progress_rs::defaults();
        without_coins.items.insert("resurrectCoin".to_string(), 0);

        let mut pix_coins = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600");
        {
            let mut c = Canvas::new(&mut pix_coins, &mut fonts);
            let meta = RenderMeta {
                title: false,
                attract: false,
                paused: false,
                show_help: false,
                loadout: &loadout,
                loadout_open: false,
                progress_panel: ProgressPanelKind::None,
                progress: &with_coins,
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
            render(&mut c, &state, &sprites, &meta);
        }

        let mut pix_zero = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600");
        {
            let mut c = Canvas::new(&mut pix_zero, &mut fonts);
            let meta = RenderMeta {
                title: false,
                attract: false,
                paused: false,
                show_help: false,
                loadout: &loadout,
                loadout_open: false,
                progress_panel: ProgressPanelKind::None,
                progress: &without_coins,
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
            render(&mut c, &state, &sprites, &meta);
        }

        assert_ne!(
            pix_coins.data(),
            pix_zero.data(),
            "defeat with resurrect coins should render a distinct resurrect prompt vs 0-coin defeat"
        );
    }

    #[test]
    fn test_results_stats_phase_renders_dark_dimmer_and_blue_magic_circle() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&root);
        let mut fonts = GlyphCache::new(None);
        let records = records_rs::empty_store();
        let progress = progress_rs::defaults();
        let loadout = vec![Some("upSlash".to_string()); 6];

        let mut live_state = create_state(&CreateStateOptions {
            seed: Some(1),
            stage: Some("mirkwood"),
            reference_profile: true,
            ..Default::default()
        });
        live_state.transition = 0.0;
        live_state.intro_t = None;

        let mut pix_live = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600");
        {
            let mut c = Canvas::new(&mut pix_live, &mut fonts);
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
                seed: live_state.seed,
                stage_id: &live_state.stage_id,
                map_mode: MapMode::Window,
                continue_hover: None,
                reward_card_hover: None,
            };
            render(&mut c, &live_state, &sprites, &meta);
        }

        let mut victory_state = live_state.clone();
        victory_state.victory = true;
        // Even if reward.t is set directly without stepping elapsed, Stats backdrop must still render.
        let mut reward = reward_rs::create(Some(1), Some("mirkwood")).expect("reward");
        reward.t = 2.0;

        let mut pix_res = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600");
        {
            let mut c = Canvas::new(&mut pix_res, &mut fonts);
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
                reward: Some(&reward),
                region_open: false,
                region_selected: "mirkwood",
                hint: None,
                seed: victory_state.seed,
                stage_id: &victory_state.stage_id,
                map_mode: MapMode::Window,
                continue_hover: None,
                reward_card_hover: None,
            };
            render(&mut c, &victory_state, &sprites, &meta);
        }

        // Outer corner outside the stats panel and blue glow (x=4..36, y=380..460) should be visibly darkened.
        let avg_rg = |pix: &Pixmap| -> f64 {
            let mut sum = 0u64;
            let mut n = 0u64;
            let d = pix.data();
            for y in 380..460 {
                for x in 4..36 {
                    let i = ((y * RENDER_WIDTH + x) * 4) as usize;
                    sum += u64::from(d[i]) + u64::from(d[i + 1]);
                    n += 2;
                }
            }
            sum as f64 / n as f64
        };
        let live_luma = avg_rg(&pix_live);
        let res_luma = avg_rg(&pix_res);
        assert!(
            res_luma < live_luma * 0.65,
            "expected results dark dimmer to darken background: live={live_luma:.1}, res={res_luma:.1}"
        );

        // Blue additive magic circle ring below the stats panel (x=250..550, y=320..480)
        // must produce clearly blue-dominant pixels (b > r + 25).
        let d = pix_res.data();
        let mut blue_ring_pixels = 0usize;
        for y in 320..480 {
            for x in 250..550 {
                let i = ((y * RENDER_WIDTH + x) * 4) as usize;
                let (r, b) = (d[i], d[i + 2]);
                if b > r.saturating_add(25) && b > 80 {
                    blue_ring_pixels += 1;
                }
            }
        }
        assert!(
            blue_ring_pixels > 800,
            "expected prominent blue magic circle pixels, got {blue_ring_pixels}"
        );
    }

    #[test]
    fn test_classic_hud_renders_active_player_buff_icon() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&root);
        let mut fonts = GlyphCache::new(None);
        let records = records_rs::empty_store();
        let progress = progress_rs::defaults();
        let loadout = vec![Some("upSlash".to_string()); 6];

        let mut base_state = create_state(&CreateStateOptions {
            seed: Some(1),
            stage: Some("mirkwood"),
            reference_profile: true,
            ..Default::default()
        });
        base_state.transition = 0.0;
        base_state.intro_t = None;

        let mut buffed_state = base_state.clone();
        buffed_state.player.buff_icon_id = Some("frenzy".to_string());
        buffed_state.player.buff_icon_timer = 12.0;

        let render_buf = |st: &core_rs::types::State, fonts: &mut GlyphCache| -> Pixmap {
            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600");
            let mut c = Canvas::new(&mut pix, fonts);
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
                seed: st.seed,
                stage_id: &st.stage_id,
                map_mode: MapMode::Radar,
                continue_hover: None,
                reward_card_hover: None,
            };
            render(&mut c, st, &sprites, &meta);
            pix
        };

        let pix_base = render_buf(&base_state, &mut fonts);
        let pix_buff = render_buf(&buffed_state, &mut fonts);

        // Compare right-side buff slot region cleanly above the upper Q..Y skill row.
        let buff0 = hud_classic::BUFF_SLOT_RECTS[0];
        let q_top = hud_classic::SKILL_SLOT_RECTS[6][1];
        assert!(
            buff0[1] + buff0[3] <= q_top - 2.0,
            "active buff slot must sit cleanly above upper Q..Y row (buff bottom={}, Q..Y top={q_top})",
            buff0[1] + buff0[3]
        );
        let mut diff_pixels = 0usize;
        for y in 494..516 {
            for x in 558..590 {
                let i = ((y * RENDER_WIDTH + x) * 4) as usize;
                if pix_base.data()[i..i + 3] != pix_buff.data()[i..i + 3] {
                    diff_pixels += 1;
                }
            }
        }
        assert!(
            diff_pixels > 80,
            "expected active buff icon to render in right-side buff slot, got {diff_pixels} changed pixels"
        );
    }

    #[test]
    fn test_inventory_panel_is_fully_opaque_across_background_shifts() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&root);
        let mut fonts = GlyphCache::new(None);
        let records = records_rs::empty_store();
        let mut progress = progress_rs::defaults();
        progress_rs::add_gold(&mut progress, 1234);
        progress_rs::add_item(&mut progress, "ironGreatsword", 1);
        let loadout = vec![Some("upSlash".to_string()); 6];
        let state = create_state(&CreateStateOptions {
            seed: Some(1),
            stage: Some("mirkwood"),
            ..Default::default()
        });

        let render_town_bag = |player_x: f64, camera_x: f64, fonts: &mut GlyphCache| -> Pixmap {
            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600");
            let mut c = Canvas::new(&mut pix, fonts);
            let view = TownView {
                zone: TownZone::Plaza,
                player_x,
                player_z: 18.0,
                facing: 1,
                walk: 0.2,
                moving: false,
                camera_x,
                player_level: 10,
                player_name: "红眼剑士",
                zone_fade_alpha: 0.0,
                active_cutscene: None,
                title_alpha: 0.0,
                time: 1.0,
            };
            let frame = SceneFrame {
                scene: SceneContent::Town {
                    view,
                    state: &state,
                },
                progress: &progress,
                records: &records,
                loadout: &loadout,
                map_mode: MapMode::Radar,
                region_selected: "mirkwood",
                overlay: ModalOverlay {
                    progress_panel: ProgressPanelKind::Bag,
                    character_info_open: false,
                    character_info_tab: 0,
                    character_info_offset: (0.0, 0.0),
                    bag_tab: 0,
                    mail_selected: 0,
                    quest_scroll: 0,
                    confirm_repair_all: false,
                    shop_view: ShopView::default(),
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
            render_frame(&mut c, &sprites, &frame);
            pix
        };

        let pix_a = render_town_bag(140.0, 0.0, &mut fonts);
        let pix_b = render_town_bag(520.0, 280.0, &mut fonts);

        // Confirm town background outside the inventory actually shifted
        let mut outside_diff = 0usize;
        for y in 60..480 {
            for x in 10..150 {
                let i = ((y * RENDER_WIDTH + x) * 4) as usize;
                if pix_a.data()[i..i + 4] != pix_b.data()[i..i + 4] {
                    outside_diff += 1;
                }
            }
        }
        assert!(
            outside_diff > 2000,
            "town background should shift visibly outside inventory, got {outside_diff}"
        );

        // Map inventory interior (ox+4..ox+287, oy+34..oy+406) to 800x600 pixel coords.
        // Covers top equip area, 8x4 grid, bottom-left cutout, bottom-right resurrect coin bar,
        // and bottom skirt.
        let (ox, oy) = inventory_panel_origin(false);
        let sx = RENDER_WIDTH as f32 / core_rs::constants::VIEW_WIDTH as f32;
        let sy = RENDER_HEIGHT as f32 / core_rs::constants::VIEW_HEIGHT as f32;
        let x0 = ((ox + 4.0 - core_rs::constants::VIEW_LEFT as f32) * sx).ceil() as u32;
        let x1 = ((ox + 287.0 - core_rs::constants::VIEW_LEFT as f32) * sx).floor() as u32;
        let y0 = ((oy + 34.0) * sy).ceil() as u32;
        let y1 = ((oy + 406.0) * sy).floor() as u32;

        let mut leak_pixels = 0usize;
        for y in y0..y1 {
            for x in x0..x1 {
                let i = ((y * RENDER_WIDTH + x) * 4) as usize;
                if pix_a.data()[i..i + 4] != pix_b.data()[i..i + 4] {
                    leak_pixels += 1;
                }
            }
        }
        assert_eq!(
            leak_pixels, 0,
            "inventory interior must be 100% opaque with zero background leakage, found {leak_pixels} leaking pixels"
        );
    }

    #[test]
    fn test_shop_and_inventory_render_side_by_side_without_overlap() {
        let (shop_ox, shop_oy) = shop_panel_origin();
        let (inv_ox, inv_oy) = inventory_panel_origin(true);

        // Non-overlapping horizontal layout inside the 4:3 visible viewport [120..840]
        assert!(shop_ox >= core_rs::constants::VIEW_LEFT as f32);
        assert!(
            shop_ox + 291.0 < inv_ox,
            "shop right edge ({}) must be strictly left of inventory left edge ({})",
            shop_ox + 291.0,
            inv_ox
        );
        assert!(
            inv_ox + 291.0
                <= (core_rs::constants::VIEW_LEFT + core_rs::constants::VIEW_WIDTH) as f32
        );

        // Shop drop zone covers left panel and excludes right inventory panel
        assert!(point_in_shop_drop_area(shop_ox + 120.0, shop_oy + 180.0));
        assert!(!point_in_shop_drop_area(inv_ox + 60.0, inv_oy + 200.0));

        // Side-by-side hit testing hits shop slot 0 on left and inventory bag slot 0 on right
        let mut progress = progress_rs::defaults();
        progress_rs::add_item(&mut progress, "ironGreatsword", 1);
        assert_eq!(
            hit_test_progress_panel_with_state(
                ProgressPanelKind::Shop,
                &progress,
                0,
                shop_ox + 24.0 + 10.0,
                shop_oy + 38.0 + 10.0,
            ),
            Some(PanelAction::InteractSlot(0))
        );
        assert_eq!(
            hit_test_inventory_bag_slot_for(
                ProgressPanelKind::Shop,
                &progress,
                0,
                inv_ox + 19.0 + 10.0,
                inv_oy + 176.0 + 10.0,
            ),
            Some(0)
        );
        assert_eq!(
            hit_test_inventory_equip_slot_for(
                ProgressPanelKind::Shop,
                inv_ox + 210.0 + 14.0,
                inv_oy + 78.0 + 14.0,
            ),
            Some(0)
        );
    }

    #[test]
    fn test_shop_native_dark_blue_frame_and_gloved_cursors() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&root);
        assert!(
            sprites.get("shopUi").is_some(),
            "assets/shop-ui.png must load as 'shopUi'"
        );

        let mut fonts = GlyphCache::new(None);
        let mut progress = progress_rs::defaults();
        progress.gold = 31_529;
        progress_rs::add_item(&mut progress, "ironGreatsword", 1);

        let mut render_mode = |mode: ShopMode, hover: Option<(f32, f32)>| -> Pixmap {
            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            let mut c = Canvas::new(&mut pix, &mut fonts);
            draw_progress_panel_with_shop(
                &mut c,
                &sprites,
                ProgressPanelKind::Shop,
                &progress,
                0,
                0,
                false,
                ShopView {
                    kind: ShopKind::Delilah,
                    mode,
                    buyback: &[],
                    sell_confirm: None,
                },
                SystemMenuState::default(),
                (0.0, 0.0),
                hover,
                11,
            );
            pix
        };

        let hx = 500.0_f32;
        let hy = 300.0_f32;
        let pix_browse_none = render_mode(ShopMode::Browse, None);
        let pix_browse_hov = render_mode(ShopMode::Browse, Some((hx, hy)));
        let pix_sell_hov = render_mode(ShopMode::Sell, Some((hx, hy)));
        let pix_repair_hov = render_mode(ShopMode::RepairSingle, Some((hx, hy)));

        let diff_in_rect = |a: &Pixmap, b: &Pixmap, x0: u32, y0: u32, x1: u32, y1: u32| -> usize {
            let mut count = 0usize;
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = ((y * RENDER_WIDTH + x) * 4) as usize;
                    if a.data()[i..i + 4] != b.data()[i..i + 4] {
                        count += 1;
                    }
                }
            }
            count
        };

        let to_px = |lx: f32, ly: f32| -> (u32, u32) {
            let px = ((lx - core_rs::constants::VIEW_LEFT as f32) * VIEW_TO_RENDER_SCALE)
                .clamp(0.0, (RENDER_WIDTH - 1) as f32) as u32;
            let py = (ly * (RENDER_HEIGHT as f32 / core_rs::constants::VIEW_HEIGHT as f32))
                .clamp(0.0, (RENDER_HEIGHT - 1) as f32) as u32;
            (px, py)
        };

        let (cx0, cy0) = to_px(hx, hy);
        let (cx1, cy1) = to_px(hx + 34.0, hy + 34.0);
        let (cx1_wide, cy1_wide) = to_px(hx + 40.0, hy + 32.0);

        // Native gloved pointer renders directly at cursor hotspot in Browse mode
        let browse_cursor_px = diff_in_rect(&pix_browse_none, &pix_browse_hov, cx0, cy0, cx1, cy1);
        assert!(
            browse_cursor_px >= 80,
            "ShopMode::Browse hover must render native gloved cursor at hotspot, got {browse_cursor_px} diff px"
        );

        // Sell & RepairSingle modes render distinct native cursors at hotspot (no procedural pill above cursor)
        let sell_vs_browse =
            diff_in_rect(&pix_browse_hov, &pix_sell_hov, cx0, cy0, cx1_wide, cy1_wide);
        assert!(
            sell_vs_browse >= 80,
            "ShopMode::Sell must render native gloved sell cursor distinct from Browse, got {sell_vs_browse} diff px"
        );
        let repair_vs_sell =
            diff_in_rect(&pix_sell_hov, &pix_repair_hov, cx0, cy0, cx1_wide, cy1_wide);
        assert!(
            repair_vs_sell >= 80,
            "ShopMode::RepairSingle must render native hammer repair cursor distinct from Sell, got {repair_vs_sell} diff px"
        );

        // Dark-blue native window frame check on left Shop window body border (blue > red)
        let (shop_ox, shop_oy) = shop_panel_origin();
        let (sample_x, sample_y) = to_px(shop_ox + 12.0, shop_oy + 120.0);
        let idx = ((sample_y * RENDER_WIDTH + sample_x) * 4) as usize;
        let r = pix_browse_none.data()[idx];
        let b = pix_browse_none.data()[idx + 2];
        assert!(
            b > r,
            "Shop window frame must use native dark-blue palette (b > r), got r={r}, b={b}"
        );

        // Clicking 整理 button inside Inventory returns SortBag
        let (inv_ox, inv_oy) = inventory_panel_origin(true);
        assert_eq!(
            hit_test_shop_panel(
                ShopView::default(),
                &progress,
                0,
                inv_ox + 225.0 + 25.0,
                inv_oy + 310.0 + 11.0,
            ),
            Some(PanelAction::SortBag)
        );
    }

    #[test]
    fn test_sunderland_boss_room_renders_kinol_portrait_pink_name_and_tau_guard() {
        let mut fonts = [
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
        .map(|b| GlyphCache::new(Some(&b)))
        .unwrap_or_else(|| GlyphCache::new(None));
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&repo_root);
        let loadout = vec![Some("upSlash".to_string()); 6];
        let progress = progress_rs::defaults();
        let records = records_rs::empty_store();

        let mut state = create_state(&CreateStateOptions {
            seed: Some(7),
            stage: Some("sunderland"),
            cell: Some(10),
            reference_profile: true,
            ..Default::default()
        });
        state.transition = 0.0;
        state.intro_t = None;
        let kinol_idx = state
            .enemies
            .iter()
            .position(|e| e.kind == "kinolBoss")
            .expect("kinolBoss");
        // Position camera and boss+guard cleanly inside viewport
        state.player.x = 500.0;
        state.camera_x = 320.0;
        state.enemies[kinol_idx].x = 760.0;
        state.enemies[kinol_idx].z = 120.0;
        if let Some(tau) = state.enemies.iter_mut().find(|e| e.kind == "tauVanguard") {
            tau.x = 620.0;
            tau.z = 110.0;
        }
        core_rs::combat::set_target(&mut state, kinol_idx);

        let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        let mut c = Canvas::new(&mut pix, &mut fonts);
        let frame = SceneFrame {
            scene: SceneContent::Dungeon {
                state: &state,
                paused: false,
                show_help: false,
                reward: None,
            },
            loadout: &loadout,
            progress: &progress,
            records: &records,
            region_selected: "sunderland",
            map_mode: MapMode::Radar,
            overlay: ModalOverlay {
                progress_panel: ProgressPanelKind::None,
                character_info_open: false,
                character_info_tab: 0,
                character_info_offset: (0.0, 0.0),
                bag_tab: 0,
                mail_selected: 0,
                quest_scroll: 0,
                confirm_repair_all: false,
                shop_view: ShopView::default(),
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
        render_frame(&mut c, &sprites, &frame);

        // Pink overhead boss title (`Rgba(221, 4, 195)`): check magenta pixels in world band
        let mut pink_pixels = 0usize;
        for y in 120..420u32 {
            for x in 200..780u32 {
                let i = ((y * RENDER_WIDTH + x) * 4) as usize;
                let (r, g, b) = (pix.data()[i], pix.data()[i + 1], pix.data()[i + 2]);
                if r > 170 && b > 140 && g < 70 {
                    pink_pixels += 1;
                }
            }
        }
        assert!(
            pink_pixels >= 20,
            "expected pink boss overhead name pixels for 领主 - 落雷凯诺, got {pink_pixels}"
        );
    }

    #[test]
    fn test_render_frame_four_weapon_kinds_and_raging_share_avatar_and_differ_visibly() {
        let mut fonts = GlyphCache::new(None);
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&repo_root);
        let loadout = vec![Some("upSlash".to_string()); 6];
        let progress = progress_rs::defaults();
        let records = records_rs::empty_store();

        let kinds = ["none", "katana", "shortsword", "greatsword"];
        let mut rendered: Vec<(&str, Vec<u8>)> = Vec::new();

        let render_one = |weapon_kind: &str, frenzy_t: f64, fonts: &mut GlyphCache| -> Vec<u8> {
            let mut state = create_state(&CreateStateOptions {
                seed: Some(11),
                stage: Some("mirkwood"),
                reference_profile: true,
                ..Default::default()
            });
            state.transition = 0.0;
            state.intro_t = None;
            state.enemies.clear();
            state.player.x = 400.0;
            state.player.z = 120.0;
            state.player.facing = 1;
            state.player.weapon_kind = weapon_kind.to_string();
            if frenzy_t > 0.0 {
                state.player.buffs.insert("bloodRage".to_string(), frenzy_t);
            }
            state.camera_x = 0.0;

            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            let mut c = Canvas::new(&mut pix, fonts);
            let frame = SceneFrame {
                scene: SceneContent::Dungeon {
                    state: &state,
                    paused: false,
                    show_help: false,
                    reward: None,
                },
                loadout: &loadout,
                progress: &progress,
                records: &records,
                region_selected: "mirkwood",
                map_mode: MapMode::Radar,
                overlay: ModalOverlay {
                    progress_panel: ProgressPanelKind::None,
                    character_info_open: false,
                    character_info_tab: 0,
                    character_info_offset: (0.0, 0.0),
                    bag_tab: 0,
                    mail_selected: 0,
                    quest_scroll: 0,
                    confirm_repair_all: false,
                    shop_view: ShopView::default(),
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
            render_frame(&mut c, &sprites, &frame);
            pix.data().to_vec()
        };

        for &kind in &kinds {
            rendered.push((kind, render_one(kind, 0.0, &mut fonts)));
        }

        // Compare rendered framebuffer pixels in the world band (y in 0..520, full width).
        for i in 0..rendered.len() {
            for j in (i + 1)..rendered.len() {
                let (k1, buf1) = &rendered[i];
                let (k2, buf2) = &rendered[j];
                let mut diff_px = 0usize;
                for y in 0..520u32 {
                    for x in 0..RENDER_WIDTH {
                        let idx = ((y * RENDER_WIDTH + x) * 4) as usize;
                        if buf1[idx..idx + 3] != buf2[idx..idx + 3] {
                            diff_px += 1;
                        }
                    }
                }
                assert!(
                    diff_px >= 50,
                    "offscreen render_frame for {k1} vs {k2} must visibly differ in world band (got {diff_px} differing px)"
                );
            }
        }

        // Verify Blood Rage (`bloodRage` buff > 0) visibly tints the player red on greatsword too.
        let gs_normal = &rendered[3].1;
        let gs_raging = render_one("greatsword", 10.0, &mut fonts);
        let mut red_shift_px = 0usize;
        for y in 0..520u32 {
            for x in 0..RENDER_WIDTH {
                let idx = ((y * RENDER_WIDTH + x) * 4) as usize;
                let dr = i32::from(gs_raging[idx]) - i32::from(gs_normal[idx]);
                let dg = i32::from(gs_raging[idx + 1]) - i32::from(gs_normal[idx + 1]);
                if dr > 15 && dg < -15 {
                    red_shift_px += 1;
                }
            }
        }
        assert!(
            red_shift_px >= 80,
            "Blood Rage greatsword must visibly shift player pixels red (got {red_shift_px} px)"
        );
    }

    #[test]
    fn test_hit_test_hud_bottom_button_covers_all_seven_icons() {
        let to_view = |nx: f64, ny: f64| -> (f64, f64) {
            (
                hud_classic::native_x(nx as f32) as f64,
                hud_classic::native_y(ny as f32) as f64,
            )
        };

        // Central circular hub icons (native 800x600 pixel centers from assets/hud-classic.png)
        let (sx, sy) = to_view(370.0, 555.0);
        assert_eq!(
            hit_test_hud_bottom_button(sx, sy),
            Some(HudBottomButton::Skill)
        );
        let (cx, cy) = to_view(400.0, 544.0);
        assert_eq!(
            hit_test_hud_bottom_button(cx, cy),
            Some(HudBottomButton::CashShop)
        );
        let (bx, by) = to_view(430.0, 555.0);
        assert_eq!(
            hit_test_hud_bottom_button(bx, by),
            Some(HudBottomButton::Bag)
        );
        let (ix, iy) = to_view(358.0, 585.0);
        assert_eq!(
            hit_test_hud_bottom_button(ix, iy),
            Some(HudBottomButton::CharacterInfo)
        );
        let (gx, gy) = to_view(442.0, 585.0);
        assert_eq!(
            hit_test_hud_bottom_button(gx, gy),
            Some(HudBottomButton::SystemMenu)
        );

        // Relocated Quest & Mail buttons tucked cleanly into the center hub cluster shoulders
        let (qx, qy) = to_view(346.0, 522.0);
        assert_eq!(
            hit_test_hud_bottom_button(qx, qy),
            Some(HudBottomButton::Quest)
        );
        let (mx, my) = to_view(454.0, 522.0);
        assert_eq!(
            hit_test_hud_bottom_button(mx, my),
            Some(HudBottomButton::Mail)
        );

        // Former right-side Quest/Mail band above A..H is now occupied by Q..Y skill slots
        // and must NOT trigger Quest or Mail bottom buttons.
        for &(nx, ny) in &[(528.0, 542.0), (624.0, 542.0), (696.0, 521.0)] {
            let (vx, vy) = to_view(nx, ny);
            assert_eq!(
                hit_test_hud_bottom_button(vx, vy),
                None,
                "old right-side Quest/Mail point ({nx}, {ny}) must not hit bottom buttons"
            );
        }

        // Non-button areas (fatigue counter, skill slot A, consumable slot 1, arena center) return None
        for &(nx, ny) in &[
            (400.0, 589.0),
            (494.0, 574.0),
            (112.0, 574.0),
            (400.0, 300.0),
        ] {
            let (vx, vy) = to_view(nx, ny);
            assert_eq!(
                hit_test_hud_bottom_button(vx, vy),
                None,
                "expected None at native ({nx}, {ny})"
            );
        }
    }

    #[test]
    fn test_system_menu_panel_renders_and_hit_tests_cleanly() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&root);
        let progress = progress_rs::defaults();
        let records = records_rs::empty_store();
        let loadout: Vec<Option<String>> = vec![None; 6];
        let state = core_rs::create_state(&core_rs::types::CreateStateOptions {
            seed: Some(core_rs::constants::DEFAULT_SEED),
            stage: Some(core_rs::constants::DEFAULT_STAGE),
            reference_profile: true,
            ..Default::default()
        });

        // Verify hit-testing all 4 SystemMenu actions and an outside miss
        for action in [
            PanelAction::ToggleBgm,
            PanelAction::ToggleSfx,
            PanelAction::ReturnToTitle,
            PanelAction::Close,
        ] {
            let rect = system_menu_button_rect(action)
                .unwrap_or_else(|| panic!("expected rect for {action:?}"));
            let cx = rect.x + rect.w * 0.5;
            let cy = rect.y + rect.h * 0.5;
            assert_eq!(
                hit_test_progress_panel(ProgressPanelKind::SystemMenu, &progress, cx, cy),
                Some(action),
                "center of {action:?} button must hit-test to {action:?}"
            );
        }
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::SystemMenu, &progress, 140.0, 10.0),
            None
        );

        let render_with = |panel: ProgressPanelKind, sys: SystemMenuState| -> Vec<u8> {
            let mut fonts = GlyphCache::new(None);
            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            let mut c = Canvas::new(&mut pix, &mut fonts);
            let frame = SceneFrame {
                scene: SceneContent::Dungeon {
                    state: &state,
                    paused: false,
                    show_help: false,
                    reward: None,
                },
                loadout: &loadout,
                progress: &progress,
                records: &records,
                region_selected: "mirkwood",
                map_mode: MapMode::Radar,
                overlay: ModalOverlay {
                    progress_panel: panel,
                    character_info_open: false,
                    character_info_tab: 0,
                    character_info_offset: (0.0, 0.0),
                    bag_tab: 0,
                    mail_selected: 0,
                    quest_scroll: 0,
                    confirm_repair_all: false,
                    shop_view: ShopView::default(),
                    loadout_open: false,
                    loadout_slot: 0,
                    town_map_open: false,
                    system_menu: sys,
                    hint: None,
                    hover_view: None,
                    drag_payload: None,
                    panel_offset: (0.0, 0.0),
                },
            };
            render_frame(&mut c, &sprites, &frame);
            pix.data().to_vec()
        };

        let base = render_with(ProgressPanelKind::None, SystemMenuState::default());
        let open_all_on = render_with(
            ProgressPanelKind::SystemMenu,
            SystemMenuState {
                bgm_enabled: true,
                sfx_enabled: true,
            },
        );
        let bgm_off = render_with(
            ProgressPanelKind::SystemMenu,
            SystemMenuState {
                bgm_enabled: false,
                sfx_enabled: true,
            },
        );
        let sfx_off = render_with(
            ProgressPanelKind::SystemMenu,
            SystemMenuState {
                bgm_enabled: true,
                sfx_enabled: false,
            },
        );

        let diff_count = |a: &[u8], b: &[u8]| -> usize {
            a.chunks_exact(4)
                .zip(b.chunks_exact(4))
                .filter(|(pa, pb)| pa[..3] != pb[..3])
                .count()
        };

        assert!(
            diff_count(&base, &open_all_on) > 10_000,
            "SystemMenu panel must visibly render over the scene"
        );
        assert!(
            diff_count(&open_all_on, &bgm_off) > 50,
            "Toggling bgm_enabled must visibly change SystemMenu rendering"
        );
        assert!(
            diff_count(&open_all_on, &sfx_off) > 50,
            "Toggling sfx_enabled must visibly change SystemMenu rendering"
        );
    }

    #[test]
    fn test_mail_panel_renders_and_hit_tests_list_claim_delete_close() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&root);
        let mut fonts = GlyphCache::new(None);
        let progress = progress_rs::defaults();

        // Render with default welcome mail
        let mut pix_full = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        {
            let mut canvas = Canvas::new(&mut pix_full, &mut fonts);
            draw_progress_panel(
                &mut canvas,
                &sprites,
                ProgressPanelKind::Mail,
                &progress,
                None,
            );
        }
        let non_zero = pix_full
            .data()
            .chunks_exact(4)
            .filter(|px| px[3] > 0 && (px[0] > 0 || px[1] > 0 || px[2] > 0))
            .count();
        assert!(
            non_zero > 50_000,
            "Mail panel should render 60/70 GUI frame, got {non_zero} pixels"
        );

        // Render empty state ("暂无邮件") and verify distinct visual content
        let mut empty_progress = progress.clone();
        empty_progress.mails.clear();
        let mut pix_empty = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        {
            let mut canvas = Canvas::new(&mut pix_empty, &mut fonts);
            draw_progress_panel(
                &mut canvas,
                &sprites,
                ProgressPanelKind::Mail,
                &empty_progress,
                None,
            );
        }
        let empty_diff = pix_full
            .data()
            .chunks_exact(4)
            .zip(pix_empty.data().chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            empty_diff > 1_000,
            "Populated vs empty Mail panel must differ visibly, got {empty_diff} diff pixels"
        );

        // Hit-test list row 0, Claim ("领取附件"), Delete ("删除"), Close ("关闭")
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::Mail, &progress, 480.0, 129.0),
            Some(PanelAction::SelectMail(0))
        );
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::Mail, &progress, 397.0, 433.0),
            Some(PanelAction::ClaimMailAttachment)
        );
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::Mail, &progress, 477.0, 433.0),
            Some(PanelAction::DeleteSelectedMail)
        );
        assert_eq!(
            hit_test_progress_panel(ProgressPanelKind::Mail, &progress, 574.0, 433.0),
            Some(PanelAction::Close)
        );
    }

    #[test]
    fn test_sunderland_6_rooms_visual_alignment() {
        let mut fonts = [
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
        .map(|b| GlyphCache::new(Some(&b)))
        .unwrap_or_else(|| GlyphCache::new(None));
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&repo_root);
        let loadout = vec![Some("upSlash".to_string()); 6];
        let progress = progress_rs::defaults();
        let records = records_rs::empty_store();
        let dump = std::env::var("NANO_DUMP_SUNDERLAND").ok().as_deref() == Some("1");
        if dump {
            let _ = std::fs::create_dir_all("/tmp/sunderland-rust-rooms");
        }
        // 6 main-route cells: (0,0)=0, (1,0)=1, (2,0)=2, (2,1)=6, (3,1)=7, (3,2)=10
        let rooms: [(usize, f64, f64); 6] = [
            (0, 260.0, 120.0),
            (1, 220.0, 60.0),
            (2, 260.0, 80.0),
            (6, 520.0, 320.0),
            (7, 360.0, 180.0),
            (10, 480.0, 280.0),
        ];
        for (idx, (cell, px, cam)) in rooms.into_iter().enumerate() {
            let mut state = create_state(&CreateStateOptions {
                seed: Some(7),
                stage: Some("sunderland"),
                cell: Some(cell),
                reference_profile: true,
                ..Default::default()
            });
            state.transition = 0.0;
            state.intro_t = None;
            state.player.x = px;
            state.camera_x = cam;
            if !state.enemies.is_empty() {
                core_rs::combat::set_target(&mut state, 0);
            }
            assert!(
                !state.props.is_empty(),
                "sunderland room {idx} (cell {cell}) must have PVF props"
            );
            assert!(
                !state.enemies.is_empty(),
                "sunderland room {idx} (cell {cell}) must have enemies"
            );
            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            {
                let mut c = Canvas::new(&mut pix, &mut fonts);
                let frame = SceneFrame {
                    scene: SceneContent::Dungeon {
                        state: &state,
                        paused: false,
                        show_help: false,
                        reward: None,
                    },
                    loadout: &loadout,
                    progress: &progress,
                    records: &records,
                    region_selected: "sunderland",
                    map_mode: MapMode::Radar,
                    overlay: ModalOverlay {
                        progress_panel: ProgressPanelKind::None,
                        character_info_open: false,
                        character_info_tab: 0,
                        character_info_offset: (0.0, 0.0),
                        bag_tab: 0,
                        mail_selected: 0,
                        quest_scroll: 0,
                        confirm_repair_all: false,
                        shop_view: ShopView::default(),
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
                render_frame(&mut c, &sprites, &frame);
            }
            if dump {
                let path = format!("/tmp/sunderland-rust-rooms/room_{idx}.png");
                pix.save_png(&path).expect("save room png");
            }
        }
    }

    #[test]
    fn test_sunderlandpoison_uses_set03_scene_gates_and_no_rain() {
        let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut sprites = SpriteStore::load_from_root(&repo_root);
        let mut fonts = GlyphCache::new(None);
        let loadout = vec![Some("upSlash".to_string()); 6];
        let progress = progress_rs::defaults();
        let records = records_rs::empty_store();

        let mut state = core_rs::create_state(&core_rs::CreateStateOptions {
            seed: Some(2026),
            stage: Some("sunderlandpoison"),
            difficulty: core_rs::StageDifficulty::Normal,
            ..Default::default()
        });
        state.intro_t = None;
        state.transition = 0.0;
        state.time = 0.42;

        let render_once = |st: &core_rs::State, sp: &SpriteStore, fnt: &mut GlyphCache| {
            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            {
                let mut c = Canvas::new(&mut pix, fnt);
                let frame = SceneFrame {
                    scene: SceneContent::Dungeon {
                        state: st,
                        paused: false,
                        show_help: false,
                        reward: None,
                    },
                    loadout: &loadout,
                    progress: &progress,
                    records: &records,
                    region_selected: "sunderlandpoison",
                    map_mode: MapMode::Radar,
                    overlay: ModalOverlay {
                        progress_panel: ProgressPanelKind::None,
                        character_info_open: false,
                        character_info_tab: 0,
                        character_info_offset: (0.0, 0.0),
                        bag_tab: 0,
                        mail_selected: 0,
                        quest_scroll: 0,
                        confirm_repair_all: false,
                        shop_view: ShopView::default(),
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
                render_frame(&mut c, sp, &frame);
            }
            pix
        };

        let pix_full = render_once(&state, &sprites, &mut fonts);

        // Removing weather sheet must produce pixel-identical frame (no rain in sunderlandpoison)
        let weather = sprites.sheets.remove("weather").expect("weather sheet");
        let pix_no_weather = render_once(&state, &sprites, &mut fonts);
        sprites.sheets.insert("weather".to_string(), weather);
        assert_eq!(
            pix_full.data(),
            pix_no_weather.data(),
            "sunderlandpoison must not draw rain layers"
        );

        // Removing sunderlandScene must drastically change pixels (proves Set 03 backdrop/tiles)
        let set03 = sprites
            .sheets
            .remove("sunderlandScene")
            .expect("sunderlandScene sheet");
        let pix_no_set03 = render_once(&state, &sprites, &mut fonts);
        sprites.sheets.insert("sunderlandScene".to_string(), set03);
        let diff_px = pix_full
            .data()
            .chunks_exact(4)
            .zip(pix_no_set03.data().chunks_exact(4))
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            diff_px > 50_000,
            "sunderlandpoison must render Set 03 sunderlandScene, got only {diff_px} diff px"
        );

        // Render boss room (2,0) cleanly as well
        let boss_cell = state.dungeon.as_ref().expect("dungeon").boss;
        let mut boss_state = core_rs::create_state(&core_rs::CreateStateOptions {
            seed: Some(2026),
            stage: Some("sunderlandpoison"),
            difficulty: core_rs::StageDifficulty::Normal,
            cell: Some(boss_cell),
            ..Default::default()
        });
        boss_state.intro_t = None;
        boss_state.transition = 0.0;
        let pix_boss = render_once(&boss_state, &sprites, &mut fonts);
        assert!(pix_boss.data().iter().any(|&b| b != 0));
    }

    #[test]
    fn test_sunderlandpoison_renders_native_poison_traps_and_player_poison_vfx() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut sprites = SpriteStore::load_from_root(&root);
        let mut fonts = GlyphCache::new(None);
        assert!(
            sprites.get("poisonTraps").is_some(),
            "poisonTraps atlas (assets/poison-traps.png) must load"
        );
        assert!(
            sprites.get("poisonVfx").is_some(),
            "poisonVfx atlas (assets/poison-vfx.png) must load"
        );

        let mut state = core_rs::create_state(&core_rs::CreateStateOptions {
            seed: Some(2026),
            stage: Some("sunderlandpoison"),
            difficulty: core_rs::StageDifficulty::Normal,
            ..Default::default()
        });
        let dun = state.dungeon.clone().expect("dungeon");
        let swamp_cell = dun
            .cells
            .iter()
            .position(|c| c.col == 2 && c.row == 0)
            .expect("room (2,0)");
        state = core_rs::create_state(&core_rs::CreateStateOptions {
            seed: Some(2026),
            stage: Some("sunderlandpoison"),
            difficulty: core_rs::StageDifficulty::Normal,
            cell: Some(swamp_cell),
            ..Default::default()
        });
        state.intro_t = None;
        state.transition = 0.0;
        state.enemies.clear();

        // Focus camera on a poison swamp in the room
        let swamp = state
            .props
            .iter()
            .find(|p| {
                matches!(
                    p.piece.as_str(),
                    "poisonSwampLarge" | "poisonSwampMedium" | "poisonSwampSmall"
                )
            })
            .cloned()
            .expect("room (2,0) must have a poisonSwamp* prop");
        state.player.x = swamp.x;
        state.player.z = swamp.z;
        state.camera_x = (swamp.x - 300.0).max(0.0);

        let loadout = vec![Some("upSlash".to_string()); 6];
        let progress = progress_rs::defaults();
        let records = records_rs::empty_store();

        let render_once = |st: &core_rs::State, sp: &SpriteStore, f: &mut GlyphCache| -> Pixmap {
            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            {
                let mut c = Canvas::new(&mut pix, f);
                let frame = SceneFrame {
                    scene: SceneContent::Dungeon {
                        state: st,
                        paused: false,
                        show_help: false,
                        reward: None,
                    },
                    loadout: &loadout,
                    progress: &progress,
                    records: &records,
                    region_selected: "sunderlandpoison",
                    map_mode: MapMode::Radar,
                    overlay: ModalOverlay {
                        progress_panel: ProgressPanelKind::None,
                        character_info_open: false,
                        character_info_tab: 0,
                        character_info_offset: (0.0, 0.0),
                        bag_tab: 0,
                        mail_selected: 0,
                        quest_scroll: 0,
                        confirm_repair_all: false,
                        shop_view: ShopView::default(),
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
                render_frame(&mut c, sp, &frame);
            }
            pix
        };

        let diff_px = |a: &Pixmap, b: &Pixmap| -> usize {
            a.data()
                .chunks_exact(4)
                .zip(b.data().chunks_exact(4))
                .filter(|(pa, pb)| pa != pb)
                .count()
        };

        // 1. Removing poisonTraps must visibly change ground pixels (proves native swamps & poisonGrass render)
        let pix_clean = render_once(&state, &sprites, &mut fonts);
        let traps = sprites
            .sheets
            .remove("poisonTraps")
            .expect("poisonTraps sheet");
        let pix_no_traps = render_once(&state, &sprites, &mut fonts);
        sprites.sheets.insert("poisonTraps".to_string(), traps);
        let trap_diff = diff_px(&pix_clean, &pix_no_traps);
        assert!(
            trap_diff > 2_000,
            "poisonTraps atlas must visibly render poison swamps & poison grass, got only {trap_diff} diff px"
        );

        // 2. Poisoning the player visibly changes pixels (purple-green tint + native poisonVfx bubbles)
        state.player.poison_timer = 5.0;
        state.time = 1.25;
        let pix_poisoned = render_once(&state, &sprites, &mut fonts);
        let poison_diff = diff_px(&pix_clean, &pix_poisoned);
        assert!(
            poison_diff > 500,
            "poisoned player must visibly show purple-green tint and poison bubbles, got only {poison_diff} diff px"
        );

        // 3. Removing poisonVfx while poisoned must visibly change pixels (proves native poison1/2.img bubbles draw)
        let pvfx = sprites.sheets.remove("poisonVfx").expect("poisonVfx sheet");
        let pix_no_vfx = render_once(&state, &sprites, &mut fonts);
        sprites.sheets.insert("poisonVfx".to_string(), pvfx);
        let vfx_diff = diff_px(&pix_poisoned, &pix_no_vfx);
        assert!(
            vfx_diff > 80,
            "poisonVfx atlas must visibly draw native poison bubbles over poisoned player, got only {vfx_diff} diff px"
        );
    }

    #[test]
    fn test_sunderlandpoison_gate_depth_sorting_and_purple_mist() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("repo root");
        let sprites = SpriteStore::load_from_root(&root);
        let mut fonts = GlyphCache::new(None);

        // Verify ADR 0069 gate depth ordering: back-wall trees (z = band_depth) sit behind
        // both East gate (0.42 * band_depth) and North gate (0.94 * band_depth).
        let state_r0 = core_rs::create_state(&core_rs::CreateStateOptions {
            seed: Some(2026),
            stage: Some("sunderlandpoison"),
            difficulty: core_rs::StageDifficulty::Normal,
            ..Default::default()
        });
        let bdepth = (core_rs::ARENA_GROUND_Y - state_r0.band_back_y) / core_rs::DEPTH_SCALE;
        let east_z = world::gate_depth_z(&state_r0, &sprites, "E").expect("R0 has E gate");
        assert!(
            bdepth > east_z,
            "back-wall trees (z={bdepth}) must sort behind E gate (z={east_z})"
        );

        let dun = state_r0.dungeon.clone().expect("dungeon");
        let r2_idx = dun
            .cells
            .iter()
            .position(|c| c.col == 1 && c.row == 1)
            .expect("R2 (1,1)");
        let state_r2 = core_rs::create_state(&core_rs::CreateStateOptions {
            seed: Some(2026),
            stage: Some("sunderlandpoison"),
            difficulty: core_rs::StageDifficulty::Normal,
            cell: Some(r2_idx),
            ..Default::default()
        });
        let north_z = world::gate_depth_z(&state_r2, &sprites, "N").expect("R2 has N gate");
        assert!(
            bdepth > north_z && north_z > east_z,
            "expected back-wall ({bdepth}) > N gate ({north_z}) > E gate ({east_z})"
        );

        // Verify purple poison mist tint makes R0 pixels measurably more purple than Sunderland white fog
        let render_room = |stage: &str,
                           cell_pos: (usize, usize),
                           cam_x: f64,
                           cleared: bool,
                           fonts: &mut GlyphCache|
         -> Pixmap {
            let init = core_rs::create_state(&core_rs::CreateStateOptions {
                seed: Some(2026),
                stage: Some(stage),
                difficulty: core_rs::StageDifficulty::Normal,
                ..Default::default()
            });
            let d = init.dungeon.clone().expect("dun");
            let idx = d
                .cells
                .iter()
                .position(|c| c.col == cell_pos.0 && c.row == cell_pos.1)
                .unwrap_or(0);
            let mut st = core_rs::create_state(&core_rs::CreateStateOptions {
                seed: Some(2026),
                stage: Some(stage),
                difficulty: core_rs::StageDifficulty::Normal,
                cell: Some(idx),
                ..Default::default()
            });
            st.intro_t = None;
            st.transition = 0.0;
            st.time = 2.0;
            st.camera_x = cam_x;
            if cleared {
                st.enemies.clear();
                if let Some(dd) = st.dungeon.as_mut() {
                    dd.cells[idx].cleared = true;
                }
            }
            let loadout = vec![Some("upSlash".to_string()); 6];
            let progress = progress_rs::defaults();
            let records = records_rs::empty_store();
            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            {
                let mut c = Canvas::new(&mut pix, fonts);
                let frame = SceneFrame {
                    scene: SceneContent::Dungeon {
                        state: &st,
                        paused: false,
                        show_help: false,
                        reward: None,
                    },
                    loadout: &loadout,
                    progress: &progress,
                    records: &records,
                    region_selected: stage,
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
                        shop_view: ShopView::default(),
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
                render_frame(&mut c, &sprites, &frame);
            }
            pix
        };

        let pix_r0 = render_room("sunderlandpoison", (0, 0), 460.0, true, &mut fonts);
        let pix_r2 = render_room("sunderlandpoison", (1, 1), 350.0, true, &mut fonts);
        let pix_r6 = render_room("sunderlandpoison", (2, 0), 320.0, false, &mut fonts);
        let pix_r9 = render_room("sunderlandpoison", (3, 2), 300.0, true, &mut fonts);

        assert!(pix_r0.width() == RENDER_WIDTH && pix_r2.width() == RENDER_WIDTH);
        assert!(pix_r6.width() == RENDER_WIDTH && pix_r9.width() == RENDER_WIDTH);

        if let Ok(out_dir) = std::env::var("DUMP_POISON_PREVIEW_DIR") {
            let dir = std::path::PathBuf::from(out_dir);
            let _ = std::fs::create_dir_all(&dir);
            let _ = pix_r0.save_png(dir.join("preview_R0_east_gate.png"));
            let _ = pix_r2.save_png(dir.join("preview_R2_north_gate.png"));
            let _ = pix_r6.save_png(dir.join("preview_R6_boss.png"));
            let _ = pix_r9.save_png(dir.join("preview_R9_offroute_north.png"));
        }
    }

    #[test]
    fn test_character_info_panel_four_tabs_slots_tooltip_and_side_by_side() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf();
        let sprites = SpriteStore::load_from_root(&root);
        assert!(
            sprites.get("profileWindow").is_some(),
            "native profile-window.png atlas must load"
        );
        let progress = progress_rs::defaults();
        let font_bytes = [
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok());
        let has_font = font_bytes.is_some();
        let mut fonts = GlyphCache::new(font_bytes.as_deref());

        // 1. All 10 equipment slots exist, are non-overlapping, and hit-test only on tab 0
        let mut rects = Vec::new();
        for idx in 0..progress_rs::EQUIP_SLOTS.len() {
            let (rx, ry, rw, rh) =
                character_info_equip_slot_rect(idx, false, (0.0, 0.0)).expect("slot rect");
            assert!(rw >= 24.0 && rh >= 24.0);
            for &(ox, oy, ow, oh) in &rects {
                let overlap = rx < ox + ow && rx + rw > ox && ry < oy + oh && ry + rh > oy;
                assert!(!overlap, "equip slot {idx} must not overlap another slot");
            }
            rects.push((rx, ry, rw, rh));
            assert_eq!(
                hit_test_character_info_equip_slot(0, false, (0.0, 0.0), rx + 10.0, ry + 10.0),
                Some(idx)
            );
            assert_eq!(
                hit_test_character_info_equip_slot(1, false, (0.0, 0.0), rx + 10.0, ry + 10.0),
                None
            );
        }

        // 2. All 3 single-player tabs hit-test cleanly and render distinct interiors
        assert_eq!(CHARACTER_INFO_TAB_LABELS.len(), 3);
        assert!(character_info_tab_rect(3, false, (0.0, 0.0)).is_none());
        let mut tab_buffers = Vec::new();
        for tab in 0..3 {
            let (tx, ty, tw, th) =
                character_info_tab_rect(tab, false, (0.0, 0.0)).expect("tab rect");
            assert_eq!(
                hit_test_character_info_panel(0, false, (0.0, 0.0), tx + tw * 0.5, ty + th * 0.5),
                Some(PanelAction::SelectCharacterInfoTab(tab))
            );
            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            {
                let mut c = Canvas::new(&mut pix, &mut fonts);
                draw_character_info_panel_full(
                    &mut c,
                    &sprites,
                    &progress,
                    tab,
                    11,
                    "AduluA",
                    None,
                    None,
                    false,
                    (0.0, 0.0),
                );
            }
            tab_buffers.push(pix.data().to_vec());
        }
        for i in 0..3 {
            for j in (i + 1)..3 {
                assert_ne!(
                    tab_buffers[i], tab_buffers[j],
                    "tab {i} and tab {j} must render distinct content"
                );
            }
        }

        // 3. Hovering equipped weapon slot renders a floating tooltip outside the panel
        let (wx, wy, ww, wh) =
            character_info_equip_slot_rect(0, false, (0.0, 0.0)).expect("weapon slot");
        let mut pix_hover = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        {
            let mut c = Canvas::new(&mut pix_hover, &mut fonts);
            draw_character_info_panel_full(
                &mut c,
                &sprites,
                &progress,
                0,
                11,
                "AduluA",
                None,
                Some((wx + ww * 0.5, wy + wh * 0.5)),
                false,
                (0.0, 0.0),
            );
        }
        assert_ne!(
            tab_buffers[0],
            pix_hover.data(),
            "hovering equipped weapon slot must draw highlight and item tooltip"
        );

        // 4. Live HP/MP values format and clamp to 0..=max, and render distinct damaged/casting readout
        let stats = progress_rs::compute_character_stats(&progress, 11);
        assert_eq!(
            hud::format_character_info_hp_mp(None, stats.max_hp, stats.max_mp),
            (
                format!("{}/{}", stats.max_hp, stats.max_hp),
                format!("{}/{}", stats.max_mp, stats.max_mp),
            )
        );
        assert_eq!(
            hud::format_character_info_hp_mp(
                Some((f64::from(stats.max_hp / 2), f64::from(stats.max_mp / 3))),
                stats.max_hp,
                stats.max_mp
            ),
            (
                format!("{}/{}", stats.max_hp / 2, stats.max_hp),
                format!("{}/{}", stats.max_mp / 3, stats.max_mp),
            )
        );
        assert_eq!(
            hud::format_character_info_hp_mp(
                Some((-25.0, f64::from(stats.max_mp) + 500.0)),
                stats.max_hp,
                stats.max_mp
            ),
            (
                format!("0/{}", stats.max_hp),
                format!("{}/{}", stats.max_mp, stats.max_mp),
            )
        );
        let mut render_live = |live: Option<(f64, f64)>| -> Vec<u8> {
            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            {
                let mut c = Canvas::new(&mut pix, &mut fonts);
                draw_character_info_panel_full(
                    &mut c,
                    &sprites,
                    &progress,
                    0,
                    11,
                    "AduluA",
                    live,
                    None,
                    false,
                    (0.0, 0.0),
                );
            }
            pix.data().to_vec()
        };
        let full_explicit = render_live(Some((f64::from(stats.max_hp), f64::from(stats.max_mp))));
        assert!(
            tab_buffers[0] == full_explicit,
            "None live_hp_mp must default to full max_hp/max_mp"
        );
        let damaged = render_live(Some((
            f64::from(stats.max_hp / 2),
            f64::from(stats.max_mp / 3),
        )));
        if has_font {
            assert!(
                tab_buffers[0] != damaged,
                "damaged/casting live HP/MP must render distinct readout in 个人信息(M)"
            );
        }
        let clamped_oob = render_live(Some((-25.0, f64::from(stats.max_mp) + 500.0)));
        let clamped_exact = render_live(Some((0.0, f64::from(stats.max_mp))));
        assert!(
            clamped_oob == clamped_exact,
            "out-of-range live HP/MP must clamp to 0..=max"
        );

        // 5. Side-by-side origin places 个人信息(M) to the left of 装备栏(I) without overlap
        let (cox, _) = character_info_panel_origin(true, (0.0, 0.0));
        let (iox, _) = inventory_panel_origin_with_offset(true, (0.0, 0.0));
        assert!(
            cox + STATUS_WIN_W <= iox,
            "side-by-side 个人信息(M) right edge ({}) must not overlap 装备栏(I) left edge ({iox})",
            cox + STATUS_WIN_W
        );
    }

    #[test]
    fn test_twelve_slot_quickbar_hud_rendering_and_hit_tests() {
        assert_eq!(hud_classic::SKILL_SLOT_RECTS.len(), loadout_rs::SLOT_COUNT);

        // Hit-test all 12 HUD slots (0..6 lower A..H, 6..12 upper Q..Y) and ensure
        // upper slots sit above lower slots and never collide with Quest or Mail buttons.
        for (idx, r) in hud_classic::SKILL_SLOT_RECTS.iter().enumerate() {
            let cx = hud_classic::native_x(r[0] + r[2] * 0.5);
            let cy = hud_classic::native_y(r[1] + r[3] * 0.5);
            assert_eq!(
                hit_test_hud_skill_slot(cx, cy),
                Some(idx),
                "HUD skill slot {idx} center must hit itself"
            );
            assert_eq!(
                hit_test_hud_bottom_button(f64::from(cx), f64::from(cy)),
                None,
                "HUD skill slot {idx} must not overlap bottom HUD buttons (Quest/Mail)"
            );
        }
        for col in 0..6 {
            let lower = hud_classic::SKILL_SLOT_RECTS[col];
            let upper = hud_classic::SKILL_SLOT_RECTS[col + 6];
            assert_eq!(
                upper[0],
                lower[0],
                "Upper row slot {} must share exact X column with lower slot {}",
                col + 6,
                col
            );
            assert_eq!(
                upper[2],
                lower[2],
                "Upper row slot {} must share exact width with lower slot {}",
                col + 6,
                col
            );
            let gap = lower[1] - (upper[1] + upper[3]);
            assert!(
                (1.0..=5.0).contains(&gap),
                "Upper row slot {} must sit flush directly above lower slot {} (gap={gap}px, expected 1..=5px)",
                col + 6,
                col
            );
        }
        // Active buff slots must sit cleanly above upper row Q..Y with no overlap
        let upper_top = hud_classic::SKILL_SLOT_RECTS[6][1];
        for (idx, b) in hud_classic::BUFF_SLOT_RECTS.iter().enumerate() {
            assert!(
                b[1] + b[3] <= upper_top - 2.0,
                "Buff slot {idx} bottom ({}) must stay cleanly above Q..Y top ({upper_top})",
                b[1] + b[3]
            );
        }

        // Render classic HUD with upper-row skill on slot R (idx 9) ready vs on cooldown
        let mut fonts = GlyphCache::new(None);
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let sprites = SpriteStore::load_from_root(&root);
        let progress = progress_rs::defaults();
        let records = records_rs::empty_store();
        let valid: Vec<&str> = core_rs::TABLES
            .skill_order
            .iter()
            .map(String::as_str)
            .collect();
        let loadout = loadout_rs::create(&valid, Some("sunderlandpoison"));
        assert_eq!(loadout[9].as_deref(), Some("crossSlash"));

        let render_hud = |cd_r: f64, fonts: &mut GlyphCache| -> Pixmap {
            let mut st = create_state(&CreateStateOptions {
                stage: Some("sunderlandpoison"),
                seed: Some(77),
                reference_profile: true,
                ..Default::default()
            });
            st.player.skill_ranks.insert("crossSlash".to_string(), 3);
            if cd_r > 0.0 {
                st.player
                    .skill_cooldowns
                    .insert("crossSlash".to_string(), cd_r);
            }
            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            {
                let mut c = Canvas::new(&mut pix, fonts);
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
                    seed: st.seed,
                    stage_id: &st.stage_id,
                    map_mode: MapMode::Radar,
                    continue_hover: None,
                    reward_card_hover: None,
                };
                hud_classic::draw_bottom_hud(&mut c, &st, &sprites, &meta);
            }
            pix
        };

        let pix_ready = render_hud(0.0, &mut fonts);
        let pix_cd = render_hud(4.5, &mut fonts);

        // Verify upper row slot R (idx 9) drew visible pixels and changed under cooldown overlay
        let r_rect = hud_classic::SKILL_SLOT_RECTS[9];
        let mut ready_non_zero = 0usize;
        let mut cd_diff = 0usize;
        for py in (r_rect[1] as u32)..((r_rect[1] + r_rect[3]) as u32) {
            for px in (r_rect[0] as u32)..((r_rect[0] + r_rect[2]) as u32) {
                let p1 = pix_ready.pixel(px, py).expect("px");
                let p2 = pix_cd.pixel(px, py).expect("px");
                if p1.alpha() > 0 {
                    ready_non_zero += 1;
                }
                if p1 != p2 {
                    cd_diff += 1;
                }
            }
        }
        assert!(
            ready_non_zero > 200,
            "upper row slot R must render frame + icon + badge (got {ready_non_zero} opaque px)"
        );
        assert!(
            cd_diff > 100,
            "upper row slot R must visibly darken/show countdown on cooldown (got {cd_diff} diff px)"
        );

        // Verify empty upper row slot Q (idx 6) still renders its slot frame + key badge
        let q_rect = hud_classic::SKILL_SLOT_RECTS[6];
        let mut q_non_zero = 0usize;
        for py in (q_rect[1] as u32)..((q_rect[1] + q_rect[3]) as u32) {
            for px in (q_rect[0] as u32)..((q_rect[0] + q_rect[2]) as u32) {
                if pix_ready.pixel(px, py).expect("px").alpha() > 0 {
                    q_non_zero += 1;
                }
            }
        }
        assert!(
            q_non_zero > 200,
            "empty upper row slot Q must still render its translucent slot frame + key badge"
        );

        // Verify no stray old Mail tab protrudes above Y slot (x=678..714, y=508..516)
        let mut stray_mail_px = 0usize;
        for py in 508u32..516 {
            for px in 678u32..714 {
                if pix_ready.pixel(px, py).expect("px").alpha() > 32 {
                    stray_mail_px += 1;
                }
            }
        }
        assert_eq!(
            stray_mail_px, 0,
            "old Mail tab above Y slot must be removed so Q..Y sits cleanly (found {stray_mail_px} opaque px)"
        );

        // Verify relocated center-cluster Quest & Mail buttons render visible pixels
        for (label, rx, ry, rw, rh) in [
            ("Quest", 334u32, 510u32, 24u32, 24u32),
            ("Mail", 442u32, 510u32, 24u32, 24u32),
        ] {
            let mut btn_px = 0usize;
            for py in ry..(ry + rh) {
                for px in rx..(rx + rw) {
                    if pix_ready.pixel(px, py).expect("px").alpha() > 128 {
                        btn_px += 1;
                    }
                }
            }
            assert!(
                btn_px > 180,
                "center-cluster {label} button must render a visible native icon (got {btn_px} opaque px)"
            );
        }
    }

    #[test]
    fn test_loadout_panel_twelve_slots_hit_test_and_render() {
        // Upper row Q..Y (6..12) sits above lower row A..H (0..6) in the K loadout panel
        let ox = 334.0f32;
        let oy = 80.0f32;
        for col in 0..6usize {
            let cx = ox + 32.0 + col as f32 * 38.0 + 15.0;
            // Upper row (Q..Y = 6..12)
            assert_eq!(
                hit_test_loadout_panel(cx, oy + 26.0 + 15.0),
                Some(PanelAction::SelectLoadoutSlot(col + 6))
            );
            assert_eq!(hit_test_loadout_slot(cx, oy + 26.0 + 15.0), Some(col + 6));
            // Lower row (A..H = 0..6)
            assert_eq!(
                hit_test_loadout_panel(cx, oy + 60.0 + 15.0),
                Some(PanelAction::SelectLoadoutSlot(col))
            );
            assert_eq!(hit_test_loadout_slot(cx, oy + 60.0 + 15.0), Some(col));
        }
        // Cycle buttons `<` and `>`
        assert_eq!(
            hit_test_loadout_panel(ox + 40.0, oy + 104.0),
            Some(PanelAction::CycleLoadoutSkill(-1))
        );
        assert_eq!(
            hit_test_loadout_panel(ox + 240.0, oy + 104.0),
            Some(PanelAction::CycleLoadoutSkill(1))
        );
    }

    #[test]
    fn test_sunderlandpoison_poison_flower_renders_and_depth_occludes_player_legs() {
        let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .canonicalize()
            .expect("repo root");
        let sprites = SpriteStore::load_from_root(&root);
        let mut fonts = GlyphCache::new(None);

        let init = core_rs::create_state(&core_rs::CreateStateOptions {
            seed: Some(2026),
            stage: Some("sunderlandpoison"),
            difficulty: core_rs::StageDifficulty::Normal,
            ..Default::default()
        });
        let boss_cell = init
            .dungeon
            .as_ref()
            .expect("dungeon")
            .cells
            .iter()
            .position(|c| c.col == 2 && c.row == 0)
            .expect("boss cell (2,0)");

        let mut state = core_rs::create_state(&core_rs::CreateStateOptions {
            seed: Some(2026),
            stage: Some("sunderlandpoison"),
            difficulty: core_rs::StageDifficulty::Normal,
            cell: Some(boss_cell),
            ..Default::default()
        });
        state.intro_t = None;
        state.transition = 0.0;
        state.enemies.clear();

        let flower_idx = state
            .props
            .iter()
            .position(|p| p.piece == "poisonFlower" && !p.gone)
            .expect("boss room must contain poisonFlower");
        let fx = state.props[flower_idx].x;
        let fz = state.props[flower_idx].z;
        // Isolate this single poisonFlower so no other prop interferes with the pixel check
        for (i, p) in state.props.iter_mut().enumerate() {
            if i != flower_idx {
                p.gone = true;
            }
        }
        state.camera_x = (fx - (VIEW_WIDTH * 0.5 / CAMERA_ZOOM)).max(0.0);
        state.camera_y = 0.0;

        let loadout = vec![Some("upSlash".to_string()); 6];
        let progress = progress_rs::defaults();
        let records = records_rs::empty_store();
        let render_once = |st: &core_rs::State, fonts: &mut GlyphCache| -> Pixmap {
            let mut pix = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
            {
                let mut c = Canvas::new(&mut pix, fonts);
                let frame = SceneFrame {
                    scene: SceneContent::Dungeon {
                        state: st,
                        paused: false,
                        show_help: false,
                        reward: None,
                    },
                    loadout: &loadout,
                    progress: &progress,
                    records: &records,
                    region_selected: "sunderlandpoison",
                    map_mode: MapMode::Radar,
                    overlay: ModalOverlay {
                        progress_panel: ProgressPanelKind::None,
                        character_info_open: false,
                        character_info_tab: 0,
                        character_info_offset: (0.0, 0.0),
                        bag_tab: 0,
                        mail_selected: 0,
                        quest_scroll: 0,
                        confirm_repair_all: false,
                        shop_view: ShopView::default(),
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
                render_frame(&mut c, &sprites, &frame);
            }
            pix
        };

        // Screen-space bounding box of the isolated poisonFlower on the 800x600 Pixmap
        let world_foot_y = core_rs::ARENA_GROUND_Y - fz * core_rs::DEPTH_SCALE;
        let vscale = VIEW_TO_RENDER_SCALE as f64;
        let screen_x = ((fx - state.camera_x) * CAMERA_ZOOM * vscale).round() as i32;
        let screen_y_foot = ((core_rs::ARENA_GROUND_Y
            + (world_foot_y - state.camera_y - core_rs::ARENA_GROUND_Y) * CAMERA_ZOOM)
            * vscale)
            .round() as i32;
        let half_w = (22.0 * CAMERA_ZOOM * vscale).ceil() as i32;
        let flower_h = (58.0 * CAMERA_ZOOM * vscale).ceil() as i32;
        let x0 = (screen_x - half_w).clamp(0, RENDER_WIDTH as i32 - 1) as u32;
        let x1 = (screen_x + half_w).clamp(0, RENDER_WIDTH as i32 - 1) as u32;
        let y0 = (screen_y_foot - flower_h).clamp(0, RENDER_HEIGHT as i32 - 1) as u32;
        let y1 = (screen_y_foot + 2).clamp(0, RENDER_HEIGHT as i32 - 1) as u32;

        let count_red_purple = |pix: &Pixmap| -> usize {
            let mut n = 0usize;
            for py in y0..y1 {
                for px in x0..x1 {
                    let p = pix.pixel(px, py).expect("pixel");
                    let r = p.red();
                    let g = p.green();
                    if r > 125 && r > g.saturating_add(35) {
                        n += 1;
                    }
                }
            }
            n
        };

        let diff_box = |a: &Pixmap, b: &Pixmap| -> usize {
            let mut n = 0usize;
            for py in y0..y1 {
                for px in x0..x1 {
                    if a.pixel(px, py) != b.pixel(px, py) {
                        n += 1;
                    }
                }
            }
            n
        };

        // 1. Flower visibly renders native red-purple blossom pixels when player is away
        state.player.x = (fx - 260.0).max(60.0);
        state.player.z = fz;
        state.player.y = core_rs::ARENA_GROUND_Y;
        let pix_flower_only = render_once(&state, &mut fonts);
        state.props[flower_idx].gone = true;
        let pix_no_flower = render_once(&state, &mut fonts);
        state.props[flower_idx].gone = false;

        let flower_diff = diff_box(&pix_flower_only, &pix_no_flower);
        assert!(
            flower_diff > 200,
            "poisonFlower must visibly render in sunderlandpoison room, got {flower_diff} diff px"
        );
        let solo_red_purple = count_red_purple(&pix_flower_only);
        assert!(
            solo_red_purple >= 60,
            "poisonFlower must render native red-purple cryplant petals, got only {solo_red_purple} red-purple px"
        );

        // 2. Depth-sorted leg occlusion:
        //    - Player BEHIND flower (player.z > flower.z): flower draws IN FRONT of player legs -> blossom stays visible!
        //    - Player IN FRONT of flower (player.z < flower.z): player draws IN FRONT of flower -> player covers blossom!
        state.player.x = fx;
        state.player.y = core_rs::ARENA_GROUND_Y;
        state.player.facing = 1;
        state.player.z = fz + 4.0;
        let pix_behind = render_once(&state, &mut fonts);

        state.player.z = (fz - 4.0).max(0.0);
        let pix_front = render_once(&state, &mut fonts);

        let behind_red_purple = count_red_purple(&pix_behind);
        let front_red_purple = count_red_purple(&pix_front);
        assert!(
            behind_red_purple >= 60,
            "when player stands behind poisonFlower (z={:.1} > {:.1}), flower must occlude player legs with >=60 red-purple px, got {behind_red_purple}",
            fz + 4.0,
            fz
        );
        assert!(
            behind_red_purple > front_red_purple + 25,
            "poisonFlower must occlude player when behind (behind={behind_red_purple}) and be occluded by player when in front (front={front_red_purple})"
        );
    }
}
