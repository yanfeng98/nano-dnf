//! Behavioral tests for reworked Slayer skills `十字斩` (`crossSlash`) and `银光落刃` (`silverFall`).

use core_rs::enemy::create_enemy;
use core_rs::{create_state, step, CreateStateOptions, Input, Prop, ARENA_GROUND_Y, TABLES};

const DT: f64 = 1.0 / 60.0;

fn training_state(seed: u32) -> core_rs::State {
    let mut s = create_state(&CreateStateOptions {
        seed: Some(seed),
        stage: Some("sunderlandpoison"),
        ..Default::default()
    });
    s.player.x = 300.0;
    s.player.y = ARENA_GROUND_Y;
    s.player.z = 50.0;
    s.player.facing = 1;
    s.player.on_ground = true;
    s.player.mp = s.player.max_mp;
    s.enemies.clear();
    s.props.clear();
    s
}

fn spawn_dummy(s: &mut core_rs::State, id: u32, x: f64, z: f64, hp: f64) {
    let mut e = create_enemy(s, "grunt", x, z, None, None);
    e.id = id;
    e.hp = hp;
    e.max_hp = hp;
    e.activated = false;
    s.enemies.push(e);
}

#[test]
fn cross_slash_single_press_recovers_fast_without_launching_wave() {
    let mut s = training_state(101);
    spawn_dummy(&mut s, 1, 355.0, 50.0, 500.0);
    let start_x = s.player.x;

    // Single press and release of crossSlash
    let mut inp = Input::default();
    inp.set_skill("crossSlash", true);
    step(&mut s, &inp, Some(DT));
    assert_eq!(s.player.skill_id.as_deref(), Some("crossSlash"));

    let mut saw_shot = false;
    let mut saw_carve_cue = false;
    let mut recovered_at = None;
    let mut prev_x = s.player.x;
    let mut max_frame_dx = 0.0f64;
    let mut moving_frames = 0usize;
    let idle = Input::default();
    for tick in 1..=50 {
        step(&mut s, &idle, Some(DT));
        let frame_dx = s.player.x - prev_x;
        assert!(
            frame_dx >= -1e-6,
            "single-press crossSlash facing right must not move backward (tick={tick}, frame_dx={frame_dx:.3})"
        );
        if frame_dx > 0.1 {
            moving_frames += 1;
        }
        max_frame_dx = max_frame_dx.max(frame_dx);
        prev_x = s.player.x;
        if s.shots.iter().any(|sh| sh.skill_id == "crossSlash") {
            saw_shot = true;
        }
        if s.sounds.iter().any(|ev| ev.kind == "crossSlashCarve") {
            saw_carve_cue = true;
        }
        if s.player.skill_id.is_none() && recovered_at.is_none() {
            recovered_at = Some(tick as f64 * DT);
        }
    }

    let rec = recovered_at.expect("single-press crossSlash must recover well within 0.83s");
    assert!(
        rec <= 0.58,
        "single-press crossSlash must recover in ~0.48-0.55s, got {rec:.3}s"
    );
    assert!(
        !saw_shot,
        "single-press crossSlash must NOT auto-launch the blood cross wave projectile"
    );
    assert!(
        saw_carve_cue,
        "crossSlash opener should emit crossSlashCarve audio cue"
    );
    let total_dx = s.player.x - start_x;
    assert!(
        (total_dx - 45.5).abs() <= 2.5,
        "single-press crossSlash must smoothly advance ~0.54 body widths (~45.5px), got dx={total_dx:.2}"
    );
    assert!(
        moving_frames >= 8 && max_frame_dx <= 6.0,
        "single-press crossSlash advance must be smooth across multiple frames (moving_frames={moving_frames}, max_frame_dx={max_frame_dx:.2})"
    );
    assert!(
        s.enemies[0].hp < 500.0,
        "crossSlash 2-slash opener must damage enemy in front"
    );
}

fn make_solid_stump(x: f64, z: f64) -> Prop {
    Prop {
        piece: "stump".to_string(),
        x,
        z,
        scale: None,
        sort_z: None,
        solid: true,
        scattered: true,
        hp: 0,
        hit_t: 0.0,
        broken: false,
        broken_at: -1.0,
        gone: false,
        native_pillar: None,
        native_footprint: None,
        native_decoration: None,
        native_animation_started_at: 0.0,
        spawn_timer: 0.0,
        spawned_count: 0,
        drops_left: 0,
    }
}

