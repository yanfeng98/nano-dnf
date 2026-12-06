use core_rs::constants::VIEW_WIDTH;
use core_rs::create_state;
use core_rs::town::{town_npcs_for_zone, TownNpcPlacement, ALLEY_SOUTH_ARCH_X, PLAZA_NORTH_ARCH_X};
use core_rs::types::CreateStateOptions;
use render_rs::{
    draw_town_hud, draw_town_view, step_town_motion, town_interact_action, Canvas, GlyphCache,
    MapMode, ProgressPanelKind, RenderMeta, SpriteStore, TownMotion, TownNpcAction, TownStepEvent,
    TownView, TownZone, PLAZA_SERIA_ARCH_X, PLAZA_SOUTH_ARCH_X, PLAZA_WIDTH, RENDER_HEIGHT,
    RENDER_WIDTH, SOUTH_PLAZA_NORTH_ARCH_X, TOWN_CAMERA_EASE_K, TOWN_CAMERA_HALF_WINDOW,
    TOWN_DEPTH_SPEED_RATIO, TOWN_MAX_Z, TOWN_WALK_ROW, TOWN_WALK_SPEED, TOWN_ZONE_FADE_DUR,
    WEST_COAST_NORTH_ARCH_X, WEST_COAST_NORTH_SOUTH_ARCH_X,
};
use std::path::Path;
use tiny_skia::Pixmap;

fn npc_placement(zone: TownZone, id: &str) -> &'static TownNpcPlacement {
    town_npcs_for_zone(zone)
        .iter()
        .find(|npc| npc.id == id)
        .unwrap_or_else(|| panic!("missing NPC {id} in {zone:?}"))
}

#[test]
fn town_movement_depth_speed_ratio_is_0_56() {
    assert!((TOWN_DEPTH_SPEED_RATIO - 0.56).abs() < 1e-9);
    let mut m = TownMotion::enter_alley();
    m.x = 200.0;
    m.z = 20.0;
    m.facing = 1;
    m.camera_x = 0.0;
    let dt = 0.5;
    let ev = step_town_motion(&mut m, 0, 1, dt);
    assert_eq!(ev, TownStepEvent::None);
    assert!(
        (m.x - 200.0).abs() < 1e-6,
        "pure depth move must not alter x"
    );
    let expected_z = 20.0 + TOWN_WALK_SPEED * 0.56 * dt;
    assert!(
        (m.z - expected_z).abs() < 1e-6,
        "expected z={expected_z}, got {}",
        m.z
    );
    assert!(m.moving);
    assert!((m.walk - dt).abs() < 1e-6);
}

#[test]
fn town_movement_diagonal_is_normalized() {
    let mut m = TownMotion::enter_alley();
    m.x = 300.0;
    m.z = 20.0;
    m.facing = 1;
    m.camera_x = 0.0;
    let dt = 0.25;
    step_town_motion(&mut m, 1, 1, dt);
    let inv_sqrt2 = std::f64::consts::FRAC_1_SQRT_2;
    let expected_x = 300.0 + TOWN_WALK_SPEED * inv_sqrt2 * dt;
    let expected_z = 20.0 + TOWN_WALK_SPEED * 0.56 * inv_sqrt2 * dt;
    assert!(
        (m.x - expected_x).abs() < 1e-6,
        "expected normalized x={expected_x}, got {}",
        m.x
    );
    assert!(
        (m.z - expected_z).abs() < 1e-6,
        "expected normalized z={expected_z}, got {}",
        m.z
    );
    assert_eq!(m.facing, 1);
}

#[test]
fn town_camera_uses_exponential_easing() {
    let mut m = TownMotion::return_from_dungeon();
    m.zone = TownZone::Plaza;
    m.x = 800.0;
    m.z = 30.0;
    m.facing = 1;
    m.camera_x = 0.0;
    let dt = 1.0 / 60.0;
    let target =
        (m.x - TOWN_CAMERA_HALF_WINDOW - VIEW_WIDTH * 0.5).clamp(0.0, PLAZA_WIDTH - VIEW_WIDTH);
    step_town_motion(&mut m, 0, 0, dt);
    let expected_first = target * (1.0 - (-TOWN_CAMERA_EASE_K * dt).exp());
    assert!(
        m.camera_x > 0.0 && m.camera_x < target * 0.5,
        "camera must ease smoothly rather than snapping; got {} vs target {}",
        m.camera_x,
        target
    );
    assert!(
        (m.camera_x - expected_first).abs() < 1e-4,
        "expected exponential step {expected_first}, got {}",
        m.camera_x
    );

    for _ in 0..120 {
        step_town_motion(&mut m, 0, 0, dt);
    }
    assert!(
        (m.camera_x - target).abs() < 0.5,
        "camera should converge to target={target}, got {}",
        m.camera_x
    );
}

#[test]
fn town_walk_uses_dedicated_row_12() {
    assert_eq!(TOWN_WALK_ROW, 12);
}

#[test]
fn hendonmyre_entry_starts_in_seria_room_and_dungeon_return_lands_at_plaza_west() {
    let entry = TownMotion::enter_seria_room();
    assert_eq!(entry.zone, TownZone::SeriaRoom);
    assert_eq!(TownMotion::default().zone, TownZone::SeriaRoom);

    let ret = TownMotion::return_from_dungeon();
    assert_eq!(ret.zone, TownZone::GranFlorisEntrance);
    assert!(
        ret.x < core_rs::town::GRAN_FLORIS_ENTRANCE_WIDTH * 0.25,
        "dungeon return should spawn at west end of GranFlorisEntrance, got {}",
        ret.x
    );
    assert_eq!(ret.facing, 1, "returning from Gran Floris faces east (+1)");
    assert_eq!(ret.title_timer, 0.0);
}

