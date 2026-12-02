//! Integration tests for Slayer skill `裂波斩` (`waveWheelSlasher`).
//!
//! Seams under test:
//! - `core_rs::TABLES` + `core_rs::step_state`: skill metadata, MP/cooldown, grab + invincibility +
//!   multi-hit AoE rotating wave wheel + finisher air launch, and grab-immune/whiff fallback.

use core_rs::combat::damage_player;
use core_rs::enemy::create_enemy;
use core_rs::{create_state, step, CreateStateOptions, Input, ARENA_GROUND_Y, TABLES};

fn setup_arena() -> core_rs::State {
    let mut st = create_state(&CreateStateOptions {
        stage: Some("sunderlandpoison"),
        ..Default::default()
    });
    st.enemies.clear();
    st.props.clear();
    st.player.x = 320.0;
    st.player.y = ARENA_GROUND_Y;
    st.player.z = 0.0;
    st.player.facing = 1;
    st.player.on_ground = true;
    st.player.mp = st.player.max_mp;
    st.player.hp = st.player.max_hp;
    st
}

#[test]
fn wave_wheel_slasher_registered_and_consumes_mp_and_cooldown() {
    let spec = TABLES
        .skills
        .get("waveWheelSlasher")
        .expect("waveWheelSlasher must exist in TABLES.skills");
    assert_eq!(spec.name, "裂波斩");
    assert!(TABLES.skill_order.iter().any(|s| s == "waveWheelSlasher"));
    assert!(TABLES
        .castable_skills
        .iter()
        .any(|s| s == "waveWheelSlasher"));
    assert!(TABLES.skill_hit_stop.contains_key("waveWheelSlasher"));

    let mut st = setup_arena();
    let mp_before = st.player.mp;
    let mut input = Input::default();
    input.set_skill("waveWheelSlasher", true);
    step(&mut st, &input, Some(1.0 / 60.0));

    assert_eq!(st.player.skill_id.as_deref(), Some("waveWheelSlasher"));
    assert!(
        (mp_before - st.player.mp - spec.mp).abs() < 0.01,
        "casting waveWheelSlasher must consume its MP cost"
    );
    let cd = st
        .player
        .skill_cooldowns
        .get("waveWheelSlasher")
        .copied()
        .unwrap_or(0.0);
    assert!(
        cd > spec.cooldown - 0.1,
        "casting waveWheelSlasher must start its independent cooldown, got {cd}"
    );
}