#[test]
fn cross_slash_stage1_hitbox_advances_with_player_and_respects_obstacles_and_bounds() {
    // 1. Enemy placed just beyond stationary reach (x=300 + reach 88 = 388, enemy left edge at 398)
    //    must be hit once Stage-1 advance carries the player & hitbox forward (~+34px at hit 2).
    let mut s = training_state(102);
    spawn_dummy(&mut s, 1, 415.0, 50.0, 500.0);
    let mut press = Input::default();
    press.set_skill("crossSlash", true);
    let idle = Input::default();
    step(&mut s, &press, Some(DT));
    for _ in 0..40 {
        step(&mut s, &idle, Some(DT));
    }
    assert!(
        s.enemies[0].hp < 500.0,
        "crossSlash Stage-1 forward advance must carry the hitbox forward to hit enemy at x=415"
    );

    // 2. Solid prop obstacle directly in front blocks Stage-1 forward advance.
    let mut s_prop = training_state(103);
    let start_x = s_prop.player.x;
    s_prop.props.push(make_solid_stump(start_x + 42.0, 50.0));
    step(&mut s_prop, &press, Some(DT));
    for _ in 0..40 {
        step(&mut s_prop, &idle, Some(DT));
    }
    assert!(
        s_prop.player.x < start_x + 30.0,
        "solid prop ahead must stop crossSlash Stage-1 advance (x={:.1}, start={start_x:.1})",
        s_prop.player.x
    );

    // 3. Room right boundary clamps Stage-1 forward advance.
    let mut s_bound = training_state(104);
    let room_right = s_bound.room.as_ref().unwrap().width;
    s_bound.player.x = room_right - 35.0;
    step(&mut s_bound, &press, Some(DT));
    for _ in 0..40 {
        step(&mut s_bound, &idle, Some(DT));
    }
    assert!(
        s_bound.player.x <= room_right,
        "room bounds must clamp crossSlash Stage-1 advance (x={:.1}, room_right={room_right:.1})",
        s_bound.player.x
    );

    // 4. Facing left advances smoothly in -x direction by ~45.5px.
    let mut s_left = training_state(105);
    s_left.player.facing = -1;
    let start_left = s_left.player.x;
    step(&mut s_left, &press, Some(DT));
    for _ in 0..40 {
        step(&mut s_left, &idle, Some(DT));
    }
    let dx_left = s_left.player.x - start_left;
    assert!(
        (dx_left + 45.5).abs() <= 2.5,
        "facing left crossSlash must advance ~-45.5px, got dx={dx_left:.2}"
    );
}

#[test]
fn cross_slash_second_press_launches_blood_cross_wave_and_inflicts_bleed() {
    let mut s = training_state(202);
    // Distant enemy that only the launched blood-cross wave projectile can reach
    spawn_dummy(&mut s, 1, 490.0, 50.0, 500.0);

    // 1st press: start opener
    let mut press = Input::default();
    press.set_skill("crossSlash", true);
    let idle = Input::default();
    let mut prev_x = s.player.x;
    let mut max_frame_dx = 0.0f64;
    let mut stage2_start_x: Option<f64> = None;
    let mut stage2_moving_frames = 0usize;

    step(&mut s, &press, Some(DT));
    max_frame_dx = max_frame_dx.max((s.player.x - prev_x).abs());
    prev_x = s.player.x;

    // Release key for 12 ticks (~0.20s, inside opener window)
    for _ in 0..12 {
        step(&mut s, &idle, Some(DT));
        max_frame_dx = max_frame_dx.max((s.player.x - prev_x).abs());
        prev_x = s.player.x;
    }
    assert_eq!(s.player.skill_id.as_deref(), Some("crossSlash"));

    // 2nd press during the cross window -> triggers follow-up wave launch!
    step(&mut s, &press, Some(DT));
    let mut saw_wave_shot = false;
    let mut saw_wave_cue = false;
    let mut saw_bleed = false;
    if s.player.cross_slash_stage == 2 && stage2_start_x.is_none() {
        stage2_start_x = Some(prev_x);
    }
    let dx0 = s.player.x - prev_x;
    max_frame_dx = max_frame_dx.max(dx0.abs());
    if s.player.cross_slash_stage == 2 && dx0 > 0.1 {
        stage2_moving_frames += 1;
    }
    prev_x = s.player.x;

    for _ in 0..60 {
        step(&mut s, &idle, Some(DT));
        if s.player.cross_slash_stage == 2 && stage2_start_x.is_none() {
            stage2_start_x = Some(prev_x);
        }
        let frame_dx = s.player.x - prev_x;
        max_frame_dx = max_frame_dx.max(frame_dx.abs());
        if s.player.cross_slash_stage == 2 && frame_dx > 0.1 {
            stage2_moving_frames += 1;
        }
        prev_x = s.player.x;
        if s.shots.iter().any(|sh| sh.skill_id == "crossSlash") {
            saw_wave_shot = true;
        }
        if s.sounds.iter().any(|ev| ev.kind == "crossSlashWave") {
            saw_wave_cue = true;
        }
        if s.enemies[0].bleed.is_some() {
            saw_bleed = true;
        }
    }

    let s2_start = stage2_start_x.expect("2nd press must enter crossSlash stage 2");
    let stage2_dx = s.player.x - s2_start;
    assert!(
        max_frame_dx <= 6.0,
        "crossSlash stage 1->2 transition and push-out must be smooth without 22px 1-frame snap (max_frame_dx={max_frame_dx:.2})"
    );
    assert!(
        stage2_moving_frames >= 6 && (stage2_dx - 22.0).abs() <= 2.5,
        "stage 2 push-out must smoothly press forward ~22px over multiple frames (frames={stage2_moving_frames}, dx={stage2_dx:.2})"
    );
    assert!(
        s.player
            .skill_cooldowns
            .get("crossSlash")
            .copied()
            .unwrap_or(0.0)
            > 0.0,
        "crossSlash must be on cooldown after 2-stage combo"
    );

    assert!(
        saw_wave_shot,
        "2nd press during crossSlash window must launch blood-cross wave projectile"
    );
    assert!(
        saw_wave_cue,
        "2nd press wave launch must emit crossSlashWave audio cue"
    );
    assert!(
        s.enemies[0].hp < 500.0,
        "launched blood-cross wave must hit distant enemy at x=490"
    );
    assert!(
        saw_bleed,
        "crossSlash blood-cross wave / opener should inflict EnemyBleed"
    );
}