#[test]
fn hendonmyre_three_tier_doorways_and_gran_floris_exit_work_end_to_end() {
    assert!((TOWN_ZONE_FADE_DUR - 0.35).abs() < 1e-6);

    // 1. Walk SOUTH out of Seria's Room -> fade -> Plaza (Center Street tree portal)
    let mut m = TownMotion::enter_seria_room();
    m.z = 2.0;
    let mut saw_fade = false;
    let mut entered_plaza = false;
    for _ in 0..45 {
        let ev = step_town_motion(&mut m, 0, -1, 1.0 / 60.0);
        if m.zone_fade_alpha() > 0.1 {
            saw_fade = true;
        }
        if ev == TownStepEvent::ZoneSwitched(TownZone::Plaza) {
            entered_plaza = true;
        }
    }
    assert!(saw_fade, "exiting SeriaRoom must display smooth black fade");
    assert!(
        entered_plaza,
        "walking south out of SeriaRoom must enter Plaza (Center Street)"
    );
    assert_eq!(m.zone, TownZone::Plaza);
    assert!(
        m.title_timer > 0.0,
        "exiting SeriaRoom into Plaza must trigger 赫顿玛尔 / HendonMyre entry title"
    );

    // Finish fade
    for _ in 0..30 {
        step_town_motion(&mut m, 0, 0, 1.0 / 60.0);
    }

    // 2. Walk NORTH back into Plaza Seria tree portal -> fade -> Seria's Room
    m.x = PLAZA_SERIA_ARCH_X;
    m.z = 96.0;
    let mut reentered_seria = false;
    for _ in 0..45 {
        if step_town_motion(&mut m, 0, 1, 1.0 / 60.0)
            == TownStepEvent::ZoneSwitched(TownZone::SeriaRoom)
        {
            reentered_seria = true;
        }
    }
    assert!(
        reentered_seria,
        "walking north into Plaza Seria tree portal must re-enter SeriaRoom"
    );
    assert_eq!(m.zone, TownZone::SeriaRoom);

    // 3. Walk SOUTH through Alley bottom archway -> fade -> Plaza
    let mut m_alley = TownMotion::enter_alley();
    m_alley.x = ALLEY_SOUTH_ARCH_X;
    m_alley.z = 2.0;
    let mut entered_plaza_from_alley = false;
    for _ in 0..45 {
        if step_town_motion(&mut m_alley, 0, -1, 1.0 / 60.0)
            == TownStepEvent::ZoneSwitched(TownZone::Plaza)
        {
            entered_plaza_from_alley = true;
        }
    }
    assert!(
        entered_plaza_from_alley,
        "walking south through Alley bottom archway must enter Plaza"
    );
    assert_eq!(m_alley.zone, TownZone::Plaza);
    for _ in 0..30 {
        step_town_motion(&mut m_alley, 0, 0, 1.0 / 60.0);
    }

    // 4. Walk NORTH through Plaza north archway -> fade -> back to Alley
    m_alley.x = PLAZA_NORTH_ARCH_X;
    m_alley.z = 96.0;
    let mut back_to_alley = false;
    for _ in 0..45 {
        if step_town_motion(&mut m_alley, 0, 1, 1.0 / 60.0)
            == TownStepEvent::ZoneSwitched(TownZone::Alley)
        {
            back_to_alley = true;
        }
    }
    assert!(
        back_to_alley,
        "walking north through Plaza north archway must return to Alley"
    );
    assert_eq!(m_alley.zone, TownZone::Alley);

    // 5. Walk SOUTH through Plaza south archway -> fade -> SouthPlaza, then NORTH back -> Plaza
    let mut m_south = TownMotion::return_from_dungeon();
    m_south.zone = TownZone::Plaza;
    m_south.x = PLAZA_SOUTH_ARCH_X;
    m_south.z = 2.0;
    let mut entered_south = false;
    for _ in 0..45 {
        if step_town_motion(&mut m_south, 0, -1, 1.0 / 60.0)
            == TownStepEvent::ZoneSwitched(TownZone::SouthPlaza)
        {
            entered_south = true;
        }
    }
    assert!(
        entered_south,
        "walking south through Plaza south archway must enter SouthPlaza"
    );
    assert_eq!(m_south.zone, TownZone::SouthPlaza);
    for _ in 0..30 {
        step_town_motion(&mut m_south, 0, 0, 1.0 / 60.0);
    }
    m_south.x = SOUTH_PLAZA_NORTH_ARCH_X;
    m_south.z = 96.0;
    let mut back_to_plaza = false;
    for _ in 0..45 {
        if step_town_motion(&mut m_south, 0, 1, 1.0 / 60.0)
            == TownStepEvent::ZoneSwitched(TownZone::Plaza)
        {
            back_to_plaza = true;
        }
    }
    assert!(
        back_to_plaza,
        "walking north through SouthPlaza north archway must return to Plaza"
    );
    assert_eq!(m_south.zone, TownZone::Plaza);

    // 6. Walk WEST to far-west end of Plaza -> opens Gran Floris Region Select
    let mut m_west = TownMotion::return_from_dungeon();
    m_west.x = 92.0;
    let mut opened_region = false;
    for _ in 0..40 {
        if step_town_motion(&mut m_west, -1, 0, 1.0 / 60.0) == TownStepEvent::OpenRegion {
            opened_region = true;
            break;
        }
    }
    assert!(
        opened_region,
        "walking west off Plaza must trigger OpenRegion"
    );

    // 7. Verify NPC actions at the current placements and on empty ground.
    let interactions = [
        (TownZone::SeriaRoom, "seria", TownNpcAction::Quest),
        (TownZone::SeriaRoom, "storage", TownNpcAction::Bag),
        (TownZone::Alley, "oran", TownNpcAction::Quest),
        (TownZone::Alley, "kanna", TownNpcAction::Shop),
        (TownZone::Alley, "sinda", TownNpcAction::Bag),
        (TownZone::Alley, "gsd", TownNpcAction::Loadout),
        (TownZone::Plaza, "firepot", TownNpcAction::DanjiMenu),
        (TownZone::Plaza, "fengzhen", TownNpcAction::Quest),
        (
            TownZone::SouthPlaza,
            "grandis",
            TownNpcAction::Dialogue("grandis"),
        ),
        (
            TownZone::SouthPlaza,
            "birken",
            TownNpcAction::Dialogue("birken"),
        ),
        (
            TownZone::SouthPlaza,
            "albert",
            TownNpcAction::Dialogue("albert"),
        ),
        (TownZone::WestCoastNorth, "sharan", TownNpcAction::Quest),
    ];
    for (zone, id, expected) in interactions {
        let npc = npc_placement(zone, id);
        assert_eq!(
            town_interact_action(zone, npc.x, npc.z),
            Some(expected),
            "interacting with {id} in {zone:?}",
        );
    }
    assert_eq!(
        town_interact_action(TownZone::GranFlorisEntrance, 100.0, 30.0),
        Some(TownNpcAction::Region)
    );
    for (zone, x) in [
        (TownZone::SeriaRoom, 520.0),
        (TownZone::Alley, 700.0),
        (TownZone::Plaza, 820.0),
        (TownZone::SouthPlaza, 650.0),
        (TownZone::WestCoast, 300.0),
    ] {
        assert_eq!(town_interact_action(zone, x, 20.0), None, "{zone:?}");
    }

    // 8. Plaza -> WestCoast -> WestCoastNorth (Sharan) -> WestCoast -> Plaza round trip
    let mut m_wc = TownMotion::enter_alley();
    m_wc.zone = TownZone::Plaza;
    m_wc.x = PLAZA_WIDTH - 92.0;
    m_wc.z = 40.0;
    let mut entered_wc = false;
    for _ in 0..100 {
        if step_town_motion(&mut m_wc, 1, 0, 1.0 / 60.0)
            == TownStepEvent::ZoneSwitched(TownZone::WestCoast)
        {
            entered_wc = true;
        }
    }
    assert!(entered_wc, "Plaza east edge must enter WestCoast");
    for _ in 0..90 {
        step_town_motion(&mut m_wc, 0, 0, 1.0 / 60.0);
    }
    m_wc.x = WEST_COAST_NORTH_ARCH_X;
    m_wc.z = TOWN_MAX_Z - 4.0;
    let mut entered_wcn = false;
    for _ in 0..45 {
        if step_town_motion(&mut m_wc, 0, 1, 1.0 / 60.0)
            == TownStepEvent::ZoneSwitched(TownZone::WestCoastNorth)
        {
            entered_wcn = true;
        }
    }
    assert!(
        entered_wcn,
        "WestCoast north archway must enter WestCoastNorth (Sharan)"
    );
    for _ in 0..30 {
        step_town_motion(&mut m_wc, 0, 0, 1.0 / 60.0);
    }
    m_wc.x = WEST_COAST_NORTH_SOUTH_ARCH_X;
    m_wc.z = 2.0;
    let mut returned_wc = false;
    for _ in 0..45 {
        if step_town_motion(&mut m_wc, 0, -1, 1.0 / 60.0)
            == TownStepEvent::ZoneSwitched(TownZone::WestCoast)
        {
            returned_wc = true;
        }
    }
    assert!(
        returned_wc,
        "WestCoastNorth south archway must return to WestCoast"
    );
}

