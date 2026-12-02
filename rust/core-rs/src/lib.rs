//! Deterministic 2D action dungeon crawler simulation core (`src/core.js`).

pub mod combat;
pub mod constants;
pub mod dungeon;
pub mod enemy;
pub mod player;
pub mod pvf_truth;
pub mod tables;
pub mod town;
pub mod training;
pub mod types;

pub use constants::*;
pub use dungeon::{
    begin_room, current_cell, current_spec, door_at, door_neighbour, door_x, dungeon_for,
    enter_cell, exit_mode, gate_art_rect, go_to_cell, room_left, room_right, room_width,
    route_step, ExitMode, MINIMAP_DIRS,
};
pub use tables::TABLES;
pub use types::*;

use combat::{
    advance_player_level, award_clear_experience, rating_of, update_breakables, update_deaths,
    update_field_ticks, update_pickups, update_shots, update_target,
};
use enemy::{resolve_room, update_enemies, update_waves};
use player::update_player;

pub fn next_random(state: &mut State) -> f64 {
    state.rng_state = state.rng_state.wrapping_add(0x6d2b_79f5);
    let mut t = state.rng_state;
    t = (t ^ (t >> 15)).wrapping_mul(t | 1);
    t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
    f64::from(t ^ (t >> 14)) / 4_294_967_296.0
}