#[test]
fn silver_fall_registered_in_skill_order_and_castable_midair_via_own_key_or_upslash() {
    assert!(
        TABLES.skill_order.iter().any(|s| s == "silverFall"),
        "silverFall must be in TABLES.skill_order for skill library & quickbar assignment"
    );

    // 1. Grounded press of silverFall must NOT cast or spend MP
    let mut s = training_state(303);
    let mp0 = s.player.mp;
    let mut press_sf = Input::default();
    press_sf.set_skill("silverFall", true);
    step(&mut s, &press_sf, Some(DT));
    assert_eq!(s.player.skill_id, None, "silverFall is airOnly on ground");
    assert_eq!(s.player.mp, mp0, "grounded silverFall must not consume MP");

    // 2. Mid-air press of silverFall's own hotkey casts silverFall
    s.player.on_ground = false;
    s.player.y = ARENA_GROUND_Y - 90.0;
    s.player.vy = -120.0;
    step(&mut s, &press_sf, Some(DT));
    assert_eq!(
        s.player.skill_id.as_deref(),
        Some("silverFall"),
        "mid-air silverFall hotkey must cast silverFall"
    );

    // 3. Mid-air press of upSlash preserves classic fallback to silverFall
    let mut s2 = training_state(304);
    s2.player.on_ground = false;
    s2.player.y = ARENA_GROUND_Y - 90.0;
    s2.player.vy = -120.0;
    let mut press_up = Input::default();
    press_up.set_skill("upSlash", true);
    step(&mut s2, &press_up, Some(DT));
    assert_eq!(
        s2.player.skill_id.as_deref(),
        Some("silverFall"),
        "mid-air upSlash fallback must still cast silverFall"
    );
}