#[test]
fn town_renders_800x600_all_three_zones_with_classic_hud_and_foot_ring() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let sprites = SpriteStore::load_from_root(&repo_root);
    assert!(
        sprites.get("hendonmyre").is_some(),
        "hendonmyre.png atlas must be registered and loaded"
    );
    assert!(
        sprites.get("seriaroom").is_some(),
        "seriaroom.png atlas must be registered and loaded"
    );
    let mut fonts = GlyphCache::new(None);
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
        stage: Some("mirkwooddeep"),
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
        region_selected: "mirkwooddeep",
        hint: None,
        seed: state.seed,
        stage_id: &state.stage_id,
        map_mode: MapMode::Radar,
        continue_hover: None,
        reward_card_hover: None,
    };

    let cases = [
        (TownZone::SeriaRoom, 360.0, 36.0, 0.0, false, 0.0, 1, 0.0),
        (TownZone::Alley, 432.0, 46.0, 110.0, false, 0.0, 1, 1.0),
        (TownZone::Plaza, 312.0, 32.0, 122.0, true, 0.35, -1, 0.0),
        (
            TownZone::SouthPlaza,
            820.0,
            26.0,
            460.0,
            true,
            0.72,
            -1,
            0.0,
        ),
        (TownZone::WestCoast, 960.0, 50.0, 600.0, false, 0.0, 1, 0.0),
        (
            TownZone::WestCoastNorth,
            760.0,
            50.0,
            400.0,
            false,
            0.0,
            1,
            0.0,
        ),
    ];

    for (zone, px, pz, cam_x, moving, walk, facing, title_alpha) in cases {
        let mut pixmap = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600 pixmap");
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

        // Verify classic bottom HUD HP capsule (left red liquid) & MP capsule (right blue liquid)
        let hp_px = pixmap.pixel(28, 560).expect("hp pixel");
        let mp_px = pixmap.pixel(770, 560).expect("mp pixel");
        assert!(
            hp_px.red() > 140 && hp_px.red() > hp_px.blue().saturating_add(60),
            "expected red HP capsule in classic town HUD for {zone:?}, got {:?}",
            hp_px
        );
        assert!(
            mp_px.blue() > 140 && mp_px.blue() > mp_px.red().saturating_add(60),
            "expected blue MP capsule in classic town HUD for {zone:?}, got {:?}",
            mp_px
        );

        // Verify no online channel banner is drawn at top-right (564..685, 0..24)
        // and the single-player 城镇地图(N) button is present at top-right.
        let mut base_pixmap = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600 pixmap");
        {
            let mut canvas = Canvas::new(&mut base_pixmap, &mut fonts);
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
        }

        let mut channel_diff = 0usize;
        for y in 0..24u32 {
            for x in 564..685u32 {
                if pixmap.pixel(x, y) != base_pixmap.pixel(x, y) {
                    channel_diff += 1;
                }
            }
        }
        assert_eq!(
            channel_diff, 0,
            "online channel banner must be removed from town top-right HUD for {zone:?}"
        );

        let mut social_menu_diff = 0usize;
        for y in 52..200u32 {
            for x in 690..799u32 {
                if pixmap.pixel(x, y) != base_pixmap.pixel(x, y) {
                    social_menu_diff += 1;
                }
            }
        }
        assert_eq!(
            social_menu_diff, 0,
            "multiplayer/social menu entries (决斗场/推荐好友/队伍信息/社区) must be removed for {zone:?}"
        );

        let mut map_btn_diff = 0usize;
        for y in 12..40u32 {
            for x in 690..796u32 {
                if pixmap.pixel(x, y) != base_pixmap.pixel(x, y) {
                    map_btn_diff += 1;
                }
            }
        }
        assert!(
            map_btn_diff > 100,
            "single-player 城镇地图(N) button must be rendered at top-right for {zone:?}, got {map_btn_diff} diff px"
        );
        let btn_ax = core_rs::constants::VIEW_LEFT as f32 + 742.0 / render_rs::VIEW_TO_RENDER_SCALE;
        let btn_ay = 26.0 / render_rs::VIEW_TO_RENDER_SCALE;
        assert!(
            render_rs::hit_test_town_map_button(btn_ax, btn_ay),
            "hit_test_town_map_button must match top-right 城镇地图(N) button"
        );
        assert!(
            !render_rs::hit_test_town_map_button(btn_ax, 180.0 / render_rs::VIEW_TO_RENDER_SCALE),
            "old 5th-row multiplayer slot must no longer trigger town map button"
        );

        // Verify bright neon-green foot ring under player boots
        let ground_y = if zone == TownZone::SeriaRoom {
            442.0
        } else {
            425.0
        };
        let foot_nx = ((px - cam_x) * (800.0 / 720.0)).round() as u32;
        let foot_ny = ((ground_y - pz) * (600.0 / 540.0)).round() as u32;
        let mut bright_green_count = 0usize;
        for y in foot_ny.saturating_sub(14)..=(foot_ny + 14).min(599) {
            for x in foot_nx.saturating_sub(36)..=(foot_nx + 36).min(799) {
                let p = pixmap.pixel(x, y).expect("foot pixel");
                if p.green() >= 210 && p.green() > p.blue().saturating_add(45) {
                    bright_green_count += 1;
                }
            }
        }
        assert!(
            bright_green_count >= 25,
            "expected bright neon-green oval foot ring under player in {zone:?} near ({foot_nx},{foot_ny}), found {bright_green_count} pixels"
        );
    }
}