#[test]
fn wave_wheel_slasher_grabs_grants_invincibility_and_launches_aoe() {
    let mut st = setup_arena();
    // Primary grabbable target directly in front
    let mut primary = create_enemy(&mut st, "grunt", 375.0, 0.0, None, None);
    primary.max_hp = 500.0;
    primary.hp = 500.0;
    primary.super_armor = false;
    let primary_id = primary.id;
    st.enemies.push(primary);

    // Nearby bystander inside wave wheel AoE radius (but outside forward grab slash)
    let mut bystander = create_enemy(&mut st, "grunt", 265.0, 10.0, None, None);
    bystander.max_hp = 500.0;
    bystander.hp = 500.0;
    bystander.super_armor = false;
    let bystander_id = bystander.id;
    st.enemies.push(bystander);

    // Cast waveWheelSlasher
    let mut cast_input = Input::default();
    cast_input.set_skill("waveWheelSlasher", true);
    step(&mut st, &cast_input, Some(1.0 / 60.0));

    let idle = Input::default();
    let mut saw_grab_invuln = false;
    let mut blocked_enemy_attack_during_grab = false;
    let mut bystander_hit_count = 0usize;
    let mut last_bystander_hp = 500.0;
    let mut saw_finisher_launch = false;

    for _ in 0..80 {
        step(&mut st, &idle, Some(1.0 / 60.0));

        if st.player.wave_wheel_phase == 1 {
            assert!(
                st.player.invuln > 0.0 && st.player.solid_invuln > 0.0,
                "player must be invincible during wave wheel grab-spin-launch"
            );
            saw_grab_invuln = true;
            assert_eq!(st.player.wave_wheel_grabbed_id, Some(primary_id));

            // Attempt to hit the player during grab invincibility -> must be ignored!
            let hp_before = st.player.hp;
            let dmg = damage_player(&mut st, 25.0, 420.0);
            assert_eq!(
                dmg, 0,
                "damage_player must be blocked during grab invincibility"
            );
            assert_eq!(st.player.hp, hp_before);
            assert_eq!(st.player.hurt_timer, 0.0);
            blocked_enemy_attack_during_grab = true;
        }

        if let Some(b) = st.enemies.iter().find(|e| e.id == bystander_id) {
            if b.hp < last_bystander_hp - 0.1 {
                bystander_hit_count += 1;
                last_bystander_hp = b.hp;
            }
            if !b.on_ground && b.vy < -150.0 {
                saw_finisher_launch = true;
            }
        }
    }

    assert!(saw_grab_invuln, "must enter grab phase with invincibility");
    assert!(
        blocked_enemy_attack_during_grab,
        "must block monster damage & hit interruption while invincible"
    );
    assert!(
        bystander_hit_count >= 3,
        "rotating wave wheel must deal multi-hit AoE (>=3 hits) to nearby enemies, got {bystander_hit_count}"
    );
    assert!(
        saw_finisher_launch,
        "wave wheel finisher must launch nearby enemies into the air"
    );
    // Skill must cleanly conclude without softlocking
    assert_eq!(st.player.skill_id, None);
    assert_eq!(st.player.wave_wheel_phase, 0);
    assert_eq!(st.player.wave_wheel_grabbed_id, None);
}

#[test]
fn wave_wheel_slasher_grab_immune_target_resolves_forward_slash_without_invuln() {
    let mut st = setup_arena();
    let mut armored = create_enemy(&mut st, "grunt", 375.0, 0.0, None, None);
    armored.max_hp = 500.0;
    armored.hp = 500.0;
    // Active super-armor windup prevents step_enemies from clearing super_armor
    armored.attack_timer = 0.6;
    armored.attack_kind = "slam".to_string();
    armored.super_armor = true;
    let armored_id = armored.id;
    st.enemies.push(armored);

    let mut cast_input = Input::default();
    cast_input.set_skill("waveWheelSlasher", true);
    step(&mut st, &cast_input, Some(1.0 / 60.0));

    let idle = Input::default();
    for _ in 0..35 {
        step(&mut st, &idle, Some(1.0 / 60.0));
        assert_eq!(
            st.player.wave_wheel_phase, 0,
            "super-armor/grab-immune enemy must not trigger grab phase"
        );
        assert_eq!(
            st.player.invuln, 0.0,
            "grab-immune fallback must not grant grab invincibility"
        );
    }

    let enemy = st.enemies.iter().find(|e| e.id == armored_id).unwrap();
    assert!(
        enemy.hp < 500.0,
        "grab-immune enemy must still take the initial forward slash damage"
    );
    assert_eq!(
        st.player.skill_id, None,
        "skill must finish cleanly after initial forward slash without softlocking"
    );
}

#[test]
fn wave_wheel_slasher_whiff_finishes_cleanly_without_invuln() {
    let mut st = setup_arena();
    let mut cast_input = Input::default();
    cast_input.set_skill("waveWheelSlasher", true);
    step(&mut st, &cast_input, Some(1.0 / 60.0));

    let idle = Input::default();
    for _ in 0..35 {
        step(&mut st, &idle, Some(1.0 / 60.0));
        assert_eq!(st.player.wave_wheel_phase, 0);
        assert_eq!(st.player.invuln, 0.0);
    }
    assert_eq!(st.player.skill_id, None);
}