#[test]
fn silver_fall_vertical_plunge_zero_drift_and_circular_height_scaled_shockwave() {
    // Run from a LOW hop (~28px) vs a HIGH jump (~130px)
    let run_plunge = |height: f64| -> (f64, f64, f64, f64, bool) {
        let mut s = training_state(404);
        let start_x = s.player.x;
        // Enemies both BEHIND (-95px) and IN FRONT (+95px) of landing point
        spawn_dummy(&mut s, 1, start_x - 95.0, 50.0, 500.0);
        spawn_dummy(&mut s, 2, start_x + 95.0, 50.0, 500.0);

        s.player.on_ground = false;
        s.player.y = ARENA_GROUND_Y - height;
        s.player.vx = 180.0; // even with prior horizontal velocity, plunge must go strictly vertical
        s.player.vy = 0.0;

        let mut press_sf = Input::default();
        press_sf.set_skill("silverFall", true);
        let idle = Input::default();
        step(&mut s, &press_sf, Some(DT));
        assert_eq!(s.player.skill_id.as_deref(), Some("silverFall"));

        let mut max_dx = 0.0f64;
        let mut wave_radius = 0.0f64;
        let mut saw_land_cue = false;
        for _ in 0..45 {
            step(&mut s, &idle, Some(DT));
            max_dx = max_dx.max((s.player.x - start_x).abs());
            if let Some(eff) = s.effects.iter().find(|e| e.kind == "silverShockwave") {
                wave_radius = wave_radius.max(eff.radius);
            }
            if s.sounds.iter().any(|ev| ev.kind == "silverFallLand") {
                saw_land_cue = true;
            }
        }
        let dmg_behind = 500.0 - s.enemies[0].hp;
        let dmg_front = 500.0 - s.enemies[1].hp;
        (max_dx, wave_radius, dmg_behind, dmg_front, saw_land_cue)
    };

    let (low_dx, low_r, low_behind, _low_front, low_cue) = run_plunge(24.0);
    let (high_dx, high_r, high_behind, high_front, high_cue) = run_plunge(130.0);

    assert!(
        low_dx < 4.0 && high_dx < 4.0,
        "silverFall must plunge vertically with no forward lunge (low_dx={low_dx:.1}, high_dx={high_dx:.1})"
    );
    assert!(
        low_cue && high_cue,
        "silverFall landing must emit silverFallLand audio cue"
    );
    assert!(
        high_behind > 0.0 && high_front > 0.0,
        "circular silverShockwave must hit enemies both behind ({high_behind}) and in front ({high_front})"
    );
    assert!(
        high_r > low_r + 25.0,
        "higher jump must produce larger shockwave radius (high={high_r:.1} vs low={low_r:.1})"
    );
    assert!(
        high_behind > low_behind,
        "higher jump must produce higher shockwave damage (high={high_behind} vs low={low_behind})"
    );
}

#[test]
fn silver_fall_shockwave_radius_scales_tightly_with_height_and_matches_aoe_hitbox() {
    let run_boundary = |height: f64, inside_dx: f64, outside_dx: f64| -> (f64, bool, bool) {
        let mut s = training_state(409);
        let px = s.player.x;
        // Enemy 0 inside expected radius, enemy 1 just outside expected radius
        spawn_dummy(&mut s, 1, px + inside_dx, 50.0, 500.0);
        spawn_dummy(&mut s, 2, px + outside_dx, 50.0, 500.0);

        s.player.on_ground = false;
        s.player.y = ARENA_GROUND_Y - height;
        s.player.vx = 0.0;
        s.player.vy = 0.0;

        let mut press_sf = Input::default();
        press_sf.set_skill("silverFall", true);
        let idle = Input::default();
        step(&mut s, &press_sf, Some(DT));
        let mut wave_radius = 0.0f64;
        for _ in 0..45 {
            step(&mut s, &idle, Some(DT));
            if let Some(eff) = s.effects.iter().find(|e| e.kind == "silverShockwave") {
                wave_radius = wave_radius.max(eff.radius);
            }
        }
        (
            wave_radius,
            s.enemies[0].hp < 500.0,
            s.enemies[1].hp < 500.0,
        )
    };

    // Low hop (~24px): compact shockwave (< 95px), hits +72px, misses +98px
    let (low_r, low_hit_in, low_hit_out) = run_boundary(24.0, 72.0, 98.0);
    assert!(
        (76.0..95.0).contains(&low_r),
        "low-hop silverShockwave radius must stay compact (got {low_r:.1})"
    );
    assert!(low_hit_in, "low-hop shockwave must hit enemy inside radius");
    assert!(
        !low_hit_out,
        "low-hop shockwave must not hit enemy outside radius (r={low_r:.1})"
    );

    // High jump (~130px): wider shockwave (~128..145px), hits +120px, misses +148px
    let (high_r, high_hit_in, high_hit_out) = run_boundary(130.0, 120.0, 148.0);
    assert!(
        (125.0..=145.0).contains(&high_r),
        "high-jump silverShockwave radius must scale proportionally without becoming oversized (got {high_r:.1})"
    );
    assert!(
        high_hit_in,
        "high-jump shockwave must hit enemy inside radius"
    );
    assert!(
        !high_hit_out,
        "high-jump shockwave must not hit enemy outside radius (r={high_r:.1})"
    );
}