#[test]
fn town_map_renders_native_arad_parchment_and_accurate_six_zone_blue_markers() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let sprites = SpriteStore::load_from_root(&repo_root);
    assert!(
        sprites.get("townmap").is_some(),
        "townmap.png must be loaded by SpriteStore"
    );
    let mut fonts = GlyphCache::new(None);
    let progress = progress_rs::defaults();
    let records = records_rs::empty_store();
    let loadout = vec![None; 6];
    let state = create_state(&CreateStateOptions {
        seed: Some(1),
        stage: Some("mirkwooddeep"),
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
        region_selected: "mirkwooddeep",
        hint: None,
        seed: state.seed,
        stage_id: &state.stage_id,
        map_mode: MapMode::Radar,
        continue_hover: None,
        reward_card_hover: None,
    };

    let mut render_zone_map = |zone: TownZone, player_x: f64| -> Pixmap {
        let mut pixmap = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600 pixmap");
        let cam_x = (player_x - 360.0).clamp(0.0, (zone.width() - 720.0).max(0.0));
        let mut canvas = Canvas::new(&mut pixmap, &mut fonts);
        draw_town_view(
            &mut canvas,
            &TownView {
                zone,
                player_x,
                player_z: 36.0,
                facing: 1,
                camera_x: cam_x,
                time: 1.5,
                moving: false,
                walk: 0.0,
                player_level: 3,
                player_name: "阿努纳奇",
                zone_fade_alpha: 0.0,
                active_cutscene: None,
                title_alpha: 0.0,
            },
            &sprites,
        );
        draw_town_hud(&mut canvas, &state, &sprites, &meta);
        render_rs::draw_town_map_overlay(&mut canvas, &sprites, zone, player_x);
        pixmap
    };

    let zones = [
        TownZone::SouthPlaza,
        TownZone::SeriaRoom,
        TownZone::Alley,
        TownZone::Plaza,
        TownZone::WestCoast,
        TownZone::WestCoastNorth,
    ];
    let maps: Vec<(TownZone, Pixmap)> = zones
        .iter()
        .map(|&z| {
            let mid_x = (z.min_x() + z.max_x()) * 0.5;
            (z, render_zone_map(z, mid_x))
        })
        .collect();

    let plaza_map = &maps[3].1;

    // 1. Full-viewport native 800x600 Town Map: native top-left blue `Town Map` badge at y=4..26
    //    and no dark letterbox frame around x=20..780, y=45..555.
    let mut top_badge_blue = 0usize;
    for y in 4..26u32 {
        for x in 6..96u32 {
            let p = plaza_map.pixel(x, y).expect("badge pixel");
            if p.blue() > p.red().saturating_add(25) && p.blue() >= 65 {
                top_badge_blue += 1;
            }
        }
    }
    assert!(
        top_badge_blue >= 180,
        "native 800x600 Town Map top-left blue badge must sit at y=4..26, found {top_badge_blue} px"
    );

    // Warm parchment fill across the outer left & right map regions (no dark 80px letterbox margins)
    let mut left_r = 0u64;
    let mut left_b = 0u64;
    let mut left_n = 0u64;
    for y in 420..520u32 {
        for x in 18..58u32 {
            let p = plaza_map.pixel(x, y).expect("left parchment");
            left_r += u64::from(p.red());
            left_b += u64::from(p.blue());
            left_n += 1;
        }
    }
    let mut right_r = 0u64;
    let mut right_b = 0u64;
    let mut right_n = 0u64;
    for y in 200..260u32 {
        for x in 740..782u32 {
            let p = plaza_map.pixel(x, y).expect("right parchment");
            right_r += u64::from(p.red());
            right_b += u64::from(p.blue());
            right_n += 1;
        }
    }
    assert!(
        left_r / left_n >= 120 && (left_r / left_n) > (left_b / left_n) + 25,
        "left outer map margin must show warm Arad parchment, not dark letterbox"
    );
    assert!(
        right_r / right_n >= 110 && (right_r / right_n) > (right_b / right_n) + 20,
        "right outer map margin must show warm Arad parchment, not dark letterbox"
    );

    // 2. Verify NO dark abstract box diagram remains over the road corridors
    //    (WestCoast road & Alley road must show warm beige parchment road, not dark box fills)
    let mut warm_road_px = 0usize;
    for &(rx, ry) in &[
        (480u32, 278u32), // 西海岸 main road (west of Lorian)
        (550u32, 286u32), // 西海岸 road gap (below 西海岸 label, between Kagon & Roger)
        (270u32, 248u32), // 赫顿玛尔 upper alley road gap (between Oran & Birken)
        (510u32, 198u32), // 海岸三番街 north road (west of Sharan)
    ] {
        let p = plaza_map.pixel(rx, ry).expect("road pixel");
        if p.red() >= 165 && p.green() >= 135 && p.blue() >= 80 && p.red() > p.blue() + 25 {
            warm_road_px += 1;
        }
    }
    assert_eq!(
        warm_road_px, 4,
        "open road corridors must show authentic warm parchment roads, not dark abstract boxes"
    );

    // 3. Locate the player blue marker centroid in each of the 6 zones by diffing against
    //    a map whose player is in a distant zone, filtering to bright blue/cyan marker pixels.
    let marker_centroid = |target: &Pixmap, reference: &Pixmap| -> (f32, f32, usize) {
        let mut sx = 0.0f64;
        let mut sy = 0.0f64;
        let mut count = 0usize;
        for y in 34..566u32 {
            for x in 10..790u32 {
                let pt = target.pixel(x, y).expect("pt");
                let pr = reference.pixel(x, y).expect("pr");
                let diff = (pt.red() as i32 - pr.red() as i32).abs()
                    + (pt.green() as i32 - pr.green() as i32).abs()
                    + (pt.blue() as i32 - pr.blue() as i32).abs();
                if diff > 60 && pt.blue() >= 145 && pt.blue() > pt.red().saturating_add(30) {
                    sx += x as f64;
                    sy += y as f64;
                    count += 1;
                }
            }
        }
        assert!(
            count >= 25,
            "expected visible blue player marker (>=25 blue/cyan diff px), got {count}"
        );
        (
            (sx / count as f64) as f32,
            (sy / count as f64) as f32,
            count,
        )
    };

    let mut centroids = Vec::new();
    for (idx, &(zone, ref pm)) in maps.iter().enumerate() {
        // Use a distant zone as clean reference so the two markers never overlap
        let ref_idx = if idx < 3 { 5 } else { 0 };
        let (cx, cy, cnt) = marker_centroid(pm, &maps[ref_idx].1);
        centroids.push((zone, cx, cy, cnt));
    }

    // All 6 zone markers must be mutually distinct
    for i in 0..centroids.len() {
        for j in (i + 1)..centroids.len() {
            let (za, xa, ya, _) = centroids[i];
            let (zb, xb, yb, _) = centroids[j];
            let dist = ((xa - xb).powi(2) + (ya - yb).powi(2)).sqrt();
            assert!(
                dist >= 18.0,
                "player markers for {za:?} ({xa:.1},{ya:.1}) and {zb:?} ({xb:.1},{yb:.1}) must be distinct (dist={dist:.1})"
            );
        }
    }

    let pos_of = |z: TownZone| -> (f32, f32) {
        centroids
            .iter()
            .find(|(tz, _, _, _)| *tz == z)
            .map(|&(_, x, y, _)| (x, y))
            .expect("zone centroid")
    };
    let (sp_x, sp_y) = pos_of(TownZone::SouthPlaza);
    let (al_x, al_y) = pos_of(TownZone::Alley);
    let (pl_x, pl_y) = pos_of(TownZone::Plaza);
    let (wc_x, wc_y) = pos_of(TownZone::WestCoast);
    let (wcn_x, wcn_y) = pos_of(TownZone::WestCoastNorth);

    assert!(
        pl_x < wc_x,
        "west-to-east topology must hold: Plaza({pl_x:.1}) < WestCoast({wc_x:.1})"
    );
    assert!(
        al_y < pl_y - 30.0 && pl_y < sp_y - 30.0,
        "3-tier Hendon Myre north-to-south topology must hold: Alley({al_x:.1},{al_y:.1}) < Plaza({pl_x:.1},{pl_y:.1}) < SouthPlaza({sp_x:.1},{sp_y:.1})"
    );
    assert!(
        wcn_y < wc_y - 45.0,
        "WestCoastNorth Sharan branch({wcn_x:.1},{wcn_y:.1}) must sit clearly north of WestCoast({wc_x:.1},{wc_y:.1})"
    );

    // 4. Walking east inside Plaza must move the blue marker smoothly east along the road
    let plaza_west = render_zone_map(TownZone::Plaza, TownZone::Plaza.min_x() + 20.0);
    let plaza_east = render_zone_map(TownZone::Plaza, TownZone::Plaza.max_x() - 20.0);
    let (pw_x, _, _) = marker_centroid(&plaza_west, &maps[5].1);
    let (pe_x, _, _) = marker_centroid(&plaza_east, &maps[5].1);
    assert!(
        pe_x > pw_x + 80.0,
        "walking east across Plaza must shift blue marker east: west={pw_x:.1}, east={pe_x:.1}"
    );
}