pub fn hash32(a: u32, b: u32) -> u32 {
    let mut h = a ^ b.wrapping_mul(0x9e37_79b1);
    h = (h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    h ^ (h >> 16)
}

pub fn push_log(state: &mut State, text: &str, tone: &str) {
    state.log.push(LogEntry {
        text: text.to_string(),
        tone: tone.to_string(),
    });
    while state.log.len() > LOG_LINES {
        state.log.remove(0);
    }
}

pub fn push_sound(state: &mut State, kind: &str, x: f64, z: f64) {
    if state.sounds.len() >= 64 {
        state.sounds.remove(0);
    }
    state.sounds.push(SoundEvent {
        kind: kind.to_string(),
        x,
        z,
        t: state.time,
        enemy_type: None,
        attack_kind: None,
        skill_id: None,
        stage: None,
        native_object: None,
        enemy_id: None,
    });
}

pub fn push_enemy_sound(state: &mut State, kind: &str, enemy_type: &str, id: u32, x: f64, z: f64) {
    if state.sounds.len() >= 64 {
        state.sounds.remove(0);
    }
    state.sounds.push(SoundEvent {
        kind: kind.to_string(),
        x,
        z,
        t: state.time,
        enemy_type: Some(enemy_type.to_string()),
        attack_kind: None,
        skill_id: None,
        stage: None,
        native_object: None,
        enemy_id: Some(id),
    });
}

pub fn push_enemy_attack_sound(
    state: &mut State,
    enemy_type: &str,
    attack_kind: &str,
    id: u32,
    x: f64,
    z: f64,
) {
    if state.sounds.len() >= 64 {
        state.sounds.remove(0);
    }
    state.sounds.push(SoundEvent {
        kind: "enemyAttack".to_string(),
        x,
        z,
        t: state.time,
        enemy_type: Some(enemy_type.to_string()),
        attack_kind: Some(attack_kind.to_string()),
        skill_id: None,
        stage: None,
        native_object: None,
        enemy_id: Some(id),
    });
}

pub fn push_skill_sound(state: &mut State, skill_id: &str, x: f64, z: f64) {
    if state.sounds.len() >= 64 {
        state.sounds.remove(0);
    }
    state.sounds.push(SoundEvent {
        kind: "playerSkill".to_string(),
        x,
        z,
        t: state.time,
        enemy_type: None,
        attack_kind: None,
        skill_id: Some(skill_id.to_string()),
        stage: None,
        native_object: None,
        enemy_id: None,
    });
}

pub fn push_attack_sound(state: &mut State, stage: usize, x: f64, z: f64) {
    if state.sounds.len() >= 64 {
        state.sounds.remove(0);
    }
    state.sounds.push(SoundEvent {
        kind: "playerAttack".to_string(),
        x,
        z,
        t: state.time,
        enemy_type: None,
        attack_kind: None,
        skill_id: None,
        stage: Some(stage),
        native_object: None,
        enemy_id: None,
    });
}

pub fn push_projectile_sound(
    state: &mut State,
    kind: &str,
    native_object: Option<u32>,
    x: f64,
    z: f64,
) {
    if state.sounds.len() >= 64 {
        state.sounds.remove(0);
    }
    state.sounds.push(SoundEvent {
        kind: kind.to_string(),
        x,
        z,
        t: state.time,
        enemy_type: None,
        attack_kind: None,
        skill_id: None,
        stage: None,
        native_object,
        enemy_id: None,
    });
}

pub fn drain_sounds(state: &mut State) -> Vec<SoundEvent> {
    std::mem::take(&mut state.sounds)
}

pub fn push_run_event(state: &mut State, event: RunEvent) {
    state.run_events.push(event);
}

pub fn drain_run_events(state: &mut State) -> Vec<RunEvent> {
    std::mem::take(&mut state.run_events)
}

/// Symmetrically project effective equipment stats onto `player`.
///
/// Uses `PROG_MAX_HP_PER_LEVEL` / `PROG_MAX_MP_PER_LEVEL` (matching `advance_player_level`),
/// so equipping, unequipping, level-ups, and 0-durability breaks all agree on exact caps.
pub fn apply_equipment_loadout(player: &mut Player, loadout: &EquipmentLoadout<'_>) {
    player.equip_attack_bonus =
        f64::from(loadout.phys_atk) * 0.25 + f64::from(loadout.mag_atk) * 0.12;
    player.equip_defense = f64::from(loadout.phys_def);
    player.equip_speed_mult = f64::from(loadout.atk_speed_mult);
    player.weapon_kind = loadout.weapon_kind.to_string();

    let extra_levels = f64::from(player.level.saturating_sub(1));
    player.max_hp =
        PLAYER_MAX_HP + extra_levels * PROG_MAX_HP_PER_LEVEL + f64::from(loadout.bonus_hp);
    player.max_mp =
        PLAYER_MAX_MP + extra_levels * PROG_MAX_MP_PER_LEVEL + f64::from(loadout.bonus_mp);
    if !player.dead {
        player.hp = player.hp.min(player.max_hp).max(1.0);
    } else {
        player.hp = player.hp.min(player.max_hp);
    }
    player.mp = player.mp.min(player.max_mp).max(0.0);
}

pub fn create_player(x: f64) -> Player {
    let mut skill_cooldowns = indexmap::IndexMap::new();
    let mut skill_ranks = indexmap::IndexMap::new();
    for id in &TABLES.castable_skills {
        skill_cooldowns.insert(id.clone(), 0.0);
        skill_ranks.insert(id.clone(), 1);
    }
    Player {
        x,
        y: ARENA_GROUND_Y,
        z: 0.0,
        vx: 0.0,
        vy: 0.0,
        vz: 0.0,
        width: PLAYER_WIDTH,
        walk_width: PLAYER_WALK_WIDTH,
        walk_depth: PLAYER_WALK_DEPTH,
        height: PLAYER_HEIGHT,
        facing: 1,
        heading: std::f64::consts::FRAC_PI_2,
        on_ground: true,
        hp: PLAYER_MAX_HP,
        max_hp: PLAYER_MAX_HP,
        mp: PLAYER_MAX_MP,
        max_mp: PLAYER_MAX_MP,
        level: 1,
        xp: 0,
        xp_to_next: PROG_BASE_XP_TO_NEXT,
        attack_bonus: 0.0,
        equip_attack_bonus: 0.0,
        equip_defense: 0.0,
        equip_speed_mult: 1.0,
        weapon_kind: "katana".to_string(),
        mp_regen: PLAYER_MP_REGEN_PER_SECOND,
        skill_power: 1.0,
        attack_speed: PLAYER_ATTACK_SPEED,
        attack_timer: 0.0,
        attack_duration: PLAYER_ATTACK_DURATION,
        swing_direction: SwingDirection::default(),
        attack_cycle: PLAYER_ATTACK_DURATION + PLAYER_ATTACK_COOLDOWN,
        attack_cooldown: 0.0,
        step_timer: 0.0,
        attack_hit_done: false,
        combo_index: 0,
        combo_timer: 0.0,
        attack_buffer: 0.0,
        jump_buffer: 0.0,
        triple_slash_stage: 0,
        triple_slash_window: 0.0,
        triple_slash_cmd_dir: 0,
        triple_slash_cmd_timer: 0.0,
        wave_wheel_phase: 0,
        wave_wheel_grabbed_id: None,
        wave_wheel_elapsed: 0.0,
        wave_wheel_hits_done: 0,
        cross_slash_stage: 0,
        cross_slash_key_released: false,
        cross_slash_followup_queued: false,
        silver_fall_cast_height: 0.0,
        silver_fall_landed: false,
        dashing: false,
        dash_tap_dir: 0,
        dash_tap_timer: 0.0,
        prev_left: false,
        prev_right: false,
        skill_id: None,
        skill_timer: 0.0,
        skill_hit_done: false,
        skill_hits_done: 0,
        cast_origin_x: None,
        field_spawned: false,
        leap_done: false,
        channel_released_at: None,
        channel_tick_at: 0.0,
        air_hit_timer: 0.0,
        buffs: indexmap::IndexMap::new(),
        hellbenter_tier: 0,
        hellbenter_charge: 0,
        stance_drain_timer: 0.0,
        buff_icon_timer: 0.0,
        buff_icon_id: None,
        skill_cooldowns,
        consumable_cooldowns: [0.0; 6],
        skill_ranks,
        invuln: 0.0,
        solid_invuln: 0.0,
        hurt_timer: 0.0,
        freeze_timer: 0.0,
        stun_timer: 0.0,
        curse_timer: 0.0,
        poison_timer: 0.0,
        poison_tick_timer: 0.0,
        poison_swamp_check_timer: 0.0,
        poison_swamp_attempts: 0,
        grabbed_timer: 0.0,
        grabber_id: None,
        grab_tick_timer: 0.0,
        dead: false,
        name: None,
    }
}

pub fn create_state(options: &CreateStateOptions<'_>) -> State {
    let seed = options.seed.unwrap_or(DEFAULT_SEED);
    let stage_id = options
        .stage
        .filter(|s| TABLES.stages.contains_key(*s))
        .unwrap_or(DEFAULT_STAGE)
        .to_string();
    // INFALLIBLE: stage_id was just verified to exist in TABLES.stages (or DEFAULT_STAGE)
    let stage = TABLES
        .stages
        .get(&stage_id)
        .expect("INFALLIBLE: resolved stage exists");
    let dungeon = dungeon_for(stage, seed);
    let mut cell = dungeon.as_ref().map(|d| d.entry).unwrap_or(0);
    if let (Some(ref d), Some(c)) = (&dungeon, options.cell) {
        if !d.cells.is_empty() {
            cell = c.min(d.cells.len() - 1);
        }
    }
    let mut player = create_player(options.start_x.unwrap_or(110.0));
    let mut reference_profile = None;
    if options.reference_profile {
        if let Some((lvl, xp, next_xp, cbase, crat, cchan)) = match stage_id.as_str() {
            "mirkwood" => Some((3, 1776, 2098, 1760, 528, 88)),
            "mirkwooddeep" => Some((6, 1103, 7726, 4680, 1404, 234)),
            "sunderland" => Some((9, 2400, 12800, 6200, 1860, 310)),
            "sunderlandpoison" => Some((11, 3200, 18500, 7400, 2220, 370)),
            _ => None,
        } {
            player.name = Some("阿努纳奇".to_string());
            player.skill_ranks.clear();
            match stage_id.as_str() {
                "mirkwood" => {
                    player.skill_ranks.insert("ghostSlash".to_string(), 2);
                    player.skill_ranks.insert("upSlash".to_string(), 1);
                }
                "mirkwooddeep" => {
                    player.skill_ranks.insert("ghostSlash".to_string(), 3);
                    player.skill_ranks.insert("upSlash".to_string(), 1);
                    player.skill_ranks.insert("normalWave".to_string(), 1);
                }
                "sunderland" | "sunderlandpoison" => {
                    player.skill_ranks.insert("upSlash".to_string(), 3);
                    player.skill_ranks.insert("ghostSlash".to_string(), 2);
                    player.skill_ranks.insert("normalWave".to_string(), 1);
                    player.skill_ranks.insert("backstep".to_string(), 1);
                    player.skill_ranks.insert("tripleSlash".to_string(), 2);
                    player.skill_ranks.insert("kazan".to_string(), 1);
                }
                _ => {}
            }
            while player.level < lvl {
                advance_player_level(&mut player, &stage_id, false);
            }
            player.xp = xp;
            player.xp_to_next = next_xp;
            player.hp = player.max_hp;
            player.mp = player.max_mp;
            reference_profile = Some(ReferenceProfile {
                level: lvl,
                xp,
                clear_base: cbase,
                clear_rating: crat,
                clear_channel: cchan,
            });
        }
    }

    let mut state = fresh_state(seed, stage_id, options.difficulty, player);
    state.dungeon = dungeon;
    state.cell = cell;
    state.reference_profile = reference_profile;
    begin_room(&mut state, None);
    state.transition = TRANSITION_DUR;
    state
}

fn fresh_state(seed: u32, stage_id: String, difficulty: StageDifficulty, player: Player) -> State {
    State {
        seed,
        stage_id,
        difficulty,
        rng_state: seed,
        time: 0.0,
        hit_stop: 0.0,
        skill_buffer: None,
        dungeon: None,
        cell: 0,
        entry_door: None,
        room: None,
        band_back_y: BAND_DEFAULT_BACK_Y,
        band_visual_back_y: None,
        camera_x: 0.0,
        camera_y: 0.0,
        shake_amp: 0.0,
        shake_timer: 0.0,
        shake_duration: 0.0,
        target: None,
        player,
        enemies: Vec::new(),
        props: Vec::new(),
        projectiles: Vec::new(),
        pickups: Vec::new(),
        effects: Vec::new(),
        sounds: Vec::new(),
        run_events: Vec::new(),
        fields: Vec::new(),
        shots: Vec::new(),
        next_enemy_id: 1,
        next_projectile_id: 1,
        stats: Stats {
            last_landed_swing: -1,
            last_hit_at: -99.0,
            ..Default::default()
        },
        log: Vec::new(),
        swing_seq: 0,
        boss_engaged: None,
        intro_t: None,
        title_t: 0.0,
        finished_at: None,
        result_rating: None,
        transition: TRANSITION_DUR,
        door_dwell_dir: None,
        door_dwell_timer: 0.0,
        victory: false,
        post_clear: false,
        post_clear_camp_pos: None,
        victory_delay: None,
        defeat: false,
        xp_gauge_flash_until: 0.0,
        reference_profile: None,
        clear_experience: false,
    }
}

/// Trigger a purely visual camera screen-shake impulse without modifying
/// logical world coordinates (`camera_x`/`camera_y`) or gameplay RNG.
/// Stronger impulses override weaker ones; weaker impulses never downgrade an
/// active stronger shake.
pub fn trigger_screen_shake(state: &mut State, amplitude: f64, duration: f64) {
    if amplitude <= 0.0 || duration <= 0.0 {
        return;
    }
    let current = if state.shake_timer > 0.0 && state.shake_duration > 0.0 {
        state.shake_amp * (state.shake_timer / state.shake_duration).clamp(0.0, 1.0)
    } else {
        0.0
    };
    if amplitude >= current {
        state.shake_amp = amplitude;
        state.shake_timer = duration;
        state.shake_duration = duration;
    }
}

fn decay_screen_shake(state: &mut State, dt: f64) {
    if state.shake_timer > 0.0 {
        state.shake_timer = (state.shake_timer - dt).max(0.0);
        if state.shake_timer <= 1e-6 {
            state.shake_timer = 0.0;
            state.shake_amp = 0.0;
            state.shake_duration = 0.0;
        }
    }
}

pub fn begin_intro(state: &mut State) {
    state.intro_t = Some(0.0);
    state.title_t = 0.0;
}

pub fn update_camera(state: &mut State) {
    let win = window_width();
    let room = room_width(state);
    state.camera_y = 0.0;
    if room <= win {
        state.camera_x = (room - win) / 2.0;
        return;
    }
    let half = (VIEW_WIDTH * CAMERA_DEADZONE_SHARE) / 2.0 / CAMERA_ZOOM;
    let centre = state.camera_x + win / 2.0;
    let offset = state.player.x - centre;
    if offset > half {
        state.camera_x = state.player.x - half - win / 2.0;
    } else if offset < -half {
        state.camera_x = state.player.x + half - win / 2.0;
    }
    state.camera_x = state.camera_x.clamp(0.0, room - win);
}

pub fn step(state: &mut State, input: &Input, dt_override: Option<f64>) {
    let dt = dt_override.filter(|&d| d > 0.0).unwrap_or(DT);
    let mut input = *input;

    if let Some(ref mut intro_t) = state.intro_t {
        *intro_t += dt;
        if *intro_t >= intro_length() {
            state.intro_t = None;
            state.transition = TRANSITION_DUR;
            state.title_t = INTRO_TITLE;
        }
        return;
    }

    if state.hit_stop > 0.0 {
        if !state.player.dead {
            if input.attack {
                state.player.attack_buffer = PLAYER_ATTACK_BUFFER;
            }
            if input.jump {
                state.player.jump_buffer = PLAYER_JUMP_BUFFER;
            }
            // Buffer horizontal tap-1 edges during hit_stop so double-tap dash never drops
            let hs_left = input
                .tap_left
                .max(u8::from(input.left && !state.player.prev_left));
            let hs_right = input
                .tap_right
                .max(u8::from(input.right && !state.player.prev_right));
            state.player.prev_left = input.left;
            state.player.prev_right = input.right;
            if hs_right > 0 && hs_left == 0 {
                state.player.dash_tap_dir = 1;
                state.player.dash_tap_timer = 0.28;
            } else if hs_left > 0 && hs_right == 0 {
                state.player.dash_tap_dir = -1;
                state.player.dash_tap_timer = 0.28;
            }
            for sid in &TABLES.skill_order {
                if input.skill_pressed(sid) {
                    state.skill_buffer = Some(SkillBuffer {
                        id: sid.clone(),
                        ttl: SKILL_BUFFER_TTL,
                    });
                }
            }
            if state.player.triple_slash_stage > 0
                && state.player.triple_slash_stage < 3
                && input.command_z
            {
                state.skill_buffer = Some(SkillBuffer {
                    id: "tripleSlash".to_string(),
                    ttl: SKILL_BUFFER_TTL,
                });
            }
            if input.skill_pressed("hellbenter") {
                state.skill_buffer = Some(SkillBuffer {
                    id: "hellbenter".to_string(),
                    ttl: SKILL_BUFFER_TTL,
                });
            }
            if let Some(ref mut sb) = state.skill_buffer {
                sb.ttl -= dt;
                if sb.ttl <= 0.0 {
                    state.skill_buffer = None;
                }
            }
        }
        state.time += dt;
        decay_screen_shake(state, dt);
        state.hit_stop -= dt;
        if state.hit_stop < 1e-6 {
            state.hit_stop = 0.0;
        }
        update_target(state, dt);
        return;
    }

    if let Some(ref mut sb) = state.skill_buffer {
        if sb.ttl <= 0.0 {
            state.skill_buffer = None;
        } else {
            if !input.skill_pressed(&sb.id) {
                input.set_skill(&sb.id, true);
            }
            sb.ttl -= dt;
        }
    }

    state.time += dt;
    decay_screen_shake(state, dt);
    if state.title_t > 0.0 {
        state.title_t = (state.title_t - dt).max(0.0);
    }
    if let Some(ref mut vd) = state.victory_delay {
        *vd -= dt;
        if *vd <= 0.0 {
            state.victory_delay = None;
            state.victory = true;
            state.projectiles.clear();
        }
    }
    if state.finished_at.is_none() && (state.victory || state.defeat) {
        state.finished_at = Some(state.time);
        state.result_rating = Some(rating_of(state));
        if state.victory && !state.defeat {
            award_clear_experience(state);
            push_sound(state, "resultRank", state.player.x, state.player.z);
        }
    }

    for ef in &mut state.effects {
        ef.life -= dt;
        if ef.kind == "bomb_piece" {
            ef.x += ef.vx * dt;
            ef.y += ef.vy * dt;
        } else if ef.kind == "pillar_debris" || ef.kind == "stone_debris" {
            let g = ef.gravity;
            if ef.kind == "stone_debris" && ef.y >= ARENA_GROUND_Y {
                ef.y = ARENA_GROUND_Y;
                ef.vx = 0.0;
                ef.vy = 0.0;
            } else {
                ef.x += ef.vx * dt;
                ef.y += ef.vy * dt + 0.5 * g * dt * dt;
                ef.vy += g * dt;
                if ef.kind == "stone_debris" && ef.y >= ARENA_GROUND_Y {
                    ef.y = ARENA_GROUND_Y;
                    ef.vx = 0.0;
                    ef.vy = 0.0;
                }
            }
        }
    }
    state.effects.retain(|ef| {
        if ef.kind == "pillar_debris" && ef.y >= ARENA_GROUND_Y {
            return false;
        }
        ef.life > 0.0
    });

    let mut fields = std::mem::take(&mut state.fields);
    for f in &mut fields {
        f.clock += dt;
    }
    let mut fields_for_ticks = fields.clone();
    fields.retain(|f| f.clock < f.life);
    state.fields = fields;

    if state.transition > 0.0 {
        state.transition = (state.transition - dt).max(0.0);
    }
    update_deaths(state, dt);

    if state.defeat || (state.victory && !state.post_clear) {
        update_target(state, dt);
        return;
    }

    let mut prev_pos = [state.player.x, state.player.y, state.player.z];
    let could_steer = update_player(state, &input, dt, &mut prev_pos);
    update_field_ticks(state, &mut fields_for_ticks);
    // Sync tick_at / ticks back to surviving fields
    for (idx, f) in state.fields.iter_mut().enumerate() {
        if let Some(tf) = fields_for_ticks.get(idx) {
            if tf.skill_id == f.skill_id && (tf.x - f.x).abs() < 1e-6 {
                f.tick_at = tf.tick_at;
                f.ticks = tf.ticks;
            }
        }
    }
    update_shots(state, dt);
    if !state.post_clear {
        update_enemies(state, dt, Some(prev_pos));
        update_waves(state);
        combat::update_bunkers(state, dt);
    }
    update_target(state, dt);
    update_breakables(state, dt);
    update_pickups(state, dt);
    if !state.post_clear && !state.defeat {
        resolve_room(state, &input, could_steer, dt);
    }
    update_camera(state);
    if state.finished_at.is_none() && (state.victory || state.defeat) {
        state.finished_at = Some(state.time);
        state.result_rating = Some(rating_of(state));
    }
}

pub fn resume_after_clear(state: &mut State) -> bool {
    if !state.victory || state.defeat {
        return false;
    }
    state.post_clear = true;
    if state.post_clear_camp_pos.is_none() {
        let rw = room_width(state);
        let max_z = band_depth(state.band_back_y);
        let camp_x = (state.player.x - 78.0).clamp(110.0, (rw - 180.0).max(110.0));
        let camp_z = state.player.z.clamp(22.0, (max_z - 18.0).max(22.0));
        state.post_clear_camp_pos = Some((camp_x, camp_z));
    }
    true
}

pub fn run_frames<F: FnMut(usize, &State) -> Input>(
    state: &mut State,
    frames: usize,
    mut input_for_frame: F,
) {
    for frame in 0..frames {
        let input = input_for_frame(frame, state);
        step(state, &input, None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_state_and_step() {
        let mut s = create_state(&CreateStateOptions::default());
        assert_eq!(s.stage_id, "mirkwood");
        assert!(!s.enemies.is_empty());
        let x0 = s.player.x;
        let inp = Input {
            right: true,
            ..Default::default()
        };
        run_frames(&mut s, 30, |_, _| inp);
        assert!(s.player.x > x0);
    }

    #[test]
    fn test_combo_and_jump() {
        let mut s = create_state(&CreateStateOptions::default());
        step(
            &mut s,
            &Input {
                jump: true,
                ..Default::default()
            },
            None,
        );
        assert!(!s.player.on_ground);
        assert!(s.player.vy < 0.0);
        run_frames(&mut s, 60, |_, _| Input::default());
        assert!(s.player.on_ground);

        step(
            &mut s,
            &Input {
                attack: true,
                ..Default::default()
            },
            None,
        );
        assert!(s.player.attack_timer > 0.0);
        assert_eq!(s.player.combo_index, 0);
    }

    #[test]
    fn test_mirkwooddeep_dungeon_layout() {
        let s = create_state(&CreateStateOptions {
            stage: Some("mirkwooddeep"),
            ..Default::default()
        });
        let dun = s.dungeon.as_ref().expect("dungeon");
        assert_eq!(dun.cols, 5);
        assert_eq!(dun.rows, 4);
        assert_eq!(dun.cells.len(), 18);
    }

    #[test]
    fn test_reference_profile_skill_ranks() {
        let mirk = create_state(&CreateStateOptions {
            stage: Some("mirkwood"),
            reference_profile: true,
            ..Default::default()
        });
        assert_eq!(mirk.player.skill_ranks.get("ghostSlash").copied(), Some(2));
        assert_eq!(mirk.player.skill_ranks.get("upSlash").copied(), Some(1));

        let deep = create_state(&CreateStateOptions {
            stage: Some("mirkwooddeep"),
            reference_profile: true,
            ..Default::default()
        });
        assert_eq!(deep.player.skill_ranks.get("ghostSlash").copied(), Some(3));
        assert_eq!(deep.player.skill_ranks.get("upSlash").copied(), Some(1));
        assert_eq!(deep.player.skill_ranks.get("normalWave").copied(), Some(1));

        let standard = create_state(&CreateStateOptions::default());
        assert_eq!(
            standard.player.skill_ranks.get("ghostSlash").copied(),
            Some(1)
        );
        assert_eq!(standard.player.skill_ranks.get("upSlash").copied(), Some(1));
    }

    #[test]
    fn test_sound_events_level_up() {
        let mut s = create_state(&CreateStateOptions::default());
        let _ = drain_sounds(&mut s);
        let needed = s.player.xp_to_next;
        assert_eq!(combat::grant_xp(&mut s, needed - 1), 0);
        assert!(drain_sounds(&mut s).iter().all(|e| e.kind != "levelUp"));

        assert_eq!(combat::grant_xp(&mut s, 1), 1);
        let sounds = drain_sounds(&mut s);
        assert_eq!(
            sounds.iter().filter(|e| e.kind == "levelUp").count(),
            1,
            "leveling up should emit exactly one levelUp sound"
        );
    }

    #[test]
    fn test_sound_events_gate_open_on_room_clear() {
        let mut s = create_state(&CreateStateOptions::default());
        let _ = drain_sounds(&mut s);
        // Clear all enemies & pending waves in the entry (non-boss) room
        s.enemies.clear();
        if let Some(ref mut rm) = s.room {
            rm.pending_wave.clear();
            rm.pending_waves.clear();
        }
        step(&mut s, &Input::default(), None);
        let sounds = drain_sounds(&mut s);
        assert_eq!(
            sounds.iter().filter(|e| e.kind == "gateOpen").count(),
            1,
            "clearing a non-boss room should emit gateOpen once"
        );
        // Subsequent ticks should not re-emit gateOpen
        step(&mut s, &Input::default(), None);
        assert!(drain_sounds(&mut s).iter().all(|e| e.kind != "gateOpen"));
    }

    #[test]
    fn test_apply_equipment_loadout_is_symmetric_and_uses_prog_constants() {
        let mut s = create_state(&CreateStateOptions {
            stage: Some("mirkwood"),
            reference_profile: true,
            ..Default::default()
        });
        // Level 3: base max_hp = PLAYER_MAX_HP + 2*12, base max_mp = PLAYER_MAX_MP + 2*5
        let base_hp = PLAYER_MAX_HP + 2.0 * PROG_MAX_HP_PER_LEVEL;
        let base_mp = PLAYER_MAX_MP + 2.0 * PROG_MAX_MP_PER_LEVEL;
        assert!((s.player.max_hp - base_hp).abs() < 1e-6);
        assert!((s.player.max_mp - base_mp).abs() < 1e-6);

        let equipped = EquipmentLoadout {
            phys_atk: 20,
            mag_atk: 10,
            phys_def: 15,
            atk_speed_mult: 0.90,
            bonus_hp: 40,
            bonus_mp: 25,
            weapon_kind: "greatsword",
        };
        apply_equipment_loadout(&mut s.player, &equipped);
        assert!((s.player.max_hp - (base_hp + 40.0)).abs() < 1e-6);
        assert!((s.player.max_mp - (base_mp + 25.0)).abs() < 1e-6);
        assert_eq!(s.player.weapon_kind, "greatsword");

        // Fill HP/MP to boosted caps, then unequip -> caps shrink symmetrically and clamp hp/mp
        s.player.hp = s.player.max_hp;
        s.player.mp = s.player.max_mp;
        let empty = EquipmentLoadout {
            phys_atk: 0,
            mag_atk: 0,
            phys_def: 0,
            atk_speed_mult: 1.0,
            bonus_hp: 0,
            bonus_mp: 0,
            weapon_kind: "katana",
        };
        apply_equipment_loadout(&mut s.player, &empty);
        assert!((s.player.max_hp - base_hp).abs() < 1e-6);
        assert!((s.player.max_mp - base_mp).abs() < 1e-6);
        assert!((s.player.hp - base_hp).abs() < 1e-6);
        assert!((s.player.mp - base_mp).abs() < 1e-6);
    }

    #[test]
    fn test_sound_events_result_rank_on_victory() {
        let mut s = create_state(&CreateStateOptions::default());
        let _ = drain_sounds(&mut s);
        s.victory_delay = Some(DT * 0.5);
        step(&mut s, &Input::default(), None);
        assert!(s.victory);
        let sounds = drain_sounds(&mut s);
        assert_eq!(
            sounds.iter().filter(|e| e.kind == "resultRank").count(),
            1,
            "transitioning to victory should emit resultRank once"
        );
        step(&mut s, &Input::default(), None);
        assert!(drain_sounds(&mut s).iter().all(|e| e.kind != "resultRank"));
    }

    #[test]
    fn test_consumable_heal_mp_cooldown_gating() {
        let mut s = create_state(&CreateStateOptions::default());
        s.player.hp = (s.player.max_hp - 60.0).max(1.0);
        s.player.mp = (s.player.max_mp - 50.0).max(0.0);
        let hp_before = s.player.hp;
        let mp_before = s.player.mp;

        assert!(combat::apply_consumable_effect(
            &mut s,
            0,
            "HP 药水",
            40.0,
            0.0
        ));
        assert!((s.player.hp - (hp_before + 40.0).min(s.player.max_hp)).abs() < 1e-6);
        assert!((s.player.consumable_cooldowns[0] - combat::CONSUMABLE_COOLDOWN_SEC).abs() < 1e-6);
        assert!(s
            .effects
            .iter()
            .any(|e| e.kind == "heal" && e.text.contains("HP")));
        assert!(s.log.iter().any(|l| l.text.contains("HP 药水")));

        // Cooldown gates immediate reuse on slot 0
        assert!(!combat::apply_consumable_effect(
            &mut s,
            0,
            "HP 药水",
            40.0,
            0.0
        ));

        // Slot 1 (MP potion) is independent and succeeds immediately
        assert!(combat::apply_consumable_effect(
            &mut s,
            1,
            "MP 药水",
            0.0,
            40.0
        ));
        assert!((s.player.mp - (mp_before + 40.0).min(s.player.max_mp)).abs() < 1e-6);
        assert!(s
            .effects
            .iter()
            .any(|e| e.kind == "heal" && e.text.contains("MP")));
        assert!(s.log.iter().any(|l| l.text.contains("MP 药水")));

        // Advance simulation past cooldown -> slot 0 becomes ready again
        run_frames(&mut s, 130, |_, _| Input::default());
        assert_eq!(s.player.consumable_cooldowns[0], 0.0);
        assert!(combat::apply_consumable_effect(
            &mut s,
            0,
            "HP 药水",
            40.0,
            0.0
        ));
    }

    #[test]
    fn test_resurrect_player_revives_in_place_with_invuln() {
        let mut s = create_state(&CreateStateOptions::default());
        assert!(!combat::resurrect_player(&mut s));

        let px = s.player.x;
        let pz = s.player.z;
        s.player.mp = 5.0;
        let max_hp = s.player.max_hp;
        combat::spend_player_hp(&mut s, max_hp + 50.0);
        step(&mut s, &Input::default(), None);
        assert!(s.defeat);
        assert!(s.player.dead);
        assert!(!combat::apply_consumable_effect(
            &mut s,
            0,
            "HP 药水",
            40.0,
            0.0
        ));

        assert!(combat::resurrect_player(&mut s));
        assert!(!s.defeat);
        assert!(!s.player.dead);
        assert!(s.finished_at.is_none());
        assert!((s.player.hp - s.player.max_hp).abs() < 1e-6);
        assert!((s.player.mp - s.player.max_mp).abs() < 1e-6);
        assert!(s.player.invuln >= combat::RESURRECT_INVULN_SEC - 1e-6);
        assert!((s.player.x - px).abs() < 1e-6);
        assert!((s.player.z - pz).abs() < 1e-6);
        assert!(s.log.iter().any(|l| l.text.contains("复活币")));
        assert!(s
            .effects
            .iter()
            .any(|e| e.kind == "heal" && e.text.contains("复活")));
    }

    #[test]
    fn test_stage_difficulty_scales_enemy_stats_monotonically() {
        let mut s_norm = create_state(&CreateStateOptions {
            stage: Some("mirkwood"),
            difficulty: StageDifficulty::Normal,
            ..Default::default()
        });
        let mut s_exp = create_state(&CreateStateOptions {
            stage: Some("mirkwood"),
            difficulty: StageDifficulty::Expert,
            ..Default::default()
        });
        let mut s_king = create_state(&CreateStateOptions {
            stage: Some("mirkwood"),
            difficulty: StageDifficulty::King,
            ..Default::default()
        });
        let e_norm = enemy::create_enemy(&mut s_norm, "boss", 400.0, 0.0, None, None);
        let e_exp = enemy::create_enemy(&mut s_exp, "boss", 400.0, 0.0, None, None);
        let e_king = enemy::create_enemy(&mut s_king, "boss", 400.0, 0.0, None, None);

        assert!(e_exp.max_hp > e_norm.max_hp);
        assert!(e_king.max_hp > e_exp.max_hp);
        assert!(e_exp.damage > e_norm.damage);
        assert!(e_king.damage > e_exp.damage);
        assert!(e_exp.evasion > e_norm.evasion);
        assert!(e_king.evasion > e_exp.evasion);
        assert!(e_exp.attack_cooldown_max < e_norm.attack_cooldown_max);
        assert!(e_king.attack_cooldown_max < e_exp.attack_cooldown_max);
        assert!(e_king.xp > e_exp.xp && e_exp.xp > e_norm.xp);
    }

    #[test]
    fn test_sunderland_11_room_pvf_layout_champion_gating_and_kinol_lightning() {
        let s_norm = create_state(&CreateStateOptions {
            stage: Some("sunderland"),
            difficulty: StageDifficulty::Normal,
            cell: Some(6),
            ..Default::default()
        });
        let dun = s_norm.dungeon.as_ref().expect("sunderland dungeon");
        assert_eq!(dun.cols, 5);
        assert_eq!(dun.rows, 3);
        assert_eq!(
            dun.cells.len(),
            11,
            "sunderland must have all 11 PVF rooms (5x3 sunderland.dgn)"
        );
        assert_eq!(dun.entry, 0);
        assert_eq!(dun.boss, 10);
        assert!(
            s_norm
                .enemies
                .iter()
                .any(|e| e.kind == "frostGoblinChampion" && e.champion.is_some()),
            "Normal difficulty preserves video-verified frostGoblinChampion per 00005 reference"
        );

        let mut s_exp = create_state(&CreateStateOptions {
            stage: Some("sunderland"),
            difficulty: StageDifficulty::Expert,
            cell: Some(6),
            ..Default::default()
        });
        assert!(
            s_exp
                .enemies
                .iter()
                .any(|e| e.kind == "frostGoblinChampion" && e.champion.is_some()),
            "Expert difficulty spawns champion frostGoblinChampion"
        );
        for e in &mut s_exp.enemies {
            e.activated = true;
            e.beam_cooldown = 0.0;
        }
        let mut champ_bolt = false;
        for _ in 0..80 {
            step(&mut s_exp, &Input::default(), None);
            if s_exp.fields.iter().any(|f| f.skill_id == "kinolLightning") {
                champ_bolt = true;
                break;
            }
        }
        assert!(
            champ_bolt,
            "闪电之冰霜哥布林 champion must summon lightning telegraph field"
        );

        let mut s_boss = create_state(&CreateStateOptions {
            stage: Some("sunderland"),
            difficulty: StageDifficulty::Expert,
            cell: Some(10),
            ..Default::default()
        });
        assert!(s_boss.enemies.iter().any(|e| e.kind == "kinolBoss"));
        assert!(s_boss.enemies.iter().any(|e| e.kind == "tauVanguard"));
        for e in &mut s_boss.enemies {
            e.activated = true;
            e.beam_cooldown = 0.0;
        }
        // Step ~1.2s to trigger Kinol lightning telegraph + bolt strike & verify cast timer holds
        let mut saw_field = false;
        let mut saw_bolt = false;
        let mut saw_cast = false;
        for _ in 0..80 {
            step(&mut s_boss, &Input::default(), None);
            if s_boss
                .enemies
                .iter()
                .any(|e| e.kind == "kinolBoss" && e.attack_kind == "cast" && e.attack_timer > 0.0)
            {
                saw_cast = true;
            }
            if s_boss.fields.iter().any(|f| f.skill_id == "kinolLightning") {
                saw_field = true;
            }
            if s_boss.effects.iter().any(|fx| fx.kind == "lightningBolt") {
                saw_bolt = true;
            }
        }
        assert!(
            saw_cast,
            "kinolBoss must hold dedicated cast animation without frame-1 cancellation"
        );
        assert!(
            saw_field,
            "kinolBoss must summon kinolLightning telegraph field"
        );
        assert!(
            saw_bolt,
            "kinolLightning field must trigger lightningBolt strike"
        );
    }

    #[test]
    fn test_sunderland_boss_room_lineup_and_clear_triggers_victory() {
        let mut s_boss = create_state(&CreateStateOptions {
            seed: Some(7),
            stage: Some("sunderland"),
            difficulty: StageDifficulty::Normal,
            cell: Some(10),
            ..Default::default()
        });
        let kinol = s_boss
            .enemies
            .iter()
            .find(|e| e.kind == "kinolBoss")
            .expect("kinolBoss in sunderland boss room");
        assert_eq!(kinol.label, "领主 - 落雷凯诺");
        assert_eq!(kinol.behavior, "boss");
        assert_eq!(kinol.race, "人型");
        assert_eq!(kinol.level, 8);

        let tau = s_boss
            .enemies
            .iter()
            .find(|e| e.kind == "tauVanguard")
            .expect("tauVanguard guard in sunderland boss room");
        assert_eq!(tau.race, "野兽");
        assert_eq!(tau.level, 8);

        assert!(
            s_boss.enemies.iter().any(|e| e.kind == "throwerElite"),
            "sunderland boss room must include throwerElite goblin"
        );
        assert!(
            s_boss
                .enemies
                .iter()
                .any(|e| e.kind == "frostGoblin" || e.kind == "goblinBlue"),
            "sunderland boss room must include frost goblin"
        );
        assert!(
            s_boss
                .enemies
                .iter()
                .any(|e| e.kind == "sirogaru" || e.kind == "cat"),
            "sunderland boss room must include lugaru cat"
        );
        assert!(
            s_boss.enemies.iter().any(|e| e.kind == "coward"),
            "sunderland boss room must include coward goblin per 00005 reference"
        );

        // Defeat all enemies in the boss room and step to verify victory triggers cleanly
        for i in 0..s_boss.enemies.len() {
            let lethal = s_boss.enemies[i].max_hp + 50.0;
            crate::combat::damage_enemy(
                &mut s_boss,
                i,
                lethal,
                0.0,
                0.0,
                &crate::combat::DamageEnemyOptions::default(),
            );
        }
        for _ in 0..120 {
            step(&mut s_boss, &Input::default(), None);
            if s_boss.victory {
                break;
            }
        }
        assert!(
            s_boss.victory,
            "clearing sunderland boss room must trigger stage victory"
        );
    }

    #[test]
    fn test_sunderlandpoison_4x3_spiral_layout_and_boss_clear() {
        let state = create_state(&CreateStateOptions {
            stage: Some("sunderlandpoison"),
            difficulty: StageDifficulty::Normal,
            ..Default::default()
        });
        let dun = state
            .dungeon
            .as_ref()
            .expect("sunderlandpoison must build a 4x3 dungeon");
        assert_eq!(dun.cols, 4);
        assert_eq!(dun.rows, 3);
        assert_eq!(
            dun.cells.len(),
            10,
            "sunderlandpoison must have 10 rooms (4x3 with (0,1) and (0,2) empty)"
        );

        let cell_at =
            |col: usize, row: usize| dun.cells.iter().position(|c| c.col == col && c.row == row);
        assert!(cell_at(0, 1).is_none(), "(0,1) must be empty");
        assert!(cell_at(0, 2).is_none(), "(0,2) must be empty");

        let entry_idx = cell_at(0, 0).expect("(0,0) entry");
        let boss_idx = cell_at(2, 0).expect("(2,0) boss");
        assert_eq!(dun.entry, entry_idx);
        assert_eq!(dun.boss, boss_idx);

        // Verify main spiral exits & that (1,0) does NOT connect East to (2,0) Boss
        let c00 = &dun.cells[entry_idx];
        assert_eq!(crate::dungeon::door_neighbour(dun, c00, "E"), cell_at(1, 0));

        let c10 = &dun.cells[cell_at(1, 0).expect("(1,0)")];
        assert_eq!(
            crate::dungeon::door_neighbour(dun, c10, "W"),
            Some(entry_idx)
        );
        assert_eq!(crate::dungeon::door_neighbour(dun, c10, "S"), cell_at(1, 1));
        assert_eq!(
            crate::dungeon::door_neighbour(dun, c10, "E"),
            None,
            "(1,0) must NOT connect East to (2,0) Boss"
        );

        let cboss = &dun.cells[boss_idx];
        assert_eq!(
            crate::dungeon::door_neighbour(dun, cboss, "E"),
            cell_at(3, 0)
        );
        assert_eq!(crate::dungeon::door_neighbour(dun, cboss, "W"), None);
        assert_eq!(crate::dungeon::door_neighbour(dun, cboss, "N"), None);
        assert_eq!(crate::dungeon::door_neighbour(dun, cboss, "S"), None);

        // Verify off-route row-2 rooms exist and connect
        let c12 = cell_at(1, 2).expect("(1,2)");
        let c22 = cell_at(2, 2).expect("(2,2)");
        let c32 = cell_at(3, 2).expect("(3,2)");
        assert_eq!(
            crate::dungeon::door_neighbour(dun, &dun.cells[c12], "E"),
            Some(c22)
        );
        assert_eq!(
            crate::dungeon::door_neighbour(dun, &dun.cells[c22], "E"),
            Some(c32)
        );
        assert_eq!(
            crate::dungeon::door_neighbour(dun, &dun.cells[c12], "N"),
            cell_at(1, 1)
        );
        assert_eq!(
            crate::dungeon::door_neighbour(dun, &dun.cells[c32], "N"),
            cell_at(3, 1)
        );

        // Every room spawns enemies and PVF-sourced props
        for (idx, cell) in dun.cells.iter().enumerate() {
            let rs = create_state(&CreateStateOptions {
                stage: Some("sunderlandpoison"),
                difficulty: StageDifficulty::Normal,
                cell: Some(idx),
                ..Default::default()
            });
            assert!(
                !rs.enemies.is_empty(),
                "sunderlandpoison room ({},{}) must spawn enemies",
                cell.col,
                cell.row
            );
            assert!(
                !rs.props.is_empty(),
                "sunderlandpoison room ({},{}) must have PVF props",
                cell.col,
                cell.row
            );
        }

        // Clearing boss room (2,0) triggers victory
        let mut s_boss = create_state(&CreateStateOptions {
            stage: Some("sunderlandpoison"),
            difficulty: StageDifficulty::Normal,
            cell: Some(boss_idx),
            ..Default::default()
        });
        for i in 0..s_boss.enemies.len() {
            let lethal = s_boss.enemies[i].max_hp + 999.0;
            crate::combat::damage_enemy(
                &mut s_boss,
                i,
                lethal,
                0.0,
                0.0,
                &crate::combat::DamageEnemyOptions::default(),
            );
        }
        for _ in 0..320 {
            step(&mut s_boss, &Input::default(), None);
            if s_boss.victory {
                break;
            }
        }
        assert!(
            s_boss.victory,
            "clearing sunderlandpoison boss room (2,0) must trigger victory"
        );
    }

    #[test]
    fn test_backstep_cancels_attack_and_supports_down_jump() {
        let mut s = create_state(&CreateStateOptions::default());
        s.enemies.clear();
        s.player.x = 300.0;
        s.player.facing = 1;
        // Start a normal attack
        let atk = Input {
            attack: true,
            ..Default::default()
        };
        step(&mut s, &atk, None);
        assert!(s.player.attack_timer > 0.0);

        // Cancel normal attack mid-swing with ↓ + C (down + jump)
        let bs = Input {
            down: true,
            jump: true,
            ..Default::default()
        };
        step(&mut s, &bs, None);
        assert_eq!(s.player.skill_id.as_deref(), Some("backstep"));
        assert_eq!(s.player.attack_timer, 0.0, "backstep cancels normal attack");
        assert!(
            s.player.invuln <= 0.0,
            "authentic DNF backstep has no full invulnerability window"
        );
        assert!(
            s.player.vx < 0.0,
            "backstep moves backward along front/back axis"
        );
        let start_x = s.player.x;
        for _ in 0..4 {
            step(&mut s, &Input::default(), None);
        }
        assert!(
            s.player.x < start_x,
            "player displaced backward during backstep"
        );
        // Pressing X mid-backstep triggers Backstep Cutter (`后跳斩`)
        let cutter = Input {
            attack: true,
            ..Default::default()
        };
        step(&mut s, &cutter, None);
        assert!(
            s.player.attack_timer > 0.0 && s.player.skill_id.is_none(),
            "pressing X mid-backstep cancels into Backstep Cutter air slash"
        );
    }

    #[test]
    fn test_triple_slash_chains_three_hits_with_turn_between_hits() {
        let mut s = create_state(&CreateStateOptions::default());
        s.enemies.clear();
        s.player.x = 300.0;
        s.player.facing = 1;
        let mut inp = Input::default();
        inp.set_skill("tripleSlash", true);
        step(&mut s, &inp, None);
        assert_eq!(s.player.skill_id.as_deref(), Some("tripleSlash"));
        assert_eq!(s.player.triple_slash_stage, 1);

        // Advance to chain window near end of hit 1 -> verify forward advance (no rubber-band)
        for _ in 0..16 {
            step(&mut s, &Input::default(), None);
        }
        assert!(
            s.player.x > 360.0,
            "tripleSlash hit 1 advances forward without snapping back"
        );
        // Reverse direction (left) + press tripleSlash for hit 2
        let mut inp2 = Input {
            left: true,
            ..Default::default()
        };
        inp2.set_skill("tripleSlash", true);
        step(&mut s, &inp2, None);
        assert_eq!(
            s.player.facing, -1,
            "tripleSlash allows turning between hits"
        );
        assert_eq!(s.player.triple_slash_stage, 2);

        // Advance to chain window near end of hit 2 -> press for hit 3
        for _ in 0..16 {
            step(&mut s, &Input::default(), None);
        }
        let mut inp3 = Input {
            right: true,
            ..Default::default()
        };
        inp3.set_skill("tripleSlash", true);
        step(&mut s, &inp3, None);
        assert_eq!(s.player.facing, 1);
        assert_eq!(
            s.player.triple_slash_stage, 3,
            "hit 3 preserves stage 3 while active for pose & finisher hit"
        );
        assert!(
            s.player
                .skill_cooldowns
                .get("tripleSlash")
                .copied()
                .unwrap_or(0.0)
                > 1.0,
            "full cooldown begins on 3rd hit"
        );
        // Finish hit 3 -> stage resets to 0 and player stays at advanced X (no snap back)
        let x_before_end = s.player.x;
        for _ in 0..30 {
            step(&mut s, &Input::default(), None);
        }
        assert_eq!(s.player.triple_slash_stage, 0);
        assert!(
            s.player.x > x_before_end + 60.0,
            "tripleSlash hit 3 keeps forward displacement after finishing"
        );
    }

    #[test]
    fn test_kazan_ground_circle_buffs_inside_and_clears_outside() {
        let mut s = create_state(&CreateStateOptions::default());
        s.enemies.clear();
        s.player.x = 300.0;
        let mut inp = Input::default();
        inp.set_skill("kazan", true);
        step(&mut s, &inp, None);
        assert_eq!(s.player.skill_id.as_deref(), Some("kazan"));
        for _ in 0..12 {
            step(&mut s, &Input::default(), None);
        }
        assert!(
            s.fields.iter().any(|f| f.skill_id == "kazan"),
            "kazan spawns ground-anchored circle field"
        );
        assert!(
            player::buff_scale(&s.player, "attackPower") > 1.2,
            "standing inside kazan circle boosts attackPower"
        );

        // Move far outside the Kazan circle radius (145)
        s.player.x = 620.0;
        for _ in 0..20 {
            step(&mut s, &Input::default(), None);
        }
        assert!(
            (player::buff_scale(&s.player, "attackPower") - 1.0).abs() < 1e-6,
            "stepping outside kazan circle removes attackPower buff"
        );
    }

    #[test]
    fn test_coward_and_thrower_elite_speech_bubbles() {
        let mut s = create_state(&CreateStateOptions {
            stage: Some("sunderland"),
            cell: Some(1),
            ..Default::default()
        });
        s.enemies.clear();
        s.effects.clear();

        // 1. Coward goblin ("胆小哥布林") hit -> speechBubble "不要死在我之前！" with life 2.0
        let coward = enemy::create_enemy(&mut s, "coward", 420.0, 40.0, Some(8), None);
        s.enemies.push(coward);
        let dealt = combat::damage_enemy(
            &mut s,
            0,
            5.0,
            20.0,
            380.0,
            &combat::DamageEnemyOptions::default(),
        );
        assert!(dealt > 0);
        let coward_bubbles: Vec<&Effect> = s
            .effects
            .iter()
            .filter(|e| e.kind == "speechBubble")
            .collect();
        assert_eq!(coward_bubbles.len(), 1);
        assert_eq!(coward_bubbles[0].text, "不要死在我之前！");
        assert!((coward_bubbles[0].life - 2.0).abs() < 1e-6);
        assert!(coward_bubbles[0].x.is_finite() && coward_bubbles[0].y < ARENA_GROUND_Y);

        // Immediate second hit should not spam another bubble while on cooldown
        let _ = combat::damage_enemy(
            &mut s,
            0,
            3.0,
            10.0,
            380.0,
            &combat::DamageEnemyOptions::default(),
        );
        assert_eq!(
            s.effects
                .iter()
                .filter(|e| e.kind == "speechBubble")
                .count(),
            1,
            "coward speech bubble should respect cooldown"
        );

        // 2. throwerElite ("十夫长") engaging -> rallying speechBubble from the 3 lines
        s.enemies.clear();
        s.effects.clear();
        let mut elite = enemy::create_enemy(&mut s, "throwerElite", 460.0, 40.0, Some(8), None);
        elite.activated = true;
        s.enemies.push(elite);
        s.player.x = 320.0;
        s.player.z = 40.0;

        step(&mut s, &Input::default(), None);
        let elite_bubbles: Vec<&Effect> = s
            .effects
            .iter()
            .filter(|e| e.kind == "speechBubble")
            .collect();
        assert_eq!(
            elite_bubbles.len(),
            1,
            "throwerElite should emit a rallying speech bubble on engage"
        );
        let valid_lines = ["兄弟们抄家伙啊！", "有人砸场子啦!!", "就要群殴你？怎样？"];
        assert!(
            valid_lines.contains(&elite_bubbles[0].text.as_str()),
            "unexpected throwerElite speech line: {}",
            elite_bubbles[0].text
        );
        assert!(
            (elite_bubbles[0].life - 2.0).abs() < 1e-6,
            "speech bubble starts at 2.0s life (got {})",
            elite_bubbles[0].life
        );
    }

    #[test]
    fn test_door_dwell_delays_transition_and_cancels_on_backout() {
        let mut s = create_state(&CreateStateOptions {
            stage: Some("mirkwood"),
            seed: Some(20260915),
            ..Default::default()
        });
        let start_cell = s.cell;
        // Clear current room so doors open
        s.enemies.clear();
        step(&mut s, &Input::default(), None);
        assert!(s.room.as_ref().is_some_and(|r| r.cleared));

        // Find an open door direction and place player inside its zone
        let open_dir = dungeon::MINIMAP_DIRS
            .iter()
            .copied()
            .find(|&d| dungeon::exit_mode(&s, d) == ExitMode::Open)
            .expect("cleared room has at least one open exit");
        let cur_cell = dungeon::current_cell(&s).expect("current cell").clone();
        match open_dir {
            "W" => {
                s.player.x = dungeon::room_left(&s) + 12.0;
                s.player.z = 40.0;
            }
            "E" => {
                s.player.x = dungeon::room_right(&s) - 12.0;
                s.player.z = 40.0;
            }
            "N" => {
                s.player.x = dungeon::door_x(&s, &cur_cell, "N");
                s.player.z = band_depth(s.band_back_y) - 8.0;
            }
            _ => {
                s.player.x = dungeon::door_x(&s, &cur_cell, "S");
                s.player.z = 8.0;
            }
        }

        // 1. Stepping for 0.1s (< DOOR_DWELL_DUR 0.35s) sets dwell bubble without changing room
        for _ in 0..6 {
            step(&mut s, &Input::default(), None);
        }
        assert_eq!(s.cell, start_cell, "must not transition before 0.35s dwell");
        assert_eq!(s.door_dwell_dir, Some(open_dir));
        assert!(s.door_dwell_timer > 0.0 && s.door_dwell_timer < DOOR_DWELL_DUR);

        // 2. Pressing opposite direction cancels dwell immediately
        let mut back = Input::default();
        match open_dir {
            "W" => back.right = true,
            "E" => back.left = true,
            "N" => back.down = true,
            _ => back.up = true,
        }
        step(&mut s, &back, None);
        assert_eq!(s.cell, start_cell);
        assert_eq!(s.door_dwell_dir, None);
        assert_eq!(s.door_dwell_timer, 0.0);

        // 3. Returning to door zone and dwelling >= 0.35s completes the transition
        match open_dir {
            "W" => s.player.x = dungeon::room_left(&s) + 12.0,
            "E" => s.player.x = dungeon::room_right(&s) - 12.0,
            "N" => s.player.z = band_depth(s.band_back_y) - 8.0,
            _ => s.player.z = 8.0,
        }
        for _ in 0..30 {
            step(&mut s, &Input::default(), None);
            if s.cell != start_cell {
                break;
            }
        }
        assert_ne!(s.cell, start_cell, "should transition after 0.35s dwell");
        assert_eq!(s.door_dwell_dir, None);
    }

    #[test]
    fn test_calibrated_boss_sizes_and_fixed_post_clear_campfire_position() {
        assert_eq!(TABLES.enemy_types["boss"].height, 138.0);
        assert_eq!(TABLES.enemy_types["kinolBoss"].height, 68.0);
        assert_eq!(TABLES.enemy_types["tauVanguard"].height, 118.0);
        assert_eq!(TABLES.enemy_types["lugaruBoss"].height, 62.0);

        let mut s = create_state(&CreateStateOptions {
            stage: Some("sunderland"),
            seed: Some(20260915),
            ..Default::default()
        });
        s.victory = true;
        s.player.x = 420.0;
        s.player.z = 52.0;
        assert!(resume_after_clear(&mut s));
        let camp = s
            .post_clear_camp_pos
            .expect("resume_after_clear snapshots fixed Delilah + campfire position");
        s.player.x = 760.0;
        s.player.z = 12.0;
        assert_eq!(
            s.post_clear_camp_pos,
            Some(camp),
            "post-clear Delilah + campfire must remain fixed when player moves"
        );
    }

    #[test]
    fn test_double_tap_dash_turnaround_subframe_and_recovery_buffering() {
        let mut s = create_state(&CreateStateOptions {
            stage: Some("sunderland"),
            seed: Some(20260915),
            ..Default::default()
        });
        s.intro_t = None;
        s.enemies.clear();

        // 1. Facing right, turnaround double-tap Left must trigger dash on the second Left press
        s.player.facing = 1;
        let left_tap = Input {
            left: true,
            tap_left: 1,
            ..Input::default()
        };
        step(&mut s, &left_tap, Some(DT));
        assert!(!s.player.dashing);
        // Release Left for 6 frames (~0.10s)
        for _ in 0..6 {
            step(&mut s, &Input::default(), Some(DT));
        }
        // Second Left tap -> must enter dashing & face -1 (not cancelled by stale facing)
        step(&mut s, &left_tap, Some(DT));
        assert!(
            s.player.dashing,
            "turnaround double-tap Left must trigger dash"
        );
        assert_eq!(s.player.facing, -1);

        // 2. Releasing Left exits dash; sub-frame fast double-tap Right (tap_right=2) triggers dash
        step(&mut s, &Input::default(), Some(DT));
        assert!(!s.player.dashing);
        let fast_right = Input {
            right: true,
            tap_right: 2,
            ..Input::default()
        };
        step(&mut s, &fast_right, Some(DT));
        assert!(
            s.player.dashing,
            "sub-frame double-tap captured by tap_right=2 must trigger dash"
        );
        assert_eq!(s.player.facing, 1);

        // 3. Tap-1 buffered near end of attack recovery allows immediate dash on Tap-2
        step(&mut s, &Input::default(), Some(DT));
        s.player.attack_timer = DT * 1.5;
        let right_tap = Input {
            right: true,
            tap_right: 1,
            ..Input::default()
        };
        step(&mut s, &right_tap, Some(DT));
        assert!(!s.player.dashing);
        step(&mut s, &Input::default(), Some(DT)); // attack_timer expires
        step(&mut s, &right_tap, Some(DT));
        assert!(
            s.player.dashing,
            "tap-1 buffered during attack recovery must allow tap-2 to dash"
        );
    }

    #[test]
    fn test_poison_swamp_slows_and_poisons_player_only_and_never_blocks() {
        // Load room 6 (毒猫王巢穴, cell (2,0)) in sunderlandpoison which has recorded poisonSwampLarge & poisonGrass
        let s_init = create_state(&CreateStateOptions {
            stage: Some("sunderlandpoison"),
            difficulty: StageDifficulty::Normal,
            ..Default::default()
        });
        let dun = s_init.dungeon.clone().expect("sunderlandpoison dungeon");
        let swamp_cell = dun
            .cells
            .iter()
            .position(|c| c.col == 2 && c.row == 0)
            .expect("room (2,0)");
        let mut s = create_state(&CreateStateOptions {
            stage: Some("sunderlandpoison"),
            difficulty: StageDifficulty::Normal,
            cell: Some(swamp_cell),
            ..Default::default()
        });

        let swamp = s
            .props
            .iter()
            .find(|p| {
                matches!(
                    p.piece.as_str(),
                    "poisonSwampLarge" | "poisonSwampMedium" | "poisonSwampSmall"
                )
            })
            .cloned()
            .expect("sunderlandpoison room (2,0) must have poisonSwamp* prop");
        assert!(
            s.props.iter().any(|p| p.piece == "poisonGrass"),
            "sunderlandpoison room (2,0) must have poisonGrass decal"
        );

        // Neither poisonSwamp* nor poisonGrass is ever a solid blocking prop
        assert!(
            crate::dungeon::prop_box(&swamp.piece, swamp.scale).is_none(),
            "poison swamp must never block walking"
        );
        assert!(
            crate::dungeon::prop_box("poisonGrass", Some([0.7132, 0.7132])).is_none(),
            "poisonGrass must never block walking"
        );

        // Measure normal walking speed on dry ground (no enemies)
        s.enemies.clear();
        let dry_x = 120.0;
        let dry_z = 40.0;
        s.props.retain(|p| {
            !matches!(
                p.piece.as_str(),
                "poisonSwampLarge" | "poisonSwampMedium" | "poisonSwampSmall"
            )
        });
        s.player.x = dry_x;
        s.player.z = dry_z;
        let walk_right = Input {
            right: true,
            ..Default::default()
        };
        step(&mut s, &walk_right, Some(DT));
        let dry_vx = s.player.vx;
        assert!(dry_vx > 100.0, "player should walk normally on dry ground");
        assert_eq!(s.player.poison_timer, 0.0);

        // Now place the poison swamp directly under the player and walk through it
        let mut placed_swamp = swamp.clone();
        placed_swamp.x = 300.0;
        placed_swamp.z = 120.0;
        s.props.push(placed_swamp);
        s.player.x = 290.0;
        s.player.z = 120.0;
        s.player.on_ground = true;
        step(&mut s, &walk_right, Some(DT));
        let swamp_vx = s.player.vx;
        assert!(
            swamp_vx < dry_vx * 0.75 && swamp_vx > dry_vx * 0.45,
            "poison swamp must noticeably slow player (~0.62x): dry_vx={dry_vx}, swamp_vx={swamp_vx}"
        );
        assert!(
            s.player.x > 290.0,
            "poison swamp must slow player without blocking movement"
        );
        // Stepping in for a single 1/60s frame is interval-gated (not an unconditional every-frame proc)
        assert_eq!(
            s.player.poison_timer, 0.0,
            "poison swamp must be interval-gated rather than proccing unconditionally on frame 1"
        );
        // Standing grounded in the swamp reliably inflicts ~6.0s poison within ~0.75s (<= 2 checks)
        s.player.x = 300.0;
        s.player.z = 120.0;
        for _ in 0..45 {
            step(&mut s, &Input::default(), Some(DT));
        }
        assert!(
            s.player.poison_timer >= 5.2,
            "standing in poison swamp must reliably apply ~6.0s poison within 0.75s, got {}",
            s.player.poison_timer
        );

        // Monsters standing inside the exact same poison swamp take zero damage and are unaffected
        if let Some(ref mut room) = s.room {
            room.cleared = false;
        }
        let enemy = crate::enemy::create_enemy(&mut s, "goblinBlue", 300.0, 120.0, None, None);
        let initial_hp = enemy.hp;
        s.enemies.push(enemy);
        s.player.x = 520.0; // keep player away from both enemy and room doorways
        s.player.z = 20.0;
        for _ in 0..90 {
            step(&mut s, &Input::default(), Some(DT));
        }
        assert_eq!(
            s.enemies[0].hp, initial_hp,
            "monsters standing in poison swamp must take no poison damage"
        );
    }

    #[test]
    fn test_poison_status_ticks_refreshes_kills_and_resets_cleanly() {
        let mut s = create_state(&CreateStateOptions {
            stage: Some("sunderlandpoison"),
            difficulty: StageDifficulty::Normal,
            ..Default::default()
        });
        s.enemies.clear();
        s.props.clear();
        s.player.x = 300.0;
        s.player.z = 120.0;
        s.player.hp = 500.0;
        s.player.max_hp = 500.0;

        // Apply 6.0s poison via the reusable helper
        crate::combat::apply_poison(&mut s, crate::combat::POISON_DURATION_SEC);
        assert!((s.player.poison_timer - 6.0).abs() < 1e-6);

        // Step 0.5s: should not have ticked yet (tick interval is 0.8s)
        for _ in 0..30 {
            step(&mut s, &Input::default(), Some(DT));
        }
        assert_eq!(s.player.hp, 500.0, "poison must not tick before 0.8s");

        // Step another 0.4s (total 0.9s): exactly 1 tick (~12 dmg)
        for _ in 0..24 {
            step(&mut s, &Input::default(), Some(DT));
        }
        let hp_after_1 = s.player.hp;
        assert!(
            (486.0..=490.0).contains(&hp_after_1),
            "expected 1 poison tick (10-14 dmg) after 0.9s, got hp={hp_after_1}"
        );

        // Refresh poison mid-duration (e.g. after ~2.0s elapsed) -> timer resets back to 6.0s
        for _ in 0..66 {
            step(&mut s, &Input::default(), Some(DT));
        }
        assert!(s.player.poison_timer < 4.5 && s.player.poison_timer > 3.5);
        crate::combat::apply_poison(&mut s, crate::combat::POISON_DURATION_SEC);
        assert!(
            (s.player.poison_timer - 6.0).abs() < 1e-6,
            "re-applying poison must refresh duration to 6.0s"
        );

        // Let the refreshed 6.0s poison expire completely -> timer returns to 0.0 and stops damaging
        for _ in 0..370 {
            step(&mut s, &Input::default(), Some(DT));
        }
        assert_eq!(s.player.poison_timer, 0.0, "poison must expire after 6.0s");
        let hp_after_expire = s.player.hp;
        for _ in 0..60 {
            step(&mut s, &Input::default(), Some(DT));
        }
        assert_eq!(
            s.player.hp, hp_after_expire,
            "expired poison must deal no further damage"
        );

        // Poison CAN kill the player when HP reaches 0 and clears poison on death
        s.player.hp = 10.0;
        crate::combat::apply_poison(&mut s, crate::combat::POISON_DURATION_SEC);
        for _ in 0..60 {
            step(&mut s, &Input::default(), Some(DT));
        }
        assert!(s.player.dead, "poison tick reaching 0 HP must kill player");
        assert!(s.defeat, "poison death must trigger normal defeat state");
        assert_eq!(s.player.hp, 0.0);
        assert_eq!(
            s.player.poison_timer, 0.0,
            "poison_timer must clear cleanly on death"
        );

        // Resurrect also guarantees clean poison state
        s.player.poison_timer = 3.0;
        assert!(crate::combat::resurrect_player(&mut s));
        assert_eq!(s.player.poison_timer, 0.0);
        assert_eq!(s.player.poison_tick_timer, 0.0);

        // Town return clears poison cleanly
        crate::combat::apply_poison(&mut s, crate::combat::POISON_DURATION_SEC);
        assert!(s.player.poison_timer > 0.0);
        s.player.reset_for_town_return();
        assert_eq!(s.player.poison_timer, 0.0);
        assert_eq!(s.player.poison_tick_timer, 0.0);
    }

    #[test]
    fn test_sunderlandpoison_lugaru_roster_and_room3_champion() {
        // 1. Lugaru family definitions exist in ENEMY_TYPES with beast race & agile charger behavior
        for (kind, expected_label, expect_champ) in [
            ("sirogaru", "萤光猫妖", false),
            ("kurogaru", "暗咒猫妖", false),
            ("kurogaruChampion", "诅咒之暗咒猫妖", true),
            ("lugaru", "猫妖", false),
        ] {
            let spec = TABLES
                .enemy_types
                .get(kind)
                .unwrap_or_else(|| panic!("missing ENEMY_TYPES entry `{kind}`"));
            assert_eq!(spec.label, expected_label, "{kind} label mismatch");
            assert_eq!(spec.race, "野兽", "{kind} must be 野兽 race");
            assert_eq!(
                spec.behavior, "charger",
                "{kind} must use agile Lugaru charger leap-claw behavior"
            );
            assert_eq!(
                spec.champion.is_some(),
                expect_champ,
                "{kind} champion flag mismatch"
            );
        }

        // 2. Room 3 ((2,1)) spawns green-named champion `kurogaruChampion` (Lv.9)
        let s = create_state(&CreateStateOptions {
            stage: Some("sunderlandpoison"),
            seed: Some(20260915),
            ..Default::default()
        });
        let stage = TABLES.stages.get("sunderlandpoison").expect("stage exists");
        assert_eq!(stage.rooms.len(), 10);
        // Main-route rooms 0..7 + off-route rooms 7..10 rosters
        assert!(stage.rooms[0]
            .enemies
            .iter()
            .any(|e| e.kind == "goblinBlue"));
        assert!(stage.rooms[0]
            .enemies
            .iter()
            .any(|e| e.kind == "throwerElite"));
        assert!(stage.rooms[2].enemies.iter().any(|e| e.kind == "sirogaru"));
        assert!(stage.rooms[3]
            .enemies
            .iter()
            .any(|e| e.kind == "kurogaruChampion" && e.level == Some(9)));
        assert!(stage.rooms[4].enemies.iter().any(|e| e.kind == "kurogaru"));
        assert!(stage.rooms[5].enemies.iter().any(|e| e.kind == "kurogaru"));
        assert!(stage.rooms[7].enemies.iter().any(|e| e.kind == "lugaru"));

        // Enter room 3 cell (2,1) and verify live champion spawn
        let cell_2_1 = s
            .dungeon
            .as_ref()
            .unwrap()
            .cells
            .iter()
            .position(|c| c.col == 2 && c.row == 1)
            .expect("cell (2,1) exists");
        let mut s = create_state(&CreateStateOptions {
            stage: Some("sunderlandpoison"),
            seed: Some(20260915),
            cell: Some(cell_2_1),
            ..Default::default()
        });
        let champ = s
            .enemies
            .iter()
            .find(|e| e.kind == "kurogaruChampion")
            .expect("Room 3 (2,1) must spawn kurogaruChampion");
        assert_eq!(champ.label, "诅咒之暗咒猫妖");
        assert_eq!(champ.level, 9);
        assert!(champ.champion.is_some());

        // 3. Agile Lugaru AI initiates leap-charge when aligned in range
        s.intro_t = None;
        let champ_idx = s
            .enemies
            .iter()
            .position(|e| e.kind == "kurogaruChampion")
            .unwrap();
        s.enemies[champ_idx].x = s.player.x + 80.0;
        s.enemies[champ_idx].z = s.player.z;
        s.enemies[champ_idx].attack_cooldown = 0.0;
        let mut saw_charge = false;
        for _ in 0..45 {
            step(&mut s, &Input::default(), Some(DT));
            if s.enemies[champ_idx].attack_timer > 0.0
                && s.enemies[champ_idx].attack_kind == "charge"
            {
                saw_charge = true;
                break;
            }
        }
        assert!(
            saw_charge,
            "kurogaruChampion must initiate agile leap-charge attack when aligned with player"
        );
    }

    #[test]
    fn test_curse_status_infliction_damage_penalty_refresh_expiry_and_death_reset() {
        // 1. Outgoing attack damage is reduced by 15% while cursed and restores when curse expires
        let mut s = create_state(&CreateStateOptions {
            stage: Some("sunderlandpoison"),
            seed: Some(20260915),
            ..Default::default()
        });
        s.intro_t = None;
        s.enemies.clear();
        let px = s.player.x;
        let pz = s.player.z;
        let target = enemy::create_enemy(&mut s, "goblinBlue", 420.0, pz, Some(8), None);
        s.enemies.push(target);
        s.enemies[0].hp = 1000.0;
        s.enemies[0].max_hp = 1000.0;
        s.enemies[0].evasion = 0.0;

        let normal_dealt = combat::damage_enemy(
            &mut s,
            0,
            100.0,
            0.0,
            px,
            &combat::DamageEnemyOptions::default(),
        );
        assert_eq!(normal_dealt, 100, "uncursed attack deals full 100 damage");

        s.player.curse_timer = 5.0;
        let cursed_dealt = combat::damage_enemy(
            &mut s,
            0,
            100.0,
            0.0,
            px,
            &combat::DamageEnemyOptions::default(),
        );
        assert_eq!(
            cursed_dealt, 85,
            "cursed attack must deal 15% less damage (85 instead of 100)"
        );

        // Step 5.1s -> curse_timer expires to 0.0 and damage restores to 100
        s.enemies[0].x = 900.0; // keep enemy away while timer decays
        for _ in 0..310 {
            step(&mut s, &Input::default(), Some(DT));
        }
        assert_eq!(
            s.player.curse_timer, 0.0,
            "curse_timer must decay to 0.0 after 5.0s"
        );
        let recovered_dealt = combat::damage_enemy(
            &mut s,
            0,
            100.0,
            0.0,
            px,
            &combat::DamageEnemyOptions::default(),
        );
        assert_eq!(
            recovered_dealt, 100,
            "outgoing damage must recover to 100 after curse expires"
        );

        // 2. kurogaru & kurogaruChampion hits inflict 5.0s curse deterministically and refresh it
        let mut inflicted_kurogaru = false;
        let mut inflicted_champ = false;
        for kind in ["kurogaru", "kurogaruChampion"] {
            for seed in 1u32..40 {
                let mut cs = create_state(&CreateStateOptions {
                    stage: Some("sunderlandpoison"),
                    seed: Some(seed),
                    ..Default::default()
                });
                cs.intro_t = None;
                cs.enemies.clear();
                let cpx = cs.player.x;
                let cpz = cs.player.z;
                let mut e = enemy::create_enemy(&mut cs, kind, cpx + 18.0, cpz, Some(9), None);
                e.attack_cooldown = 0.0;
                e.facing = -1;
                cs.enemies.push(e);
                cs.player.hp = 999.0;
                cs.player.max_hp = 999.0;
                for _ in 0..50 {
                    step(&mut cs, &Input::default(), Some(DT));
                    if cs.player.curse_timer >= 4.9 {
                        if kind == "kurogaru" {
                            inflicted_kurogaru = true;
                        } else {
                            inflicted_champ = true;
                        }
                        break;
                    }
                }
                if (kind == "kurogaru" && inflicted_kurogaru)
                    || (kind == "kurogaruChampion" && inflicted_champ)
                {
                    break;
                }
            }
        }
        assert!(
            inflicted_kurogaru,
            "kurogaru hits must probabilistically inflict ~5.0s curse"
        );
        assert!(
            inflicted_champ,
            "kurogaruChampion hits must probabilistically inflict ~5.0s curse"
        );

        // 3. Re-application refreshes curse_timer to 5.0s and death clears it to 0.0
        s.player.curse_timer = 1.2;
        combat::try_curse_player(&mut s, 1.0);
        assert!(
            (s.player.curse_timer - 5.0).abs() < 1e-6,
            "re-applying curse must refresh curse_timer to 5.0s (got {})",
            s.player.curse_timer
        );
        s.player.hp = 5.0;
        s.player.invuln = 0.0;
        let death_src_x = s.player.x + 20.0;
        combat::damage_player(&mut s, 50.0, death_src_x);
        assert!(s.player.dead);
        assert_eq!(
            s.player.curse_timer, 0.0,
            "player death must clear curse_timer to 0.0"
        );
    }

    #[test]
    fn sunderlandpoison_boss_room_spawns_penril_boss_guards_and_props() {
        let s = create_state(&CreateStateOptions {
            stage: Some("sunderlandpoison"),
            seed: Some(20260915),
            cell: Some(2), // (2,0) boss cell in 4x3 grid
            ..Default::default()
        });
        assert_eq!(s.cell, s.dungeon.as_ref().expect("dungeon").boss);

        let boss = s
            .enemies
            .iter()
            .find(|e| e.kind == "penrilBoss")
            .expect("Room 6 (2,0) must spawn penrilBoss");
        assert_eq!(boss.label, "领主 - 毒猫王");
        assert_eq!(boss.race, "野兽");
        assert_eq!(boss.level, 11);
        assert_eq!(boss.behavior, "boss");
        assert!(boss.death_style.is_none());

        assert!(
            s.enemies.iter().any(|e| e.kind == "sirogaru"),
            "Boss room must include sirogaru guards"
        );
        assert!(
            s.enemies.iter().any(|e| e.kind == "frostGoblin"),
            "Boss room must include frostGoblin guards"
        );
        assert!(
            s.props.iter().any(|p| p.piece == "appleTree"),
            "Boss room must include appleTree prop"
        );
        assert!(
            s.props.iter().any(|p| p.piece == "poisonGrass"),
            "Boss room must include poisonGrass decals"
        );
    }

    #[test]
    fn penril_boss_executes_melee_claw_and_short_and_long_leaps_with_poison() {
        let make_arena = |gap_x: f64, bite_cd: f64, jump_cd: f64| -> State {
            let mut s = create_state(&CreateStateOptions {
                stage: Some("sunderlandpoison"),
                seed: Some(20260915),
                ..Default::default()
            });
            s.enemies.clear();
            s.props.clear();
            s.player.x = 260.0;
            s.player.z = 220.0;
            s.player.hp = 999.0;
            s.player.max_hp = 999.0;
            let mut penril =
                enemy::create_enemy(&mut s, "penrilBoss", 260.0 + gap_x, 220.0, Some(11), None);
            penril.x = 260.0 + gap_x;
            penril.z = 220.0;
            penril.facing = -1;
            penril.attack_cooldown = 0.0;
            penril.bite_cooldown = bite_cd;
            penril.jump_cooldown = jump_cd;
            s.enemies.push(penril);
            s
        };

        // 1. Melee poison claw (`penril_claw`)
        let mut s_claw = make_arena(70.0, 9.0, 9.0);
        let mut saw_claw = false;
        let hp0 = s_claw.player.hp;
        for _ in 0..80 {
            step(&mut s_claw, &Input::default(), Some(DT));
            if s_claw.enemies[0].attack_kind == "penril_claw"
                && s_claw.enemies[0].attack_timer > 0.0
            {
                saw_claw = true;
            }
            if s_claw.player.poison_timer > 0.0 {
                break;
            }
        }
        assert!(
            saw_claw,
            "penrilBoss must execute melee penril_claw at close range"
        );
        assert!(s_claw.player.hp < hp0, "penril_claw must deal damage");
        assert!(
            s_claw.player.poison_timer >= 5.5,
            "penril_claw hit must inflict poison (got {})",
            s_claw.player.poison_timer
        );

        // 2. Short leap dark poison strike (`penril_jump1`, ~100px)
        let mut s_j1 = make_arena(140.0, 9.0, 0.0);
        let start_x1 = s_j1.enemies[0].x;
        let mut saw_j1 = false;
        let mut airborne_j1 = false;
        for _ in 0..80 {
            step(&mut s_j1, &Input::default(), Some(DT));
            if s_j1.enemies[0].attack_kind == "penril_jump1" {
                saw_j1 = true;
                if !s_j1.enemies[0].on_ground {
                    airborne_j1 = true;
                }
            }
        }
        let travel1 = (start_x1 - s_j1.enemies[0].x).abs();
        assert!(
            saw_j1,
            "penrilBoss must execute penril_jump1 at short-leap range"
        );
        assert!(airborne_j1, "penril_jump1 must leap airborne");
        assert!(
            travel1 >= 75.0,
            "penril_jump1 should leap ~100px horizontally (got {travel1:.1})"
        );
        assert!(
            s_j1.player.poison_timer > 0.0,
            "penril_jump1 hit must inflict poison"
        );

        // 3. Long leap dark poison strike (`penril_jump2`, ~200px)
        let mut s_j2 = make_arena(240.0, 9.0, 0.0);
        let start_x2 = s_j2.enemies[0].x;
        let mut saw_j2 = false;
        let mut airborne_j2 = false;
        for _ in 0..90 {
            step(&mut s_j2, &Input::default(), Some(DT));
            if s_j2.enemies[0].attack_kind == "penril_jump2" {
                saw_j2 = true;
                if !s_j2.enemies[0].on_ground {
                    airborne_j2 = true;
                }
            }
        }
        let travel2 = (start_x2 - s_j2.enemies[0].x).abs();
        assert!(
            saw_j2,
            "penrilBoss must execute penril_jump2 at long-leap range"
        );
        assert!(airborne_j2, "penril_jump2 must leap airborne");
        assert!(
            travel2 > travel1 + 40.0,
            "penril_jump2 ({travel2:.1}) must leap significantly farther than penril_jump1 ({travel1:.1})"
        );
        assert!(
            s_j2.player.poison_timer > 0.0,
            "penril_jump2 hit must inflict poison"
        );
    }

    #[test]
    fn penril_bite_grab_telegraph_dodge_mash_escape_and_safety_cleanup() {
        let setup_bite = || -> State {
            let mut s = create_state(&CreateStateOptions {
                stage: Some("sunderlandpoison"),
                seed: Some(20260915),
                ..Default::default()
            });
            s.enemies.clear();
            s.props.clear();
            s.player.x = 300.0;
            s.player.z = 220.0;
            s.player.hp = 999.0;
            s.player.max_hp = 999.0;
            let mut penril =
                enemy::create_enemy(&mut s, "penrilBoss", 390.0, 220.0, Some(11), None);
            penril.x = 390.0;
            penril.z = 220.0;
            penril.facing = -1;
            penril.attack_cooldown = 0.0;
            penril.bite_cooldown = 0.0;
            penril.jump_cooldown = 9.0;
            s.enemies.push(penril);
            s
        };

        // 1. Telegraph + jump dodge avoids bite grab
        let mut s_dodge = setup_bite();
        let mut saw_telegraph = false;
        for tick in 0..45 {
            let mut inp = Input::default();
            if tick == 20 {
                inp.jump = true;
            }
            step(&mut s_dodge, &inp, Some(DT));
            if s_dodge
                .effects
                .iter()
                .any(|ef| ef.kind == "telegraph" && ef.text == "BITE")
            {
                saw_telegraph = true;
            }
        }
        assert!(saw_telegraph, "penril_try_bite must emit BITE telegraph");
        assert_eq!(
            s_dodge.player.grabbed_timer, 0.0,
            "jumping during windup must dodge Penril's bite grab"
        );

        // 2. Idle player gets grabbed, takes multi-hit dark damage + poison, and stays pinned ~1.2s
        let mut s_idle = setup_bite();
        let mut grabbed_ticks_idle = 0u32;
        let mut hits_during_grab = 0u32;
        let mut last_hp = s_idle.player.hp;
        for _ in 0..140 {
            step(&mut s_idle, &Input::default(), Some(DT));
            if s_idle.player.grabbed_timer > 0.0 {
                grabbed_ticks_idle += 1;
                if s_idle.player.hp < last_hp {
                    hits_during_grab += 1;
                }
            }
            last_hp = s_idle.player.hp;
        }
        assert!(
            grabbed_ticks_idle >= 60,
            "idle player should stay pinned ~1.2s (~72 ticks, got {grabbed_ticks_idle})"
        );
        assert!(
            hits_during_grab >= 2,
            "bite grab must deal multi-hit damage during pin (got {hits_during_grab} ticks)"
        );
        assert!(
            s_idle.player.poison_timer > 0.0,
            "bite grab must inflict poison"
        );

        // 3. Mashing keys breaks free significantly faster than idle
        let mut s_mash = setup_bite();
        let mut grabbed_ticks_mash = 0u32;
        for tick in 0..140 {
            let mut inp = Input::default();
            if s_mash.player.grabbed_timer > 0.0 {
                if tick % 2 == 0 {
                    inp.left = true;
                } else {
                    inp.attack = true;
                }
            }
            step(&mut s_mash, &inp, Some(DT));
            if s_mash.player.grabbed_timer > 0.0 {
                grabbed_ticks_mash += 1;
            }
        }
        assert!(
            grabbed_ticks_mash > 0 && grabbed_ticks_mash * 2 < grabbed_ticks_idle,
            "mashing keys must break free >2x faster (mash={grabbed_ticks_mash}, idle={grabbed_ticks_idle})"
        );

        // 4. Killing Penril mid-grab immediately releases player grab
        let mut s_kill = setup_bite();
        for _ in 0..45 {
            step(&mut s_kill, &Input::default(), Some(DT));
            if s_kill.player.grabbed_timer > 0.0 {
                break;
            }
        }
        assert!(s_kill.player.grabbed_timer > 0.0, "player must be grabbed");
        let px = s_kill.player.x;
        combat::damage_enemy(&mut s_kill, 0, 9999.0, 0.0, px, &Default::default());
        assert_eq!(
            s_kill.player.grabbed_timer, 0.0,
            "killing Penril must immediately release player grab"
        );
        assert_eq!(s_kill.player.grabber_id, None);

        // 5. Town return reset clears grab state
        let mut s_reset = setup_bite();
        s_reset.player.grabbed_timer = 1.0;
        s_reset.player.grabber_id = Some(42);
        s_reset.player.reset_for_town_return();
        assert_eq!(s_reset.player.grabbed_timer, 0.0);
        assert_eq!(s_reset.player.grabber_id, None);
    }

    #[test]
    fn defeating_penril_triggers_silhouette_chunks_and_victory_flow() {
        let mut s = create_state(&CreateStateOptions {
            stage: Some("sunderlandpoison"),
            seed: Some(20260915),
            cell: Some(2), // (2,0) boss cell
            ..Default::default()
        });
        assert_eq!(s.cell, s.dungeon.as_ref().expect("dungeon").boss);

        let b_idx = s
            .enemies
            .iter()
            .position(|e| e.kind == "penrilBoss")
            .expect("penrilBoss in boss room");
        let px = s.player.x;
        combat::damage_enemy(&mut s, b_idx, 9999.0, 0.0, px, &Default::default());

        assert!(
            s.effects.iter().any(|ef| ef.kind == "bossrays"),
            "killing penrilBoss must emit bossrays effect"
        );

        let mut saw_silhouette = false;
        let mut saw_deathburst = false;
        for _ in 0..320 {
            step(&mut s, &Input::default(), Some(DT));
            if s.enemies
                .iter()
                .any(|e| e.kind == "penrilBoss" && e.silhouette)
            {
                saw_silhouette = true;
            }
            if s.effects
                .iter()
                .any(|ef| ef.kind == "deathburst" && ef.enemy_type == "penrilBoss")
            {
                saw_deathburst = true;
            }
            if s.victory {
                break;
            }
        }
        assert!(
            saw_silhouette,
            "penrilBoss death must play white silhouette phase"
        );
        assert!(
            saw_deathburst,
            "penrilBoss death must emit deathburst chunks & soul orb"
        );
        assert!(
            s.victory,
            "defeating penrilBoss must complete boss defeat flow into victory"
        );
        assert!(
            s.enemies.iter().all(|e| e.dead),
            "remaining guards must be cleared when penrilBoss is defeated"
        );
    }

    #[test]
    fn room_transition_clears_poison_curse_and_grab_statuses() {
        let mut s = create_state(&CreateStateOptions {
            stage: Some("sunderlandpoison"),
            difficulty: StageDifficulty::Normal,
            ..Default::default()
        });
        s.player.poison_timer = 4.5;
        s.player.poison_tick_timer = 0.4;
        s.player.poison_swamp_check_timer = 0.25;
        s.player.poison_swamp_attempts = 1;
        s.player.curse_timer = 3.8;
        s.player.grabbed_timer = 0.9;
        s.player.grabber_id = Some(99);
        s.player.grab_tick_timer = 0.15;

        crate::dungeon::enter_cell(&mut s, "E");

        assert_eq!(
            s.player.poison_timer, 0.0,
            "entering a new room must clear residual poison_timer"
        );
        assert_eq!(
            s.player.poison_tick_timer, 0.0,
            "entering a new room must clear residual poison_tick_timer"
        );
        assert_eq!(
            s.player.poison_swamp_check_timer, 0.0,
            "entering a new room must clear poison_swamp_check_timer"
        );
        assert_eq!(
            s.player.poison_swamp_attempts, 0,
            "entering a new room must clear poison_swamp_attempts"
        );
        assert_eq!(
            s.player.curse_timer, 0.0,
            "entering a new room must clear residual curse_timer"
        );
        assert_eq!(
            s.player.grabbed_timer, 0.0,
            "entering a new room must clear residual grabbed_timer"
        );
        assert_eq!(s.player.grabber_id, None);
        assert_eq!(s.player.grab_tick_timer, 0.0);
    }

    #[test]
    fn test_sunderlandpoison_poison_flower_tall_grass_non_blocking_clearance_and_hit_sway() {
        let init = create_state(&CreateStateOptions {
            stage: Some("sunderlandpoison"),
            seed: Some(20260915),
            ..Default::default()
        });
        let dun = init.dungeon.as_ref().expect("sunderlandpoison dungeon");
        let boss_cell = dun
            .cells
            .iter()
            .position(|c| c.col == 2 && c.row == 0)
            .expect("boss cell (2,0)");

        let mut s = create_state(&CreateStateOptions {
            stage: Some("sunderlandpoison"),
            seed: Some(20260915),
            cell: Some(boss_cell),
            ..Default::default()
        });
        s.intro_t = None;
        s.enemies.clear();
        // Keep an enemy far away so boss-room victory lock never triggers during this test
        let keeper = enemy::create_enemy(&mut s, "goblinBlue", 40.0, 0.0, Some(8), None);
        s.enemies.push(keeper);

        // 1. Boss room must contain native red-purple tall flowers (`poisonFlower`)
        let flower_indices: Vec<usize> = s
            .props
            .iter()
            .enumerate()
            .filter(|(_, p)| p.piece == "poisonFlower" && !p.gone)
            .map(|(i, _)| i)
            .collect();
        assert!(
            flower_indices.len() >= 4,
            "sunderlandpoison boss room must place at least 4 poisonFlower props, found {}",
            flower_indices.len()
        );
        assert!(
            crate::dungeon::prop_art_size("poisonFlower", None).is_some(),
            "poisonFlower must declare art size for door clearance checks"
        );
        for &idx in &flower_indices {
            let p = &s.props[idx];
            assert!(!p.solid, "poisonFlower must not be solid");
            assert!(
                crate::dungeon::prop_obstacle(p, None).is_none(),
                "poisonFlower must not produce a walk obstacle"
            );
        }

        // 2. Player walks straight through a poisonFlower without being blocked
        let target_idx = flower_indices[0];
        let fx = s.props[target_idx].x;
        let fz = s.props[target_idx].z;
        s.player.x = fx - 50.0;
        s.player.z = fz;
        s.player.y = ARENA_GROUND_Y;
        s.player.on_ground = true;
        let walk_right = Input {
            right: true,
            ..Default::default()
        };
        for _ in 0..55 {
            step(&mut s, &walk_right, Some(DT));
        }
        assert!(
            s.player.x > fx + 20.0,
            "player must walk freely through poisonFlower at x={fx:.1}, ended at x={:.1}",
            s.player.x
        );

        // 3. Monster also moves through poisonFlower without being blocked
        let mob_idx = s.enemies.len();
        let mob = enemy::create_enemy(&mut s, "lugaru", fx - 45.0, fz, Some(8), None);
        s.enemies.push(mob);
        s.player.x = fx + 220.0;
        s.player.z = fz;
        for _ in 0..90 {
            step(&mut s, &Input::default(), Some(DT));
            if s.enemies[mob_idx].x > fx + 5.0 {
                break;
            }
        }
        assert!(
            s.enemies[mob_idx].x > fx,
            "enemy must walk freely through poisonFlower at x={fx:.1}, ended at x={:.1}",
            s.enemies[mob_idx].x
        );

        // 4. Attacking near a poisonFlower triggers sway (`hit_t > 0`) and leaf debris burst
        s.enemies.truncate(1);
        s.effects.clear();
        s.props[target_idx].hit_t = 0.0;
        s.player.x = fx - 24.0;
        s.player.z = fz;
        s.player.facing = 1;
        s.player.attack_timer = 0.0;
        s.player.attack_cooldown = 0.0;
        s.player.hurt_timer = 0.0;
        let atk = Input {
            attack: true,
            ..Default::default()
        };
        step(&mut s, &atk, Some(DT));
        for _ in 0..12 {
            step(&mut s, &Input::default(), Some(DT));
            if s.props[target_idx].hit_t > 0.0 {
                break;
            }
        }
        assert!(
            s.props[target_idx].hit_t > 0.0,
            "attacking poisonFlower must trigger tall-grass sway (hit_t > 0)"
        );
        assert!(
            s.effects.iter().any(|e| e.kind == "leaf_debris"),
            "attacking poisonFlower must emit flying leaf debris"
        );
    }
}