#[test]
fn town_map_render_frame_tracks_live_walking_and_zone_transition() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let sprites = SpriteStore::load_from_root(&repo_root);
    let mut fonts = GlyphCache::new(None);
    let progress = progress_rs::defaults();
    let records = records_rs::empty_store();
    let loadout = vec![None; 6];
    let state = create_state(&CreateStateOptions {
        seed: Some(1),
        stage: Some("mirkwood"),
        reference_profile: true,
        ..Default::default()
    });

    let mut render_with_motion = |motion: &TownMotion| -> Pixmap {
        let mut pixmap = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600 pixmap");
        let mut canvas = Canvas::new(&mut pixmap, &mut fonts);
        let frame = render_rs::SceneFrame {
            scene: render_rs::SceneContent::Town {
                view: TownView {
                    zone: motion.zone,
                    player_x: motion.x,
                    player_z: motion.z,
                    facing: motion.facing,
                    camera_x: motion.camera_x,
                    time: 1.5,
                    moving: motion.moving,
                    walk: motion.walk,
                    player_level: 3,
                    player_name: "阿努纳奇",
                    zone_fade_alpha: motion.zone_fade_alpha(),
                    active_cutscene: motion.active_cutscene,
                    title_alpha: 0.0,
                },
                state: &state,
            },
            progress: &progress,
            records: &records,
            loadout: &loadout,
            map_mode: MapMode::Radar,
            region_selected: "mirkwood",
            overlay: render_rs::ModalOverlay {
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
                town_map_open: true,
                system_menu: render_rs::SystemMenuState::default(),
                hint: None,
                hover_view: None,
                drag_payload: None,
                panel_offset: (0.0, 0.0),
            },
        };
        render_rs::render_frame(&mut canvas, &sprites, &frame);
        pixmap
    };

    // Distant reference frame (WestCoastNorth) so blue marker never overlaps Plaza/WestCoast markers
    let mut ref_motion = TownMotion::enter_seria_room();
    ref_motion.zone = TownZone::WestCoastNorth;
    ref_motion.x = (TownZone::WestCoastNorth.min_x() + TownZone::WestCoastNorth.max_x()) * 0.5;
    let ref_frame = render_with_motion(&ref_motion);

    let marker_centroid = |target: &Pixmap, reference: &Pixmap| -> (f32, f32) {
        let mut sx = 0.0f64;
        let mut sy = 0.0f64;
        let mut count = 0usize;
        for y in 34..566u32 {
            for x in 10..790u32 {
                let pt = target.pixel(x, y).expect("pt");
                let pr = reference.pixel(x, y).expect("pr");
                let diff = (pt.red() as i32 - pr.red() as i32).abs()
                    + (pt.green() as i32 - pr.green() as i32).abs()
                    + (pt.blue() as i32 - pr.blue() as i32).abs();
                if diff > 60 && pt.blue() >= 145 && pt.blue() > pt.red().saturating_add(30) {
                    sx += x as f64;
                    sy += y as f64;
                    count += 1;
                }
            }
        }
        assert!(
            count >= 25,
            "expected visible blue marker on render_frame output, got {count} px"
        );
        ((sx / count as f64) as f32, (sy / count as f64) as f32)
    };

    // Start on west side of Plaza, render frame with town_map_open = true
    let mut motion = TownMotion::enter_seria_room();
    motion.zone = TownZone::Plaza;
    motion.x = TownZone::Plaza.min_x() + 120.0;
    motion.z = 40.0;
    let frame_start = render_with_motion(&motion);
    let (x0, y0) = marker_centroid(&frame_start, &ref_frame);

    // Step east within Plaza (live walking while map is open)
    for _ in 0..80 {
        let _ = step_town_motion(&mut motion, 1, 0, 0.05);
    }
    assert_eq!(motion.zone, TownZone::Plaza);
    let frame_mid = render_with_motion(&motion);
    let (x1, y1) = marker_centroid(&frame_mid, &ref_frame);
    assert!(
        x1 > x0 + 40.0,
        "live walking east in Plaza must move blue marker right on render_frame: start={x0:.1}, mid={x1:.1}"
    );
    assert!(
        (y1 - y0).abs() < 6.0,
        "walking along Plaza road should keep marker on Plaza horizontal band: y0={y0:.1}, y1={y1:.1}"
    );

    // Continue walking east across Plaza -> WestCoast transition while map stays open
    for _ in 0..240 {
        let _ = step_town_motion(&mut motion, 1, 0, 0.05);
        if motion.zone == TownZone::WestCoast {
            break;
        }
    }
    for _ in 0..20 {
        let _ = step_town_motion(&mut motion, 0, 0, 0.05);
    }
    assert_eq!(
        motion.zone,
        TownZone::WestCoast,
        "continuing east from Plaza must transition into WestCoast"
    );
    let frame_wc = render_with_motion(&motion);
    let (x2, y2) = marker_centroid(&frame_wc, &ref_frame);
    assert!(
        x2 > x1 + 40.0 && y2 < y1 - 15.0,
        "crossing Plaza -> WestCoast must move rendered blue marker to WestCoast road: plaza=({x1:.1},{y1:.1}), westcoast=({x2:.1},{y2:.1})"
    );
}

#[test]
fn test_hendonmyre_added_npcs_hit_test_native_render_and_dialogue_panel() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sprites = SpriteStore::load_from_root(&root);
    assert!(
        sprites.get("hendonmyreNpcs").is_some(),
        "assets/hendonmyre-npcs.png must be loaded into SpriteStore as 'hendonmyreNpcs'"
    );

    // Hit-test each NPC's torso at its current position in the outdoor scene.
    let cases = [
        (TownZone::SouthPlaza, "birken"),
        (TownZone::Plaza, "kiri"),
        (TownZone::WestCoast, "lorian"),
        (TownZone::WestCoastNorth, "iris"),
    ];
    for (zone, expected_id) in cases {
        let npc = npc_placement(zone, expected_id);
        let cam = (npc.x - VIEW_WIDTH * 0.5).clamp(0.0, zone.width() - VIEW_WIDTH);
        let ax = core_rs::constants::VIEW_LEFT as f32 + (npc.x - cam) as f32;
        let ay = 425.0 - npc.z as f32 - 45.0;
        assert_eq!(
            render_rs::hit_test_town_npc(zone, cam, ax, ay),
            Some(TownNpcAction::Dialogue(expected_id)),
            "clicking {expected_id} in {zone:?} must open their dialogue",
        );
    }

    // Offscreen render with Kiri visible in Plaza and Lorian and Kagon in West Coast.
    let mut glyphs = GlyphCache::new(None);
    let mut pm_plaza = Pixmap::new(
        core_rs::constants::ARENA_WIDTH as u32,
        core_rs::constants::ARENA_HEIGHT as u32,
    )
    .expect("pixmap");
    {
        let mut c = Canvas::new(&mut pm_plaza, &mut glyphs);
        let view = TownView {
            zone: TownZone::Plaza,
            player_x: 1800.0,
            player_z: 20.0,
            facing: 1,
            camera_x: PLAZA_WIDTH - VIEW_WIDTH,
            time: 0.5,
            moving: false,
            walk: 0.0,
            player_level: 5,
            player_name: "测试",
            zone_fade_alpha: 0.0,
            active_cutscene: None,
            title_alpha: 0.0,
        };
        draw_town_view(&mut c, &view, &sprites);
    }
    let mut pm_wc = Pixmap::new(
        core_rs::constants::ARENA_WIDTH as u32,
        core_rs::constants::ARENA_HEIGHT as u32,
    )
    .expect("pixmap");
    {
        let mut c = Canvas::new(&mut pm_wc, &mut glyphs);
        let view = TownView {
            zone: TownZone::WestCoast,
            player_x: 900.0,
            player_z: 20.0,
            facing: 1,
            camera_x: 540.0,
            time: 0.5,
            moving: false,
            walk: 0.0,
            player_level: 5,
            player_name: "测试",
            zone_fade_alpha: 0.0,
            active_cutscene: None,
            title_alpha: 0.0,
        };
        draw_town_view(&mut c, &view, &sprites);
    }

    // Flavor dialogue panel renders and its close button resolves to PanelAction::Close
    let progress = progress_rs::defaults();
    let panel = ProgressPanelKind::NpcDialogue("kiri");
    let mut pm_dlg = Pixmap::new(
        core_rs::constants::ARENA_WIDTH as u32,
        core_rs::constants::ARENA_HEIGHT as u32,
    )
    .expect("pixmap");
    {
        let mut c = Canvas::new(&mut pm_dlg, &mut glyphs);
        render_rs::draw_progress_panel(&mut c, &sprites, panel, &progress, None);
    }
    let non_black = pm_dlg
        .data()
        .chunks_exact(4)
        .filter(|px| px[3] > 200 && (px[0] > 30 || px[1] > 30 || px[2] > 30))
        .count();
    assert!(
        non_black > 5000,
        "NpcDialogue panel must render a visible dialog frame, got {non_black} lit px"
    );
    assert_eq!(
        render_rs::hit_test_progress_panel(panel, &progress, 480.0, 326.0),
        Some(render_rs::PanelAction::Close),
        "clicking Close button on NpcDialogue panel must return PanelAction::Close"
    );
}

#[test]
fn town_map_projects_all_22_open_zone_npcs_inside_roads_without_overlap_and_aligns_player_pin() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let sprites = SpriteStore::load_from_root(&repo_root);
    let tm = sprites.get("townmap").expect("townmap.png must be loaded");
    let mut fonts = GlyphCache::new(None);

    // 1. Exact native 800x600 beige road box bounds for every open zone (matching `00003-过去的城镇1.mp4`).
    let road_bounds = |zone: TownZone| -> (f32, f32, f32, f32) {
        match zone {
            TownZone::SeriaRoom => (280.0, 315.0, 268.0, 286.0),
            TownZone::Alley => (212.0, 363.0, 231.0, 263.0),
            TownZone::GranFlorisEntrance => (150.0, 208.0, 293.0, 323.0),
            TownZone::Plaza => (204.0, 425.0, 285.0, 325.0),
            TownZone::SouthPlaza => (190.0, 418.0, 345.0, 375.0),
            TownZone::WestCoast => (430.0, 619.0, 255.0, 293.0),
            TownZone::WestCoastNorth => (465.0, 613.0, 180.0, 215.0),
        }
    };

    let open_zones = [
        TownZone::SeriaRoom,
        TownZone::Alley,
        TownZone::GranFlorisEntrance,
        TownZone::Plaza,
        TownZone::SouthPlaza,
        TownZone::WestCoast,
        TownZone::WestCoastNorth,
    ];

    // Check monotonic east progression & road containment across every open zone
    for zone in open_zones {
        let (rx0, rx1, ry0, ry1) = road_bounds(zone);
        let mut prev_x = f32::NEG_INFINITY;
        for step in 0..=20 {
            let t = step as f64 / 20.0;
            let px = zone.min_x() + t * (zone.max_x() - zone.min_x());
            let (nx, ny) = render_rs::town_map_marker_native_pos(zone, px);
            assert!(
                nx >= rx0 + 7.5 && nx <= rx1 - 7.5 && ny >= ry0 + 7.5 && ny <= ry1 - 7.5,
                "{zone:?} player_x={px:.1} -> ({nx:.1},{ny:.1}) clips outside road box [{rx0}..{rx1}, {ry0}..{ry1}]"
            );
            assert!(
                nx >= prev_x,
                "{zone:?} projection must be monotonically non-decreasing: prev={prev_x:.2}, cur={nx:.2}"
            );
            prev_x = nx;
        }
    }

    // 2. Render map with player standing at far-west SouthPlaza (away from NPCs) and verify
    //    all 20 open-zone NPCs render distinct portrait pixels vs the raw base map, with zero overlap.
    let mut pixmap = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600 pixmap");
    {
        let mut canvas = Canvas::new(&mut pixmap, &mut fonts);
        render_rs::draw_town_map_overlay(&mut canvas, &sprites, TownZone::SouthPlaza, 80.0);
    }

    let mut total_npc_portraits = 0usize;
    for zone in open_zones {
        let (rx0, rx1, ry0, ry1) = road_bounds(zone);
        let mut xs_in_zone: Vec<(&str, f32, f32)> = Vec::new();
        for npc in core_rs::town::town_npcs_for_zone(zone) {
            if matches!(npc.id, "storage" | "mailbox" | "woo" | "bead" | "aisha") {
                continue;
            }
            total_npc_portraits += 1;
            let (nx, ny) = render_rs::town_map_marker_native_pos(zone, npc.x);
            assert!(
                nx >= rx0 + 7.5 && nx <= rx1 - 7.5 && ny >= ry0 + 7.5 && ny <= ry1 - 7.5,
                "NPC {} in {zone:?} ({nx:.1},{ny:.1}) must sit cleanly inside road box [{rx0}..{rx1}, {ry0}..{ry1}]",
                npc.id
            );
            xs_in_zone.push((npc.id, nx, ny));

            // Compare rendered 15x15 portrait region against raw base townmap.png (y=0..600)
            let x_start = (nx - 7.0).round().max(0.0) as u32;
            let y_start = (ny - 7.0).round().max(0.0) as u32;
            let mut diff_px = 0usize;
            for dy in 0..14u32 {
                for dx in 0..14u32 {
                    let sx = (x_start + dx).min(799);
                    let sy = (y_start + dy).min(599);
                    let rendered = pixmap.pixel(sx, sy).expect("rendered px");
                    let base = tm.pixel(sx, sy).expect("base px");
                    let d = (rendered.red() as i32 - base.red() as i32).abs()
                        + (rendered.green() as i32 - base.green() as i32).abs()
                        + (rendered.blue() as i32 - base.blue() as i32).abs();
                    if d > 35 {
                        diff_px += 1;
                    }
                }
            }
            assert!(
                diff_px >= 60,
                "open-zone NPC '{}' in {zone:?} at ({nx:.1},{ny:.1}) must render native 15x15 portrait (>=60 diff px vs parchment), got {diff_px}",
                npc.id
            );
        }

        // Verify zero horizontal overlap between any two NPC portraits in the same zone
        xs_in_zone.sort_by(|a, b| a.1.total_cmp(&b.1));
        for pair in xs_in_zone.windows(2) {
            let (id_a, xa, _) = pair[0];
            let (id_b, xb, _) = pair[1];
            let gap = xb - xa;
            assert!(
                gap >= 15.0,
                "NPC portraits '{}' ({xa:.1}) and '{}' ({xb:.1}) in {zone:?} overlap (dx={gap:.1} < 15.0)",
                id_a,
                id_b
            );
        }
    }
    assert_eq!(
        total_npc_portraits, 20,
        "expected exactly 20 open-zone NPC portraits (Seria + 4 Alley + 4 Plaza + 3 SouthPlaza + 5 WestCoast + 3 WestCoastNorth)"
    );

    // 3. Walking up to any NPC places the blue player marker directly on top of that NPC's portrait
    for &(zone, npc_id) in &[
        (TownZone::Alley, "kanna"),
        (TownZone::Alley, "gsd"),
        (TownZone::Plaza, "norton"),
        (TownZone::Plaza, "kiri"),
        (TownZone::SouthPlaza, "grandis"),
        (TownZone::SouthPlaza, "albert"),
        (TownZone::WestCoast, "lorian"),
        (TownZone::WestCoast, "woodpot"),
        (TownZone::WestCoastNorth, "waterpot"),
    ] {
        let npc = core_rs::town::town_npcs_for_zone(zone)
            .iter()
            .find(|n| n.id == npc_id)
            .expect("npc exists");
        let (expected_nx, expected_ny) = render_rs::town_map_marker_native_pos(zone, npc.x);

        let mut at_npc = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("pixmap");
        {
            let mut canvas = Canvas::new(&mut at_npc, &mut fonts);
            render_rs::draw_town_map_overlay(&mut canvas, &sprites, zone, npc.x);
        }
        let mut sx = 0.0f64;
        let mut sy = 0.0f64;
        let mut cnt = 0usize;
        for y in 34..566u32 {
            for x in 10..790u32 {
                let pt = at_npc.pixel(x, y).expect("pt");
                let pr = pixmap.pixel(x, y).expect("pr");
                let diff = (pt.red() as i32 - pr.red() as i32).abs()
                    + (pt.green() as i32 - pr.green() as i32).abs()
                    + (pt.blue() as i32 - pr.blue() as i32).abs();
                if diff > 60 && pt.blue() >= 145 && pt.blue() > pt.red().saturating_add(30) {
                    sx += x as f64;
                    sy += y as f64;
                    cnt += 1;
                }
            }
        }
        assert!(cnt >= 25, "blue pin must be visible at {npc_id}");
        let cx = (sx / cnt as f64) as f32;
        let cy = (sy / cnt as f64) as f32;
        let dist = ((cx - expected_nx).powi(2) + (cy - expected_ny).powi(2)).sqrt();
        assert!(
            dist <= 5.0,
            "blue player pin at {npc_id} ({cx:.1},{cy:.1}) must sit on top of portrait ({expected_nx:.1},{expected_ny:.1}), dist={dist:.1}"
        );
    }
}

#[test]
fn town_map_renders_static_outer_region_arad_npc_portraits_matching_00003() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let sprites = SpriteStore::load_from_root(&repo_root);
    let tm = sprites.get("townmap").expect("townmap.png must be loaded");
    let mut fonts = GlyphCache::new(None);

    let mut pixmap = Pixmap::new(RENDER_WIDTH, RENDER_HEIGHT).expect("800x600 pixmap");
    {
        let mut canvas = Canvas::new(&mut pixmap, &mut fonts);
        render_rs::draw_town_map_overlay(&mut canvas, &sprites, TownZone::SouthPlaza, 80.0);
    }

    // Representative unopened outer-region landmarks across Arad Continent (matching 00003):
    let outer_regions = [
        ("斯顿雪域 Balena", 150u32, 162u32),
        ("斯顿雪域 Orca", 170u32, 162u32),
        ("斯顿雪域 Mintai", 218u32, 182u32),
        ("亡者峡谷通道 Simona", 438u32, 182u32),
        ("海岸三番街 Marlene", 584u32, 148u32),
        ("西海岸外围 Ophelia", 618u32, 198u32),
        ("艾尔文防线 Linus", 480u32, 344u32),
        ("艾尔文防线 土罐", 544u32, 344u32),
        ("阿法利亚营地 Breeze", 510u32, 430u32),
        ("阿法利亚营地 Klonter", 574u32, 430u32),
        ("阿法利亚营地 铁罐", 594u32, 430u32),
    ];

    for (label, cx, cy) in outer_regions {
        let mut diff_px = 0usize;
        for dy in 0..14u32 {
            for dx in 0..14u32 {
                let sx = (cx.saturating_sub(7) + dx).min(799);
                let sy = (cy.saturating_sub(7) + dy).min(599);
                let rendered = pixmap.pixel(sx, sy).expect("rendered px");
                let base = tm.pixel(sx, sy).expect("base px");
                let d = (rendered.red() as i32 - base.red() as i32).abs()
                    + (rendered.green() as i32 - base.green() as i32).abs()
                    + (rendered.blue() as i32 - base.blue() as i32).abs();
                if d > 35 {
                    diff_px += 1;
                }
            }
        }
        assert!(
            diff_px >= 60,
            "outer-region portrait '{label}' at ({cx},{cy}) must render native 15x15 icon (>=60 diff px vs base parchment), got {diff_px}"
        );
    }
}

#[test]
fn iris_renders_facing_right_toward_waterpot() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sprites = SpriteStore::load_from_root(&root);
    let iris = npc_placement(TownZone::WestCoastNorth, "iris");
    assert_eq!(iris.facing, 1, "Iris must face right (+1) toward Waterpot");

    let cam = (iris.x - VIEW_WIDTH * 0.5).clamp(0.0, TownZone::WestCoastNorth.width() - VIEW_WIDTH);
    let mut glyphs = GlyphCache::new(None);
    let mut pm = Pixmap::new(
        core_rs::constants::ARENA_WIDTH as u32,
        core_rs::constants::ARENA_HEIGHT as u32,
    )
    .expect("pixmap");
    {
        let mut c = Canvas::new(&mut pm, &mut glyphs);
        let view = TownView {
            zone: TownZone::WestCoastNorth,
            player_x: 200.0,
            player_z: 20.0,
            facing: 1,
            camera_x: cam,
            time: 0.0,
            moving: false,
            walk: 0.0,
            player_level: 3,
            player_name: "测试",
            zone_fade_alpha: 0.0,
            active_cutscene: None,
            title_alpha: 0.0,
        };
        draw_town_view(&mut c, &view, &sprites);
    }

    // Iris's sprite is centered at `sx` with width 73, height 115, bottom at `425 - 74 = 351`.
    // When facing right (horizontally flipped), her golden lute sits in the RIGHT half (`x > sx`)
    // of the upper torso band (`y = bottom - 110 .. bottom - 75`).
    let sx = (core_rs::constants::VIEW_LEFT as f32 + (iris.x - cam) as f32).round() as i32;
    let bottom = (425.0 - iris.z as f32).round() as i32;
    let mut left_gold = 0usize;
    let mut right_gold = 0usize;
    for y in (bottom - 110)..(bottom - 75) {
        for dx in -36..36 {
            let x = (sx + dx).clamp(0, pm.width() as i32 - 1) as u32;
            let py = y.clamp(0, pm.height() as i32 - 1) as u32;
            let px = pm.pixel(x, py).expect("px");
            if px.red() > 180 && px.green() > 110 && px.blue() < 110 {
                if dx < 0 {
                    left_gold += 1;
                } else {
                    right_gold += 1;
                }
            }
        }
    }
    assert!(
        right_gold > left_gold + 20,
        "Iris's golden lute must be on the RIGHT half (facing Waterpot, not Sharan): left_gold={left_gold}, right_gold={right_gold}"
    );
}
