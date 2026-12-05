//! Player movement, normal attack combo, skill casting, channels, and buffs (`src/core.js`).

use crate::combat::{
    advance_ahead, attack_box, attack_box_facing, block_props_coords, body_box, boxes_overlap,
    damage_enemy, heal_player, hit_time, push_banner, spawn_field, spawn_shot,
    stop_at_horizontal_prop, swing_props, update_stance_drain, DamageEnemyOptions,
};
use crate::constants::*;
use crate::dungeon::{room_left, room_right};
use crate::enemy::floor_distance;
use crate::tables::*;
use crate::types::*;

fn clear_triple_slash_cmd(player: &mut Player) {
    player.triple_slash_cmd_timer = 0.0;
    player.triple_slash_cmd_dir = 0;
}

fn advance_cross_slash_x(state: &mut State, advance_dist: f64, walk_left: f64, walk_right: f64) {
    let origin = state.player.cast_origin_x.unwrap_or(state.player.x);
    let target_x =
        (origin + f64::from(state.player.facing) * advance_dist).clamp(walk_left, walk_right);
    let fp = (state.player.walk_width, state.player.walk_depth);
    state.player.x =
        stop_at_horizontal_prop(state, state.player.x, state.player.z, Some(fp), target_x);
}

pub fn buff_by_id(buff_id: &str) -> Option<&'static SkillBuffSpec> {
    for spec in TABLES.skills.values() {
        if let Some(ref buff) = spec.buff {
            if buff.id == buff_id {
                return Some(buff);
            }
        }
    }
    None
}

pub fn buff_scale(player: &Player, field: &str) -> f64 {
    let mut scale = 1.0;
    for (id, &rem) in &player.buffs {
        if rem <= 0.0 {
            continue;
        }
        let Some(buff) = buff_by_id(id) else {
            continue;
        };
        let val = match field {
            "attackSpeed" => buff.attack_speed,
            "attackPower" => buff.attack_power,
            "moveSpeed" => buff.move_speed,
            "cooldownScale" => buff.cooldown_scale,
            "hitRecovery" => buff.hit_recovery,
            _ => None,
        };
        if let Some(v) = val {
            if v != 0.0 {
                scale *= v;
            }
        }
    }
    scale
}

pub fn buff_sum(player: &Player, field: &str) -> f64 {
    let mut total = 0.0;
    for (id, &rem) in &player.buffs {
        if rem <= 0.0 {
            continue;
        }
        let Some(buff) = buff_by_id(id) else {
            continue;
        };
        if field == "accuracy" {
            if let Some(v) = buff.accuracy {
                total += v;
            }
        }
    }
    total
}

pub fn attack_speed_of(player: &Player) -> f64 {
    let speed = player.attack_speed;
    if !speed.is_finite() || speed <= 0.0 {
        return PLAYER_ATTACK_SPEED;
    }
    let eq_spd = if player.equip_speed_mult.is_finite() && player.equip_speed_mult > 0.0 {
        player.equip_speed_mult
    } else {
        1.0
    };
    let base = (speed * eq_spd).clamp(MIN_ATTACK_SPEED, MAX_ATTACK_SPEED);
    (base * buff_scale(player, "attackSpeed")).min(MAX_ATTACK_SPEED)
}

pub fn swing_duration(player: &Player) -> f64 {
    PLAYER_ATTACK_DURATION / attack_speed_of(player)
}

fn capture_swing_direction(state: &mut State, heading: Option<f64>) {
    let facing = state.player.facing;
    state.player.swing_direction = if let Some(heading) = heading {
        let horizontal = heading.sin();
        let facing = if horizontal > 1e-6 {
            1
        } else if horizontal < -1e-6 {
            -1
        } else {
            facing
        };
        SwingDirection::Training3D {
            heading,
            facing,
            forest_combo: state.player.on_ground && state.stage_id == crate::training::STAGE_ID,
        }
    } else {
        SwingDirection::Campaign
    };
}

fn swing_reaches_in_3d(player: &Player, enemy: &Enemy, heading: f64) -> bool {
    const SWING_HALF_WIDTH: f64 = 24.0;

    // Measure the target against the forward swing in world x/depth coordinates.
    let (sin, cos) = heading.sin_cos();
    let dx = enemy.x - player.x;
    let dz = enemy.z - player.z;
    let forward = dx * sin + dz * cos;
    let side = (dx * cos - dz * sin).abs();
    let beyond_tip = (forward - PLAYER_ATTACK_REACH).max(0.0);
    let beyond_side = (side - SWING_HALF_WIDTH).max(0.0);
    forward > 0.0 && beyond_tip.hypot(beyond_side) < enemy.width / 2.0
}

pub fn channel_tick(state: &mut State, skill: &SkillSpec) {
    let Some(ref channel) = skill.channel else {
        return;
    };
    let boxed = attack_box(&state.player, skill.reach, skill.height_pad, None);
    let damage = ((channel.tick_damage
        + f64::from(state.player.level - 1) * channel.tick_growth
        + state.player.attack_bonus)
        * state.player.skill_power
        * buff_scale(&state.player, "attackPower")
        + 0.5)
        .floor();
    let depth_reach = skill.depth_reach.unwrap_or(DEPTH_REACH_MELEE);
    let pz = state.player.z;
    let px = state.player.x;
    let count = state.enemies.len();
    for e_idx in 0..count {
        if state.enemies[e_idx].dead {
            continue;
        }
        if !in_reach_of(state.enemies[e_idx].z, pz, depth_reach) {
            continue;
        }
        let eb = body_box(
            state.enemies[e_idx].x,
            state.enemies[e_idx].y,
            state.enemies[e_idx].width,
            state.enemies[e_idx].height,
        );
        if !boxes_overlap(boxed, eb) {
            continue;
        }
        let opts = DamageEnemyOptions {
            stun: channel.tick,
            ..Default::default()
        };
        damage_enemy(state, e_idx, damage, 0.0, px, &opts);
    }
}

pub fn channel_pull(state: &mut State, skill: &SkillSpec, dt: f64) {
    let Some(ref channel) = skill.channel else {
        return;
    };
    let boxed = attack_box(&state.player, skill.reach, skill.height_pad, None);
    let step = channel.pull * dt;
    let depth_reach = skill.depth_reach.unwrap_or(DEPTH_REACH_MELEE);
    let px = state.player.x;
    let pz = state.player.z;
    let count = state.enemies.len();
    for e_idx in 0..count {
        if state.enemies[e_idx].dead || state.enemies[e_idx].super_armor {
            continue;
        }
        if !in_reach_of(state.enemies[e_idx].z, pz, depth_reach) {
            continue;
        }
        let eb = body_box(
            state.enemies[e_idx].x,
            state.enemies[e_idx].y,
            state.enemies[e_idx].width,
            state.enemies[e_idx].height,
        );
        if !boxes_overlap(boxed, eb) {
            continue;
        }
        let ex = state.enemies[e_idx].x;
        let ez = state.enemies[e_idx].z;
        let ew = state.enemies[e_idx].width;
        let gap = px - ex;
        let distance = gap.abs() - channel.stop_at;
        if distance <= 0.0 {
            continue;
        }
        let dir = if gap < 0.0 { -1.0 } else { 1.0 };
        let pulled_x = ex + dir * distance.min(step);
        let clamped_x = stop_at_horizontal_prop(state, ex, ez, Some((ew, ew)), pulled_x);
        state.enemies[e_idx].x = clamped_x;
        state.enemies[e_idx].vx = 0.0;
    }
}

pub fn apply_skill_hit(
    state: &mut State,
    enemy_idx: usize,
    damage: f64,
    skill: &SkillSpec,
    hit_index: usize,
    source: Option<(f64, i32)>,
) {
    let mut opts = DamageEnemyOptions::default();
    let hits = skill.hits.unwrap_or(1).max(1);
    let last_hit = hit_index == hits - 1;
    if skill.id == "tripleSlash" && state.player.triple_slash_stage == 0 {
        opts.launch = -260.0;
    }

    if let Some(ref grab) = skill.grab {
        if hit_index == 0 {
            opts.grabbed = grab.hold;
            opts.ignore_super_armor = true;
        } else if last_hit {
            opts.knockdown = grab.slam_knockdown;
            opts.ignore_super_armor = true;
        }
    } else if skill.juggle && skill.launch != 0.0 {
        opts.launch = skill.launch;
        opts.juggle = true;
    } else if skill.knockdown > 0.0 && last_hit {
        let ok = match skill.knockdown_chance {
            None => true,
            Some(ch) => crate::next_random(state) < ch,
        };
        if ok {
            opts.knockdown = skill.knockdown;
        }
    }
    if skill.stun > 0.0 {
        opts.stun = skill.stun;
    }
    let was_airborne = !state.enemies[enemy_idx].on_ground;
    opts.hit_stop = skill_hit_stop(&skill.id, hit_index);
    if let Some((_, facing)) = source {
        opts.knockback_direction = Some(facing);
    }
    let src_x = source.map(|(x, _)| x).unwrap_or(state.player.x);
    let applied = damage_enemy(state, enemy_idx, damage, skill.knockback_x, src_x, &opts);
    if skill.drain > 0.0 && applied > 0 {
        let heal = ((damage * skill.drain) + 0.5).floor();
        heal_player(state, heal);
    }
    if skill.id == "crossSlash" && applied > 0 && !state.enemies[enemy_idx].dead {
        let bleed_proc = hit_index >= 2 || crate::next_random(state) < 0.45;
        if bleed_proc {
            state.enemies[enemy_idx].bleed = Some(EnemyBleed {
                damage: (damage * 0.22).max(2.0).floor(),
                remaining: 3.0,
                timer: 0.5,
                interval: 0.5,
            });
        }
    }
    if !state.enemies[enemy_idx].dead && was_airborne {
        state.stats.air_hits += 1;
        state.player.air_hit_timer = 0.6;
    }
}

pub fn update_player(
    state: &mut State,
    input: &Input,
    dt: f64,
    previous_position: &mut [f64; 3],
) -> bool {
    if state.player.dead {
        return false;
    }
    let was_on_ground = state.player.on_ground;
    let ground_move = input.ground_move.map(|[x, z]| {
        let length = x.hypot(z).max(1.0);
        [x / length, z / length]
    });
    let movement_held = input.left
        || input.right
        || input.up
        || input.down
        || ground_move.is_some_and(|[x, z]| x != 0.0 || z != 0.0);
    if input.attack
        && state.player.attack_timer > 0.0
        && state.player.skill_timer <= 0.0
        && state.player.hurt_timer <= 0.0
    {
        state.player.attack_buffer = PLAYER_ATTACK_BUFFER;
    } else if state.player.attack_buffer > 0.0 {
        state.player.attack_buffer = (state.player.attack_buffer - dt).max(0.0);
    }
    if state.player.jump_buffer > 0.0 {
        state.player.jump_buffer = (state.player.jump_buffer - dt).max(0.0);
    }

    if state.player.freeze_timer > 0.0 {
        let mash = movement_held || input.attack || input.jump;
        let decay = if mash { dt * 2.5 } else { dt };
        state.player.freeze_timer = (state.player.freeze_timer - decay).max(0.0);
    }
    if state.player.stun_timer > 0.0 {
        let mash = movement_held || input.attack || input.jump;
        let decay = if mash { dt * 2.2 } else { dt };
        state.player.stun_timer = (state.player.stun_timer - decay).max(0.0);
    }
    if state.player.curse_timer > 0.0 {
        state.player.curse_timer = (state.player.curse_timer - dt).max(0.0);
    }
    if state.player.poison_timer > 0.0 {
        state.player.poison_timer = (state.player.poison_timer - dt).max(0.0);
        state.player.poison_tick_timer -= dt;
        if state.player.poison_tick_timer <= 0.0 {
            state.player.poison_tick_timer += crate::combat::POISON_TICK_INTERVAL_SEC;
            crate::combat::apply_poison_tick_damage(state, crate::combat::POISON_TICK_DAMAGE);
            if state.player.dead {
                return false;
            }
        }
        if state.player.poison_timer <= 0.0 {
            state.player.poison_tick_timer = 0.0;
        }
    }

    if state.player.grabbed_timer > 0.0 {
        let grabber_alive = state.player.grabber_id.is_some_and(|gid| {
            state.enemies.iter().any(|e| {
                e.id == gid && !e.dead && e.attack_timer > 0.0 && e.attack_kind == "penril_bite"
            })
        });
        if !grabber_alive || crate::combat::run_cleared(state) {
            crate::combat::release_player_grab(state);
        } else {
            let mash =
                input.left || input.right || input.up || input.down || input.attack || input.jump;
            let decay = if mash {
                dt * crate::combat::PENRIL_BITE_MASH_SPEEDUP
            } else {
                dt
            };
            state.player.grabbed_timer = (state.player.grabbed_timer - decay).max(0.0);
            state.player.vx = 0.0;
            state.player.vz = 0.0;
            state.player.vy = 0.0;
            state.player.y = ARENA_GROUND_Y;
            state.player.on_ground = true;
            if state.player.grabbed_timer > 0.0 {
                state.player.grab_tick_timer -= dt;
                if state.player.grab_tick_timer <= 0.0 {
                    state.player.grab_tick_timer += crate::combat::PENRIL_BITE_TICK_INTERVAL_SEC;
                    crate::combat::apply_bite_tick_damage(
                        state,
                        crate::combat::PENRIL_BITE_TICK_DAMAGE,
                    );
                    if state.player.dead {
                        return false;
                    }
                    crate::combat::apply_poison(state, crate::combat::POISON_DURATION_SEC);
                }
            } else {
                let gid = state.player.grabber_id;
                let cd_mult = state.difficulty.cooldown_mult();
                crate::combat::release_player_grab(state);
                state.player.invuln = state.player.invuln.max(0.45);
                if let Some(gid) = gid {
                    if let Some(grabber) = state.enemies.iter_mut().find(|e| e.id == gid) {
                        crate::enemy::end_penril_bite(grabber, cd_mult);
                    }
                }
            }
        }
    }

    let direction = i32::from(input.right) - i32::from(input.left);
    let was_hurt = state.player.hurt_timer > 0.0;
    let was_frozen = state.player.freeze_timer > 0.0
        || state.player.stun_timer > 0.0
        || state.player.grabbed_timer > 0.0;
    let rooted =
        state.player.attack_timer > 0.0 || state.player.skill_timer > 0.0 || was_hurt || was_frozen;

    // Classic DNF double-tap dash (`←←` / `→→`) vs single-press walk.
    // Supports event-latched tap counts (so sub-frame release+repress never drops),
    // turnaround double-taps (facing updates before exit check), and tap-1 buffering
    // while rooted / in hit-stop.
    const DASH_TAP_WINDOW: f64 = 0.28;
    const TRIPLE_SLASH_CMD_WINDOW: f64 = 0.35;
    if state.player.triple_slash_cmd_timer > 0.0 {
        state.player.triple_slash_cmd_timer = (state.player.triple_slash_cmd_timer - dt).max(0.0);
        if state.player.triple_slash_cmd_timer <= 0.0 {
            clear_triple_slash_cmd(&mut state.player);
        }
    }
    if was_hurt || was_frozen {
        clear_triple_slash_cmd(&mut state.player);
    }
    let left_taps = input
        .tap_left
        .max(u8::from(input.left && !state.player.prev_left));
    let right_taps = input
        .tap_right
        .max(u8::from(input.right && !state.player.prev_right));
    let released_left = !input.left && state.player.prev_left;
    let released_right = !input.right && state.player.prev_right;
    state.player.prev_left = input.left;
    state.player.prev_right = input.right;

    // Decay the tap window once the armed key is released (or after a generous hold ceiling)
    if state.player.dash_tap_timer > 0.0 {
        let holding_armed = (state.player.dash_tap_dir == -1 && input.left)
            || (state.player.dash_tap_dir == 1 && input.right);
        let decay = if holding_armed { dt * 0.5 } else { dt };
        state.player.dash_tap_timer = (state.player.dash_tap_timer - decay).max(0.0);
        if state.player.dash_tap_timer <= 0.0 {
            state.player.dash_tap_dir = 0;
        }
    }
    // Refresh a clean 0.28s window upon releasing tap 1 so deliberate taps feel responsive
    if (released_left && state.player.dash_tap_dir == -1 && state.player.dash_tap_timer > 0.0)
        || (released_right && state.player.dash_tap_dir == 1 && state.player.dash_tap_timer > 0.0)
    {
        state.player.dash_tap_timer = DASH_TAP_WINDOW;
    }

    let (fresh_dir, fresh_count) = if right_taps > 0 && left_taps == 0 {
        (1, right_taps)
    } else if left_taps > 0 && right_taps == 0 {
        (-1, left_taps)
    } else {
        (0, 0)
    };

    if fresh_dir != 0 {
        let double_in_frame = fresh_count >= 2;
        let matches_armed =
            state.player.dash_tap_timer > 0.0 && state.player.dash_tap_dir == fresh_dir;
        if !rooted && (double_in_frame || matches_armed) {
            state.player.dashing = true;
            state.player.facing = fresh_dir;
            state.player.dash_tap_timer = 0.0;
            state.player.dash_tap_dir = 0;
            state.player.triple_slash_cmd_dir = fresh_dir;
            state.player.triple_slash_cmd_timer = TRIPLE_SLASH_CMD_WINDOW;
        } else {
            if !was_hurt
                && !was_frozen
                && state.player.skill_timer <= 0.0
                && (double_in_frame || matches_armed)
            {
                state.player.triple_slash_cmd_dir = fresh_dir;
                state.player.triple_slash_cmd_timer = TRIPLE_SLASH_CMD_WINDOW;
            } else if state.player.triple_slash_cmd_dir != 0
                && fresh_dir != state.player.triple_slash_cmd_dir
            {
                clear_triple_slash_cmd(&mut state.player);
            }
            // Even when rooted, arm tap 1 so tapping again right after recovery starts dashing.
            state.player.dash_tap_dir = fresh_dir;
            state.player.dash_tap_timer = DASH_TAP_WINDOW;
        }
    }

    // Update facing BEFORE checking dash exit so turnaround double-taps are not cancelled on frame 1.
    let effective_dir = if direction != 0 {
        direction
    } else if state.player.dashing && fresh_dir != 0 {
        fresh_dir
    } else {
        0
    };
    if effective_dir != 0
        && state.player.triple_slash_cmd_dir != 0
        && effective_dir != state.player.triple_slash_cmd_dir
    {
        clear_triple_slash_cmd(&mut state.player);
    }
    if effective_dir != 0 && state.player.skill_timer <= 0.0 && !was_frozen {
        // If already dashing and the player reverses direction without double-tapping, exit dash.
        if state.player.dashing && effective_dir != state.player.facing {
            state.player.dashing = false;
        }
        state.player.facing = effective_dir;
    }
    if rooted
        || effective_dir == 0
        || (state.player.dashing && effective_dir != state.player.facing)
    {
        state.player.dashing = false;
    }

    let active_spec = state
        .player
        .skill_id
        .as_deref()
        .and_then(|id| TABLES.skills.get(id));
    let dashing = state.player.skill_timer > 0.0 && active_spec.is_some_and(|s| s.dash > 0.0);
    let leaping = state.player.skill_timer > 0.0
        && active_spec.is_some_and(|s| s.leap > 0.0)
        && !state.player.on_ground;
    let diving_down = state.player.skill_timer > 0.0
        && active_spec.is_some_and(|s| s.dive > 0.0)
        && !state.player.on_ground;

    let backstepping =
        state.player.skill_timer > 0.0 && state.player.skill_id.as_deref() == Some("backstep");

    let in_poison_swamp = crate::dungeon::player_in_poison_swamp(state);
    if in_poison_swamp {
        state.player.poison_swamp_check_timer += dt;
        if state.player.poison_swamp_check_timer >= crate::combat::POISON_SWAMP_CHECK_INTERVAL_SEC {
            state.player.poison_swamp_check_timer -= crate::combat::POISON_SWAMP_CHECK_INTERVAL_SEC;
            state.player.poison_swamp_attempts =
                state.player.poison_swamp_attempts.saturating_add(1);
            if state.player.poison_swamp_attempts >= 2
                || crate::next_random(state) < crate::combat::POISON_SWAMP_PROC_CHANCE
            {
                crate::combat::apply_poison(state, crate::combat::POISON_DURATION_SEC);
                state.player.poison_swamp_attempts = 0;
            }
        }
    } else {
        state.player.poison_swamp_check_timer = 0.0;
        state.player.poison_swamp_attempts = 0;
    }

    let depth_direction = i32::from(input.up) - i32::from(input.down);
    let carrying = rooted && !dashing && !leaping && !diving_down && !backstepping;
    if carrying {
        state.player.vx *= 0.25;
        state.player.vz *= 0.25;
    } else if !rooted {
        let dash_mult = if state.player.dashing { 1.55 } else { 1.0 };
        let swamp_mult = if in_poison_swamp {
            crate::combat::POISON_SWAMP_SLOW_MULT
        } else {
            1.0
        };
        let move_scale = buff_scale(&state.player, "moveSpeed") * dash_mult * swamp_mult;
        if let Some([x, z]) = ground_move {
            state.player.vx = x * PHYSICS_MOVE_SPEED * move_scale;
            state.player.vz = z * PHYSICS_MOVE_SPEED * move_scale;
            if x != 0.0 || z != 0.0 {
                if input.ground_aim.is_none() {
                    state.player.heading = x.atan2(z);
                }
                if x.abs() > 1e-6 {
                    state.player.facing = if x > 0.0 { 1 } else { -1 };
                }
            }
        } else {
            state.player.vx = f64::from(effective_dir) * PHYSICS_MOVE_SPEED * move_scale;
            state.player.vz = f64::from(depth_direction) * depth_speed() * move_scale;
        }
    }

    if (input.jump || state.player.jump_buffer > 0.0) && state.player.on_ground && !rooted {
        state.player.vy = PHYSICS_JUMP_VELOCITY;
        state.player.on_ground = false;
        state.player.jump_buffer = 0.0;
        crate::push_sound(state, "playerJump", state.player.x, state.player.z);
    }

    if !state.player.on_ground {
        let leap_gravity = if leaping {
            active_spec
                .and_then(|s| s.leap_gravity)
                .unwrap_or(PHYSICS_GRAVITY)
        } else {
            PHYSICS_GRAVITY
        };
        state.player.vy = (state.player.vy + leap_gravity * dt).min(PHYSICS_MAX_FALL_SPEED);
        if state.player.skill_timer > 0.0 {
            if let Some(spec) = active_spec {
                if spec.dive > 0.0 {
                    state.player.vy = state.player.vy.max(spec.dive);
                    if spec.dive_forward == 0.0 {
                        state.player.vx = 0.0;
                        state.player.vz = 0.0;
                    } else if state.player.vx == 0.0 {
                        state.player.vx = f64::from(state.player.facing) * spec.dive_forward;
                    }
                }
            }
        }
    }

    state.player.x += state.player.vx * dt;
    state.player.y += state.player.vy * dt;
    state.player.z += state.player.vz * dt;

    if state.player.y >= ARENA_GROUND_Y {
        state.player.y = ARENA_GROUND_Y;
        state.player.vy = 0.0;
        state.player.on_ground = true;
        if state.player.skill_timer > 0.0 && active_spec.is_some_and(|s| s.dive > 0.0) {
            state.player.vx = 0.0;
        }
        if !was_on_ground {
            crate::push_sound(state, "playerLand", state.player.x, state.player.z);
        }
    }

    let half_walk_width = state.player.walk_width / 2.0;
    let walk_left = room_left(state) + half_walk_width;
    let walk_right = room_right(state) - half_walk_width;
    state.player.x = state.player.x.clamp(walk_left, walk_right);
    let walk_depth = band_depth(state.band_back_y);
    state.player.z = state.player.z.clamp(0.0, walk_depth);
    if !rooted && state.player.on_ground {
        if (state.player.x == walk_left && state.player.vx < 0.0)
            || (state.player.x == walk_right && state.player.vx > 0.0)
        {
            state.player.vx = 0.0;
        }
        if (state.player.z == 0.0 && state.player.vz < 0.0)
            || (state.player.z == walk_depth && state.player.vz > 0.0)
        {
            state.player.vz = 0.0;
        }
    }

    {
        let mut px = state.player.x;
        let mut pz = state.player.z;
        let mut vx = state.player.vx;
        let mut vz = state.player.vz;
        let fp = (state.player.walk_width, state.player.walk_depth);
        block_props_coords(state, &mut px, &mut pz, &mut vx, &mut vz, Some(fp));
        state.player.x = px;
        state.player.z = pz;
        state.player.vx = vx;
        state.player.vz = vz;
    }

    if let Some([target_x, target_z]) = input.ground_aim {
        let x = target_x - state.player.x;
        let z = target_z - state.player.z;
        if x != 0.0 || z != 0.0 {
            state.player.heading = x.atan2(z);
        }
    }

    let moving = state.player.vx.abs() > 1.0 || state.player.vz.abs() > 1.0;
    if state.player.on_ground && !rooted && moving {
        state.player.step_timer -= dt;
        if state.player.step_timer <= 0.0 {
            crate::push_sound(state, "playerStep", state.player.x, state.player.z);
            state.player.step_timer = 0.3;
        }
    } else {
        state.player.step_timer = 0.0;
    }

    state.player.attack_cooldown = (state.player.attack_cooldown - dt).max(0.0);
    state.player.invuln = (state.player.invuln - dt).max(0.0);
    state.player.solid_invuln = (state.player.solid_invuln - dt).max(0.0);
    state.player.hurt_timer = (state.player.hurt_timer - dt).max(0.0);
    state.player.combo_timer = (state.player.combo_timer - dt).max(0.0);
    state.player.air_hit_timer = (state.player.air_hit_timer - dt).max(0.0);
    for val in state.player.buffs.values_mut() {
        *val = (*val - dt).max(0.0);
    }
    state.player.buff_icon_timer = (state.player.buff_icon_timer - dt).max(0.0);
    update_stance_drain(state, dt);
    if state.player.dead {
        return false;
    }
    if state.player.combo_timer == 0.0 {
        state.player.combo_index = 0;
    }
    state.player.mp = (state.player.mp + state.player.mp_regen * dt).min(state.player.max_mp);

    let cooldown_scale = buff_scale(&state.player, "cooldownScale");
    for cd in state.player.skill_cooldowns.values_mut() {
        *cd = (*cd - dt * cooldown_scale).max(0.0);
    }
    for cd in &mut state.player.consumable_cooldowns {
        *cd = (*cd - dt).max(0.0);
    }
    if was_hurt {
        return false;
    }

    let attack_recovering = state.player.attack_timer > 0.0
        && state.player.attack_duration - state.player.attack_timer
            >= PLAYER_ATTACK_ACTIVE_TO * state.player.attack_duration;
    let can_cast_window =
        state.player.skill_timer <= 0.0 && (state.player.attack_timer <= 0.0 || attack_recovering);

    let silver_fall_spec = TABLES.skills.get("silverFall");
    let wants_air_dive = (input.skill_pressed("silverFall") || input.skill_pressed("upSlash"))
        && !state.player.on_ground
        && can_cast_window
        && state
            .player
            .skill_cooldowns
            .get("silverFall")
            .copied()
            .unwrap_or(0.0)
            <= 0.0
        && silver_fall_spec.is_some_and(|s| state.player.mp >= s.mp);

    let sword_up = state.player.buffs.get("hellbenter").copied().unwrap_or(0.0) > 0.0;
    let sword_due = !sword_up && state.player.hellbenter_tier > 0;
    let hellbenter_move = if sword_up || sword_due {
        "hellbenterSlam"
    } else {
        "hellbenter"
    };
    let wants_hellbenter = (input.skill_pressed("hellbenter") || sword_due)
        && can_cast_window
        && state
            .player
            .skill_cooldowns
            .get(hellbenter_move)
            .copied()
            .unwrap_or(0.0)
            <= 0.0
        && TABLES
            .skills
            .get(hellbenter_move)
            .is_some_and(|s| state.player.mp >= s.mp);

    if state.player.triple_slash_window > 0.0 {
        state.player.triple_slash_window = (state.player.triple_slash_window - dt).max(0.0);
        if state.player.triple_slash_window <= 0.0 && state.player.triple_slash_stage > 0 {
            state.player.triple_slash_stage = 0;
            if let Some(ts) = TABLES.skills.get("tripleSlash") {
                state
                    .player
                    .skill_cooldowns
                    .insert("tripleSlash".to_string(), ts.cooldown);
            }
        }
    }

    // Buffer rapid Triple Slash presses (quickbar or `Z`) during active dash so follow-up hits never drop
    let triple_chain_input = input.skill_pressed("tripleSlash") || input.command_z;
    if state.player.skill_id.as_deref() == Some("tripleSlash")
        && state.player.triple_slash_stage > 0
        && state.player.triple_slash_stage < 3
        && triple_chain_input
        && state.player.skill_timer <= 0.26
    {
        state.skill_buffer = Some(SkillBuffer {
            id: "tripleSlash".to_string(),
            ttl: 0.25,
        });
    }

    // Backstep (`后跳`): triggered by quickbar slot OR classic `↓ + C`, cancels normal attack recovery!
    let wants_backstep = (input.skill_pressed("backstep") || (input.down && input.jump))
        && state.player.on_ground
        && state.player.skill_timer <= 0.0
        && state
            .player
            .skill_cooldowns
            .get("backstep")
            .copied()
            .unwrap_or(0.0)
            <= 0.0;

    // Triple Slash (`三段斩`) manual chain follow-up (hits 2 and 3, allowing turn between hits)
    let wants_triple_followup = state.player.triple_slash_stage > 0
        && state.player.triple_slash_stage < 3
        && state.player.triple_slash_window > 0.0
        && state.player.skill_timer <= 0.18
        && (triple_chain_input
            || state
                .skill_buffer
                .as_ref()
                .is_some_and(|b| b.id == "tripleSlash"));

    // Triple Slash (`三段斩`) command input: dashing + `Z`, or `→→Z` / `←←Z` within 0.35s of 2nd tap
    let triple_slash_spec = TABLES.skills.get("tripleSlash");
    let triple_cmd_ready = (state.player.triple_slash_cmd_timer > 0.0
        && state.player.triple_slash_cmd_dir != 0)
        || state.player.dashing;
    let wants_triple_cmd = input.command_z
        && triple_cmd_ready
        && state.player.triple_slash_stage == 0
        && state.player.on_ground
        && can_cast_window
        && state
            .player
            .skill_cooldowns
            .get("tripleSlash")
            .copied()
            .unwrap_or(0.0)
            <= 0.0
        && triple_slash_spec.is_some_and(|s| state.player.mp >= s.mp);

    let cast_skill: Option<String> = if wants_backstep {
        Some("backstep".to_string())
    } else if wants_triple_followup {
        if input.left {
            state.player.facing = -1;
        } else if input.right {
            state.player.facing = 1;
        }
        let depth_nudge = i32::from(input.up) - i32::from(input.down);
        if depth_nudge != 0 {
            state.player.z =
                (state.player.z + f64::from(depth_nudge) * 18.0).clamp(0.0, walk_depth);
        }
        Some("tripleSlash".to_string())
    } else if wants_air_dive {
        Some("silverFall".to_string())
    } else if wants_triple_cmd {
        if state.player.triple_slash_cmd_dir != 0 {
            state.player.facing = state.player.triple_slash_cmd_dir;
        }
        clear_triple_slash_cmd(&mut state.player);
        Some("tripleSlash".to_string())
    } else if wants_hellbenter {
        Some(hellbenter_move.to_string())
    } else if can_cast_window {
        TABLES
            .skill_order
            .iter()
            .find(|sid| {
                let Some(spec) = TABLES.skills.get(*sid) else {
                    return false;
                };
                input.skill_pressed(sid)
                    && (!spec.ground_only || state.player.on_ground)
                    && (!spec.air_only || !state.player.on_ground)
                    && state
                        .player
                        .skill_cooldowns
                        .get(*sid)
                        .copied()
                        .unwrap_or(0.0)
                        <= 0.0
                    && state.player.mp >= spec.mp
            })
            .cloned()
    } else {
        None
    };

    if let Some(ref sid) = cast_skill {
        if let Some(skill_spec) = TABLES.skills.get(sid) {
            let stance_coming_down = skill_spec.buff.as_ref().is_some_and(|b| {
                b.toggle && state.player.buffs.get(&b.id).copied().unwrap_or(0.0) > 0.0
            });
            if !stance_coming_down && !wants_triple_followup {
                state.player.mp -= skill_spec.mp;
            }
            state.player.skill_id = Some(sid.clone());
            state.skill_buffer = None;
            crate::push_skill_sound(state, sid, state.player.x, state.player.z);
            if skill_spec.buff.is_none() && sid != "backstep" {
                state.swing_seq += 1;
                state.stats.swings += 1;
            }
            state.player.cast_origin_x = Some(state.player.x);
            state.player.skill_timer = skill_spec.duration;
            state.player.skill_hit_done = false;
            state.player.field_spawned = false;
            state.player.skill_hits_done = 0;
            state.player.wave_wheel_phase = 0;
            state.player.wave_wheel_grabbed_id = None;
            state.player.wave_wheel_elapsed = 0.0;
            state.player.wave_wheel_hits_done = 0;
            state.player.cross_slash_stage = if sid == "crossSlash" { 1 } else { 0 };
            state.player.cross_slash_key_released = false;
            state.player.cross_slash_followup_queued = false;
            state.player.silver_fall_cast_height = 0.0;
            state.player.silver_fall_landed = false;
            state.player.channel_released_at = None;
            state.player.channel_tick_at = skill_spec
                .channel
                .as_ref()
                .map(|c| c.entrance)
                .unwrap_or(0.0);
            if sid == "tripleSlash" {
                let next_stage = if wants_triple_followup {
                    state.player.triple_slash_stage + 1
                } else {
                    1
                };
                state.player.triple_slash_stage = next_stage;
                if next_stage >= 3 {
                    state.player.triple_slash_window = 0.0;
                    state
                        .player
                        .skill_cooldowns
                        .insert(sid.clone(), skill_spec.cooldown);
                } else {
                    state.player.triple_slash_window = 0.65;
                    state.player.skill_cooldowns.insert(sid.clone(), 0.0);
                }
            } else {
                state
                    .player
                    .skill_cooldowns
                    .insert(sid.clone(), skill_spec.cooldown);
            }
            if sid == "backstep" {
                state.player.vx = -f64::from(state.player.facing) * 440.0;
                state.player.vy = -295.0;
                state.player.vz = 0.0;
                state.player.on_ground = false;
            }
            if skill_spec.invuln > 0.0 {
                state.player.invuln = state.player.invuln.max(skill_spec.invuln);
                state.player.solid_invuln = state.player.solid_invuln.max(skill_spec.invuln);
            }
            state.player.attack_timer = 0.0;
            state.player.attack_hit_done = false;
            state.player.combo_timer = 0.0;
            state.player.combo_index = 0;
            state.player.attack_buffer = 0.0;
            state.player.jump_buffer = 0.0;
            state.player.leap_done = false;
            if skill_spec.dive > 0.0 && !state.player.on_ground {
                state.player.silver_fall_cast_height = (ARENA_GROUND_Y - state.player.y).max(0.0);
                state.player.silver_fall_landed = false;
                state.player.vy = state.player.vy.max(skill_spec.dive);
                if skill_spec.dive_forward != 0.0 {
                    state.player.vx = f64::from(state.player.facing) * skill_spec.dive_forward;
                } else {
                    state.player.vx = 0.0;
                    state.player.vz = 0.0;
                }
            }
        }
    } else if state.player.skill_id.as_deref() == Some("backstep")
        && !state.player.on_ground
        && (input.attack || state.player.attack_buffer > 0.0)
        && state.player.attack_timer <= 0.0
    {
        // Backstep Cutter (`后跳斩`): pressing X while airborne in backstep immediately performs a low air-slash!
        state.player.skill_timer = 0.0;
        state.player.skill_id = None;
        let dur = swing_duration(&state.player);
        let spd = attack_speed_of(&state.player);
        state.player.attack_duration = dur;
        state.player.attack_timer = dur;
        capture_swing_direction(state, ground_move.map(|_| state.player.heading));
        state.swing_seq += 1;
        state.stats.swings += 1;
        state.player.attack_cycle = dur + PLAYER_ATTACK_COOLDOWN / spd;
        state.player.attack_cooldown = state.player.attack_cycle;
        state.player.combo_index = 0;
        state.player.combo_timer = 0.0;
        state.player.attack_hit_done = false;
        state.player.attack_buffer = 0.0;
        crate::push_attack_sound(state, 0, state.player.x, state.player.z);
    } else if (input.attack || state.player.attack_buffer > 0.0)
        && state.player.attack_timer <= 0.0
        && state.player.skill_timer <= 0.0
        && (state.player.attack_cooldown <= 0.0 || state.player.combo_timer > 0.0)
    {
        let next_stage = if state.player.combo_timer > 0.0 {
            (state.player.combo_index + 1) % PLAYER_MAX_COMBO
        } else {
            0
        };
        let spd = attack_speed_of(&state.player);
        let dur = if ground_move.is_some()
            && state.player.on_ground
            && state.stage_id == crate::training::STAGE_ID
        {
            crate::training::combo_beat(next_stage).duration / spd
        } else {
            swing_duration(&state.player)
        };
        state.player.attack_duration = dur;
        state.player.attack_timer = dur;
        capture_swing_direction(state, ground_move.map(|_| state.player.heading));
        state.swing_seq += 1;
        state.stats.swings += 1;
        state.player.attack_cycle = dur + PLAYER_ATTACK_COOLDOWN / spd;
        state.player.attack_cooldown = state.player.attack_cycle;
        state.player.combo_index = next_stage;
        state.player.combo_timer = PLAYER_COMBO_WINDOW.max(dur * spd + 0.15) / spd;
        state.player.attack_hit_done = false;
        state.player.attack_buffer = 0.0;
        crate::push_attack_sound(state, next_stage, state.player.x, state.player.z);
    }

    if state.player.attack_timer > 0.0 {
        let elapsed = state.player.attack_duration - state.player.attack_timer;
        let beat = crate::training::active_combo(&state.player);
        if let Some(beat) = beat {
            crate::training::advance_combo(state, beat, elapsed, dt);
        }
        let contact = beat.map_or(PLAYER_ATTACK_ACTIVE_FROM, |beat| beat.contact);
        if !state.player.attack_hit_done
            && elapsed >= contact * state.player.attack_duration
            && elapsed <= PLAYER_ATTACK_ACTIVE_TO * state.player.attack_duration
        {
            state.player.attack_hit_done = true;
            let boxed = attack_box_facing(
                &state.player,
                PLAYER_ATTACK_REACH,
                PLAYER_ATTACK_HEIGHT_PAD,
                None,
                state.player.swing_direction.horizontal(state.player.facing),
            );
            let heading = state.player.swing_direction.heading_3d();
            if heading.is_none() {
                swing_props(state, boxed, None, None, None);
            }
            let stage = state.player.combo_index;
            let base_dmg = ATTACK_STAGE_DAMAGES.get(stage).copied().unwrap_or(8.0);
            let damage = ((base_dmg + state.player.attack_bonus + state.player.equip_attack_bonus)
                * buff_scale(&state.player, "attackPower")
                + 0.5)
                .floor();
            let player = &state.player;
            let px = player.x;
            let enemy_count = state.enemies.len();
            for e_idx in 0..enemy_count {
                let enemy = &state.enemies[e_idx];
                if enemy.dead {
                    continue;
                }
                let body = body_box(enemy.x, enemy.y, enemy.width, enemy.height);
                let hit = match heading {
                    Some(heading) => {
                        boxed.top < body.bottom
                            && boxed.bottom > body.top
                            && swing_reaches_in_3d(&state.player, enemy, heading)
                    }
                    None => {
                        in_reach_of(enemy.z, state.player.z, DEPTH_REACH_MELEE)
                            && boxes_overlap(boxed, body)
                    }
                };
                if hit {
                    let was_airborne = !enemy.on_ground;
                    let opts = DamageEnemyOptions {
                        juggle: true,
                        knockback_heading: heading,
                        knockdown: if stage == 2 { 0.6 } else { 0.0 },
                        hit_stop: HIT_STOP_STAGE.get(stage).copied().unwrap_or(0.05),
                        ..Default::default()
                    };
                    let kb = if stage == 2 { 220.0 } else { 140.0 };
                    damage_enemy(state, e_idx, damage, kb, px, &opts);
                    if !state.enemies[e_idx].dead && was_airborne {
                        state.stats.air_hits += 1;
                        state.player.air_hit_timer = 0.6;
                    }
                }
            }
        }
        state.player.attack_timer = (state.player.attack_timer - dt).max(0.0);
    }

    if state.player.skill_timer > 0.0 {
        if let Some(active_id) = state.player.skill_id.clone() {
            if active_id == "waveWheelSlasher" {
                step_wave_wheel_slasher(state, dt);
            } else if active_id == "crossSlash" {
                step_cross_slash(state, input, dt, walk_left, walk_right);
            } else if active_id == "silverFall" {
                step_silver_fall(state, dt);
            } else if let Some(active) = TABLES.skills.get(&active_id) {
                let skill_elapsed = active.duration - state.player.skill_timer;
                let hit_count = active.hits.unwrap_or(1).max(1);

                if active.leap > 0.0
                    && !state.player.leap_done
                    && state.player.on_ground
                    && skill_elapsed >= active.duration * active.leap_from.unwrap_or(0.0)
                {
                    state.player.leap_done = true;
                    state.player.vx = f64::from(state.player.facing) * active.leap;
                    state.player.vy = state.player.vy.min(active.leap_up.unwrap_or(-160.0));
                    state.player.on_ground = false;
                    let linv = active.leap_invuln.unwrap_or(0.3);
                    state.player.invuln = state.player.invuln.max(linv);
                    state.player.solid_invuln = state.player.solid_invuln.max(linv);
                }

                if active.id == "kazan" && !state.player.field_spawned && skill_elapsed >= 0.12 {
                    state.player.field_spawned = true;
                    state.fields.retain(|f| f.skill_id != "kazan");
                    state.fields.push(Field {
                        skill_id: "kazan".to_string(),
                        from: 0.0,
                        x: state.player.x,
                        y: ARENA_GROUND_Y,
                        z: state.player.z,
                        facing: state.player.facing,
                        clock: 0.0,
                        span: 20.0,
                        life: 20.0,
                        tick_at: 0.0,
                        ticks: 0,
                        tier: 1,
                    });
                    state.player.buffs.insert("kazan".to_string(), 0.25);
                    state.player.buff_icon_id = Some("kazan".to_string());
                    state.player.buff_icon_timer = 1.5;
                }

                if let Some(ref field) = active.field {
                    if let Some(at) = field.at {
                        if !state.player.field_spawned && skill_elapsed >= at {
                            state.player.field_spawned = true;
                            spawn_field(state, &active.id, 1.0);
                        }
                    }
                }

                if active.id == "hellbenterSlam"
                    && state.player.buffs.get("hellbenter").copied().unwrap_or(0.0) > 0.0
                    && skill_elapsed >= active.active_from
                {
                    state.player.buffs.insert("hellbenter".to_string(), 0.0);
                }

                if active.advance != 0.0 {
                    let origin = state.player.cast_origin_x.unwrap_or(state.player.x);
                    let target_x = (origin
                        + f64::from(state.player.facing) * advance_ahead(active, skill_elapsed))
                    .clamp(walk_left, walk_right);
                    let fp = (state.player.walk_width, state.player.walk_depth);
                    state.player.x = stop_at_horizontal_prop(
                        state,
                        state.player.x,
                        state.player.z,
                        Some(fp),
                        target_x,
                    );
                }

                if let Some(ref channel) = active.channel {
                    if state.player.channel_released_at.is_none() {
                        let cap = channel.entrance + channel.hold;
                        if skill_elapsed >= channel.entrance
                            && (!input.skill_pressed(&active.id) || skill_elapsed >= cap)
                        {
                            state.player.channel_released_at = Some(skill_elapsed);
                            state.player.skill_timer = channel.tail;
                        } else if skill_elapsed >= channel.entrance {
                            channel_pull(state, active, dt);
                            let hold_end = skill_elapsed.min(cap);
                            while state.player.channel_tick_at <= hold_end {
                                channel_tick(state, active);
                                state.player.channel_tick_at += channel.tick;
                            }
                        }
                    }
                }

                while state.player.skill_hits_done < hit_count
                    && skill_elapsed
                        >= hit_time(active, state.player.skill_hits_done, &state.player)
                {
                    let hit_index = state.player.skill_hits_done;
                    state.player.skill_hits_done += 1;
                    state.player.skill_hit_done = state.player.skill_hits_done >= hit_count;

                    let skill_box =
                        attack_box(&state.player, active.reach, active.height_pad, None);
                    let is_shot_hit = active.shot.as_ref().is_some_and(|s| s.hit == hit_index);
                    if !is_shot_hit {
                        swing_props(state, skill_box, active.depth_reach, None, None);
                    }

                    if let Some(ref buff) = active.buff {
                        let already_up =
                            state.player.buffs.get(&buff.id).copied().unwrap_or(0.0) > 0.0;
                        if buff.toggle && already_up {
                            state.player.buffs.insert(buff.id.clone(), 0.0);
                            push_banner(state, &format!("{} 解除", active.name), 1.1);
                        } else {
                            if let Some(ref open) = buff.open {
                                if open.hp_ratio > 0.0 {
                                    let amt = state.player.max_hp * open.hp_ratio;
                                    crate::combat::spend_player_hp(state, amt);
                                }
                            }
                            state
                                .player
                                .buffs
                                .insert(buff.id.clone(), buff.duration.unwrap_or(f64::INFINITY));
                            if let Some(tier) = buff.sword_tier {
                                state.player.hellbenter_tier = tier;
                                state.player.hellbenter_charge = 0;
                            }
                            if let Some(ref drain) = buff.drain {
                                if drain.interval > 0.0 {
                                    state.player.stance_drain_timer = drain.interval;
                                }
                            }
                            if let Some(ci) = active.cast_icon {
                                state.player.buff_icon_timer = ci;
                                state.player.buff_icon_id = Some(active.id.clone());
                            }
                            if buff.toggle {
                                push_banner(state, &active.name, 1.1);
                            }
                        }
                        if let Some(ref gather) = buff.gather {
                            let mut eff = Effect::new("rageGather", gather.delay + gather.life);
                            eff.delay = gather.delay;
                            state.effects.push(eff);
                        }
                    }

                    let skill_damage = ((active.damage
                        + f64::from(state.player.level - 1) * active.growth
                        + state.player.attack_bonus
                        + state.player.equip_attack_bonus)
                        * state.player.skill_power
                        * buff_scale(&state.player, "attackPower")
                        + 0.5)
                        .floor();

                    let mut struck_ids = Vec::new();
                    if is_shot_hit {
                        spawn_shot(state, &active.id, skill_damage, hit_index);
                    } else {
                        let pz = state.player.z;
                        let px = state.player.x;
                        let depth_reach = active.depth_reach.unwrap_or(DEPTH_REACH_MELEE);
                        swing_props(state, skill_box, Some(depth_reach), Some((px, pz)), None);
                        let e_len = state.enemies.len();
                        for e_idx in 0..e_len {
                            if state.enemies[e_idx].dead {
                                continue;
                            }
                            let hit = if active.radius > 0.0 {
                                floor_distance(
                                    state.enemies[e_idx].x,
                                    state.enemies[e_idx].z,
                                    px,
                                    pz,
                                ) <= active.radius
                            } else {
                                let eb = body_box(
                                    state.enemies[e_idx].x,
                                    state.enemies[e_idx].y,
                                    state.enemies[e_idx].width,
                                    state.enemies[e_idx].height,
                                );
                                in_reach_of(state.enemies[e_idx].z, pz, depth_reach)
                                    && boxes_overlap(skill_box, eb)
                            };
                            if hit {
                                struck_ids.push(state.enemies[e_idx].id);
                                if active.id == "tripleSlash"
                                    && state.player.triple_slash_stage >= 3
                                {
                                    let finisher_dmg = (skill_damage * 1.35 + 0.5).floor();
                                    let opts = DamageEnemyOptions {
                                        juggle: true,
                                        launch: -220.0,
                                        knockdown: 0.45,
                                        hit_stop: 0.06,
                                        ..Default::default()
                                    };
                                    damage_enemy(state, e_idx, finisher_dmg, 220.0, px, &opts);
                                } else {
                                    apply_skill_hit(
                                        state,
                                        e_idx,
                                        skill_damage,
                                        active,
                                        hit_index,
                                        None,
                                    );
                                }
                            }
                        }
                    }

                    let wave_hit = active.shockwave_hit.unwrap_or(hit_count - 1);
                    if let Some(ref wave) = active.shockwave {
                        if hit_index == wave_hit {
                            let extra_wave = wave
                                .extra_wave_from_level
                                .filter(|&lvl| state.player.level >= lvl)
                                .map(|_| 1.0)
                                .unwrap_or(0.0);
                            let wave_box = attack_box(
                                &state.player,
                                wave.reach + extra_wave * 80.0,
                                wave.height_pad + extra_wave * 6.0,
                                None,
                            );
                            swing_props(state, wave_box, active.depth_reach, None, None);
                            let wave_damage = ((wave.damage
                                + f64::from(state.player.level - 1) * wave.growth
                                + state.player.attack_bonus)
                                * state.player.skill_power
                                + 0.5)
                                .floor();
                            let depth_reach = active.depth_reach.unwrap_or(DEPTH_REACH_MELEE);
                            let pz = state.player.z;
                            let px = state.player.x;
                            let e_len = state.enemies.len();
                            for e_idx in 0..e_len {
                                if state.enemies[e_idx].dead
                                    || struck_ids.contains(&state.enemies[e_idx].id)
                                {
                                    continue;
                                }
                                let eb = body_box(
                                    state.enemies[e_idx].x,
                                    state.enemies[e_idx].y,
                                    state.enemies[e_idx].width,
                                    state.enemies[e_idx].height,
                                );
                                if in_reach_of(state.enemies[e_idx].z, pz, depth_reach)
                                    && boxes_overlap(wave_box, eb)
                                {
                                    let opts = DamageEnemyOptions {
                                        knockdown: wave.knockdown,
                                        launch: wave.launch,
                                        juggle: wave.launch != 0.0,
                                        hit_stop: skill_hit_stop(&active.id, wave_hit),
                                        ..Default::default()
                                    };
                                    damage_enemy(
                                        state,
                                        e_idx,
                                        wave_damage,
                                        wave.knockback_x,
                                        px,
                                        &opts,
                                    );
                                }
                            }
                            let mut eff = Effect::new("shockwave", 0.4);
                            eff.arc = wave.arc.unwrap_or(true);
                            eff.x = state.player.x
                                + f64::from(state.player.facing)
                                    * wave.reach
                                    * wave.arc_offset.unwrap_or(0.4);
                            eff.y = ARENA_GROUND_Y;
                            eff.z = state.player.z;
                            eff.radius =
                                (wave.reach + extra_wave * 80.0) * 0.8 * wave.visual.unwrap_or(1.0);
                            state.effects.push(eff);
                            crate::trigger_screen_shake(state, 8.0, 0.26);
                        }
                    }

                    if active.dash > 0.0 && hit_index == 0 {
                        state.player.vx = f64::from(state.player.facing) * active.dash;
                        let inv = if active.invuln > 0.0 {
                            active.invuln
                        } else {
                            0.3
                        };
                        state.player.invuln = state.player.invuln.max(inv);
                    }
                    if active.invuln > 0.0 && hit_index == 0 {
                        state.player.invuln = state.player.invuln.max(active.invuln);
                    }
                    if active.id == "bloodSword" {
                        let mut eff = Effect::new("ghost", 0.35);
                        eff.x = state.player.x
                            + f64::from(state.player.facing)
                                * active.reach
                                * (0.4 + hit_index as f64 * 0.2);
                        eff.y = state.player.y - state.player.height * 0.55;
                        eff.radius = active.reach * 0.55;
                        state.effects.push(eff);
                    }
                }

                state.player.skill_timer = (state.player.skill_timer - dt).max(0.0);
                // Backstep ends immediately upon touching the ground for snappy DNF recovery
                if active.id == "backstep" && skill_elapsed > 0.08 && state.player.on_ground {
                    state.player.skill_timer = 0.0;
                }
                if state.player.skill_timer == 0.0 {
                    // Only snap back to cast_origin_x for recoil skills like Cross Slash (`advance_back > 0`),
                    // NEVER for forward-dashing Triple Slash!
                    if active.advance != 0.0 && active.advance_back.unwrap_or(0.0) > 0.0 {
                        if let Some(origin) = state.player.cast_origin_x {
                            state.player.x = origin;
                            previous_position[0] = state.player.x;
                        }
                    }
                    if active.id == "tripleSlash" && state.player.triple_slash_stage >= 3 {
                        state.player.triple_slash_stage = 0;
                    }
                    if !state.player.field_spawned {
                        spawn_field(state, &active.id, 1.0);
                    }
                    if active.id == "hellbenterSlam" {
                        state.player.hellbenter_tier = 0;
                        state.player.hellbenter_charge = 0;
                        state.player.buffs.insert("hellbenter".to_string(), 0.0);
                    }
                    state.player.skill_id = None;
                }
            }
        }
    }

    !rooted
}

/// Duration of the grab-spin-launch phase of `裂波斩` (`waveWheelSlasher`) once a grabbable target is caught.
pub const WAVE_WHEEL_GRAB_DURATION: f64 = 0.68;
const WAVE_WHEEL_HIT_TIMES: [f64; 3] = [0.16, 0.34, 0.52];
const WAVE_WHEEL_HOLD_AHEAD: f64 = 48.0;
const WAVE_WHEEL_AOE_RADIUS: f64 = 135.0;

fn is_enemy_grabbable(e: &Enemy) -> bool {
    !e.dead && !e.super_armor && e.behavior != "building"
}

fn skill_base_damage(player: &Player, active: &SkillSpec) -> f64 {
    ((active.damage
        + f64::from(player.level - 1) * active.growth
        + player.attack_bonus
        + player.equip_attack_bonus)
        * player.skill_power
        * buff_scale(player, "attackPower")
        + 0.5)
        .floor()
}

fn step_wave_wheel_slasher(state: &mut State, dt: f64) {
    let Some(active) = TABLES.skills.get("waveWheelSlasher") else {
        state.player.skill_timer = 0.0;
        state.player.skill_id = None;
        return;
    };

    let base_damage = skill_base_damage(&state.player, active);

    if state.player.wave_wheel_phase == 0 {
        let skill_elapsed = active.duration - state.player.skill_timer;
        if !state.player.skill_hit_done
            && skill_elapsed >= active.active_from
            && skill_elapsed <= active.active_to
        {
            state.player.skill_hit_done = true;
            let skill_box = attack_box(&state.player, active.reach, active.height_pad, None);
            let depth_reach = active.depth_reach.unwrap_or(0.30);
            let px = state.player.x;
            let pz = state.player.z;
            swing_props(state, skill_box, Some(depth_reach), Some((px, pz)), None);

            let mut in_box: Vec<usize> = Vec::new();
            for e_idx in 0..state.enemies.len() {
                if state.enemies[e_idx].dead {
                    continue;
                }
                if !in_reach_of(state.enemies[e_idx].z, pz, depth_reach) {
                    continue;
                }
                let eb = body_box(
                    state.enemies[e_idx].x,
                    state.enemies[e_idx].y,
                    state.enemies[e_idx].width,
                    state.enemies[e_idx].height,
                );
                if boxes_overlap(skill_box, eb) {
                    in_box.push(e_idx);
                }
            }

            // Pick closest grabbable target in front reach
            let grab_target = in_box
                .iter()
                .copied()
                .filter(|&i| is_enemy_grabbable(&state.enemies[i]))
                .min_by(|&a, &b| {
                    let da = floor_distance(state.enemies[a].x, state.enemies[a].z, px, pz);
                    let db = floor_distance(state.enemies[b].x, state.enemies[b].z, px, pz);
                    da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                });

            if let Some(grab_idx) = grab_target {
                let grab_id = state.enemies[grab_idx].id;
                let opts = DamageEnemyOptions {
                    grabbed: WAVE_WHEEL_GRAB_DURATION,
                    hit_stop: skill_hit_stop("waveWheelSlasher", 0),
                    ..Default::default()
                };
                damage_enemy(state, grab_idx, base_damage, 0.0, px, &opts);

                // Transition into grab-spin-launch with full player invincibility
                state.player.wave_wheel_phase = 1;
                state.player.wave_wheel_grabbed_id = Some(grab_id);
                state.player.wave_wheel_elapsed = 0.0;
                state.player.wave_wheel_hits_done = 0;
                state.player.skill_timer = WAVE_WHEEL_GRAB_DURATION;
                state.player.invuln = state.player.invuln.max(WAVE_WHEEL_GRAB_DURATION);
                state.player.solid_invuln = state.player.solid_invuln.max(WAVE_WHEEL_GRAB_DURATION);

                let wheel_x = px + f64::from(state.player.facing) * WAVE_WHEEL_HOLD_AHEAD;
                if let Some(grabbed) = state
                    .enemies
                    .iter_mut()
                    .find(|e| e.id == grab_id && !e.dead)
                {
                    grabbed.x = wheel_x;
                    grabbed.z = pz;
                    grabbed.y = ARENA_GROUND_Y - 18.0;
                    grabbed.vx = 0.0;
                    grabbed.vy = 0.0;
                    grabbed.vz = 0.0;
                    grabbed.on_ground = false;
                }

                let mut eff = Effect::new("waveWheel", WAVE_WHEEL_GRAB_DURATION);
                eff.x = wheel_x;
                eff.y = ARENA_GROUND_Y;
                eff.z = pz;
                eff.radius = WAVE_WHEEL_AOE_RADIUS;
                state.effects.push(eff);
                push_skill_cue(state, "waveWheelSpin", "waveWheelSlasher");
                return;
            } else {
                // Grab-immune / super-armor / whiff fallback: resolve initial forward slash only
                for e_idx in in_box {
                    apply_skill_hit(state, e_idx, base_damage, active, 0, None);
                }
            }
        }

        state.player.skill_timer = (state.player.skill_timer - dt).max(0.0);
        if state.player.skill_timer == 0.0 {
            state.player.skill_id = None;
            state.player.wave_wheel_phase = 0;
            state.player.wave_wheel_grabbed_id = None;
            state.player.wave_wheel_elapsed = 0.0;
            state.player.wave_wheel_hits_done = 0;
        }
        return;
    }

    // Phase 1: grab-spin-launch (invincible + rotating wave wheel multi-hit AoE + launch finisher)
    state.player.wave_wheel_elapsed += dt;
    let remaining = (state.player.skill_timer - dt).max(0.0);
    state.player.invuln = state.player.invuln.max(remaining);
    state.player.solid_invuln = state.player.solid_invuln.max(remaining);

    let wheel_x = state.player.x + f64::from(state.player.facing) * WAVE_WHEEL_HOLD_AHEAD;
    let wheel_z = state.player.z;

    // Keep the grabbed target suspended in front of the player until the finisher releases it
    if (state.player.wave_wheel_hits_done as usize) < WAVE_WHEEL_HIT_TIMES.len() {
        if let Some(gid) = state.player.wave_wheel_grabbed_id {
            if let Some(grabbed) = state.enemies.iter_mut().find(|e| e.id == gid && !e.dead) {
                grabbed.x = wheel_x;
                grabbed.z = wheel_z;
                grabbed.y = ARENA_GROUND_Y - 18.0;
                grabbed.vx = 0.0;
                grabbed.vy = 0.0;
                grabbed.vz = 0.0;
                grabbed.on_ground = false;
                grabbed.grabbed = grabbed.grabbed.max(0.1);
            }
        }
    }

    while (state.player.wave_wheel_hits_done as usize) < WAVE_WHEEL_HIT_TIMES.len() {
        let hit_idx = state.player.wave_wheel_hits_done as usize;
        if state.player.wave_wheel_elapsed < WAVE_WHEEL_HIT_TIMES[hit_idx] {
            break;
        }
        state.player.wave_wheel_hits_done += 1;
        let is_finisher = hit_idx + 1 == WAVE_WHEEL_HIT_TIMES.len();
        let hit_dmg = (base_damage * if is_finisher { 1.4 } else { 0.85 } + 0.5).floor();
        let aoe_radius = active.radius.max(WAVE_WHEEL_AOE_RADIUS);
        let grabbed_id = state.player.wave_wheel_grabbed_id;

        for e_idx in 0..state.enemies.len() {
            if state.enemies[e_idx].dead {
                continue;
            }
            let is_grabbed = grabbed_id == Some(state.enemies[e_idx].id);
            let in_aoe = is_grabbed
                || floor_distance(
                    state.enemies[e_idx].x,
                    state.enemies[e_idx].z,
                    wheel_x,
                    wheel_z,
                ) <= aoe_radius;
            if !in_aoe {
                continue;
            }
            if is_finisher {
                state.enemies[e_idx].grabbed = 0.0;
                let opts = DamageEnemyOptions {
                    juggle: true,
                    launch: -420.0,
                    knockdown: 0.65,
                    hit_stop: skill_hit_stop("waveWheelSlasher", 3),
                    ..Default::default()
                };
                damage_enemy(state, e_idx, hit_dmg, 210.0, state.player.x, &opts);
            } else {
                let opts = DamageEnemyOptions {
                    juggle: true,
                    grabbed: if is_grabbed { remaining.max(0.15) } else { 0.0 },
                    hit_stop: skill_hit_stop("waveWheelSlasher", 1 + hit_idx),
                    ..Default::default()
                };
                damage_enemy(state, e_idx, hit_dmg, 0.0, wheel_x, &opts);
            }
        }

        if is_finisher {
            crate::trigger_screen_shake(state, 7.5, 0.24);
            push_skill_cue(state, "waveWheelFinish", "waveWheelSlasher");
        } else {
            push_skill_cue(state, "waveWheelHit", "waveWheelSlasher");
        }
    }

    state.player.skill_timer = remaining;
    if state.player.skill_timer == 0.0 {
        if let Some(gid) = state.player.wave_wheel_grabbed_id {
            if let Some(grabbed) = state.enemies.iter_mut().find(|e| e.id == gid) {
                grabbed.grabbed = 0.0;
            }
        }
        state.player.skill_id = None;
        state.player.wave_wheel_phase = 0;
        state.player.wave_wheel_grabbed_id = None;
        state.player.wave_wheel_elapsed = 0.0;
        state.player.wave_wheel_hits_done = 0;
    }
}

/// Duration of the optional 2nd-press `血十字波` push-out follow-up of `十字斩` (`crossSlash`).
pub const CROSS_SLASH_PUSH_DURATION: f64 = 0.32;

/// Total smooth forward press distance during the Stage-2 `血十字波` push-out follow-up (0 = stationary).
pub const CROSS_SLASH_PUSH_ADVANCE: f64 = 0.0;

fn push_skill_cue(state: &mut State, kind: &str, skill_id: &str) {
    if state.sounds.len() >= 64 {
        state.sounds.remove(0);
    }
    state.sounds.push(SoundEvent {
        kind: kind.to_string(),
        x: state.player.x,
        z: state.player.z,
        t: state.time,
        enemy_type: None,
        attack_kind: None,
        skill_id: Some(skill_id.to_string()),
        stage: None,
        native_object: None,
        enemy_id: None,
    });
}

fn step_cross_slash(state: &mut State, input: &Input, dt: f64, walk_left: f64, walk_right: f64) {
    let Some(active) = TABLES.skills.get("crossSlash") else {
        state.player.skill_timer = 0.0;
        state.player.skill_id = None;
        state.player.cross_slash_stage = 0;
        return;
    };

    if state.player.cross_slash_stage <= 1 {
        state.player.cross_slash_stage = 1;
        let pressed = input.skill_pressed("crossSlash");
        if !pressed {
            state.player.cross_slash_key_released = true;
        } else if state.player.cross_slash_key_released {
            state.player.cross_slash_followup_queued = true;
        }

        let skill_elapsed = active.duration - state.player.skill_timer;
        if active.advance != 0.0 {
            advance_cross_slash_x(
                state,
                advance_ahead(active, skill_elapsed),
                walk_left,
                walk_right,
            );
        }
        let hit_count = active.hits.unwrap_or(2).max(1);
        let skill_damage = skill_base_damage(&state.player, active);

        while state.player.skill_hits_done < hit_count
            && skill_elapsed >= hit_time(active, state.player.skill_hits_done, &state.player)
        {
            let hit_index = state.player.skill_hits_done;
            state.player.skill_hits_done += 1;
            state.player.skill_hit_done = state.player.skill_hits_done >= hit_count;

            if hit_index == 1 {
                push_skill_cue(state, "crossSlashCarve", "crossSlash");
            }

            let skill_box = attack_box(&state.player, active.reach, active.height_pad, None);
            let depth_reach = active.depth_reach.unwrap_or(DEPTH_REACH_MELEE);
            let px = state.player.x;
            let pz = state.player.z;
            swing_props(state, skill_box, Some(depth_reach), Some((px, pz)), None);

            for e_idx in 0..state.enemies.len() {
                if state.enemies[e_idx].dead {
                    continue;
                }
                if !in_reach_of(state.enemies[e_idx].z, pz, depth_reach) {
                    continue;
                }
                let eb = body_box(
                    state.enemies[e_idx].x,
                    state.enemies[e_idx].y,
                    state.enemies[e_idx].width,
                    state.enemies[e_idx].height,
                );
                if boxes_overlap(skill_box, eb) {
                    apply_skill_hit(state, e_idx, skill_damage, active, hit_index, None);
                }
            }
        }

        // Optional 2nd press launches the `血十字波` projectile once the cross is carved (hit 2 done)
        if state.player.cross_slash_followup_queued && state.player.skill_hits_done >= hit_count {
            state.player.cross_slash_stage = 2;
            state.player.cross_slash_followup_queued = false;
            state.player.skill_timer = CROSS_SLASH_PUSH_DURATION;
            state.player.cast_origin_x = Some(state.player.x);
            let wave_damage = (skill_damage * 1.15 + 0.5).floor();
            spawn_shot(state, "crossSlash", wave_damage, 2);
            push_skill_cue(state, "crossSlashWave", "crossSlash");
            return;
        }

        state.player.skill_timer = (state.player.skill_timer - dt).max(0.0);
        if state.player.skill_timer == 0.0 {
            state.player.skill_id = None;
            state.player.cross_slash_stage = 0;
            state.player.cross_slash_key_released = false;
            state.player.cross_slash_followup_queued = false;
        }
        return;
    }

    // Stage 2: stationary recovery after launching `血十字波`
    let next_timer = (state.player.skill_timer - dt).max(0.0);
    if CROSS_SLASH_PUSH_ADVANCE != 0.0 {
        let push_elapsed = CROSS_SLASH_PUSH_DURATION - next_timer;
        let push_ramp = CROSS_SLASH_PUSH_DURATION * 0.65;
        let t = (push_elapsed / push_ramp).clamp(0.0, 1.0);
        let ease = t * (2.0 - t);
        advance_cross_slash_x(
            state,
            CROSS_SLASH_PUSH_ADVANCE * ease,
            walk_left,
            walk_right,
        );
    }
    state.player.skill_timer = next_timer;
    if state.player.skill_timer == 0.0 {
        state.player.skill_id = None;
        state.player.cross_slash_stage = 0;
        state.player.cross_slash_key_released = false;
        state.player.cross_slash_followup_queued = false;
    }
}

/// Ground recovery duration after `银光落刃` (`silverFall`) lands and fires its circular shockwave.
pub const SILVER_FALL_LAND_RECOVERY: f64 = 0.24;

fn step_silver_fall(state: &mut State, dt: f64) {
    let Some(active) = TABLES.skills.get("silverFall") else {
        state.player.skill_timer = 0.0;
        state.player.skill_id = None;
        state.player.silver_fall_landed = false;
        return;
    };

    if !state.player.silver_fall_landed {
        // Keep downward plunge strictly vertical while airborne
        state.player.vx = 0.0;
        state.player.vz = 0.0;

        // Plunge blade melee hit while descending
        if !state.player.skill_hit_done {
            let plunge_box = attack_box(&state.player, active.reach, active.height_pad, None);
            let depth_reach = active.depth_reach.unwrap_or(DEPTH_REACH_MELEE);
            let px = state.player.x;
            let pz = state.player.z;
            let plunge_damage = skill_base_damage(&state.player, active);
            let mut hit_any = false;
            for e_idx in 0..state.enemies.len() {
                if state.enemies[e_idx].dead {
                    continue;
                }
                if !in_reach_of(state.enemies[e_idx].z, pz, depth_reach) {
                    continue;
                }
                let eb = body_box(
                    state.enemies[e_idx].x,
                    state.enemies[e_idx].y,
                    state.enemies[e_idx].width,
                    state.enemies[e_idx].height,
                );
                if boxes_overlap(plunge_box, eb) {
                    hit_any = true;
                    apply_skill_hit(state, e_idx, plunge_damage, active, 0, None);
                }
            }
            if hit_any {
                state.player.skill_hit_done = true;
                swing_props(state, plunge_box, Some(depth_reach), Some((px, pz)), None);
            }
        }

        // Landing triggers the height-scaled circular silver shockwave centered on the player
        if state.player.on_ground {
            state.player.silver_fall_landed = true;
            state.player.skill_timer = SILVER_FALL_LAND_RECOVERY;

            let height_ratio = (state.player.silver_fall_cast_height / 132.0).clamp(0.0, 1.0);
            let base_radius = active.shockwave.as_ref().map(|w| w.reach).unwrap_or(105.0);
            let shockwave_radius = base_radius * (0.72 + height_ratio * 0.60);
            let wave_base = active.shockwave.as_ref().map(|w| w.damage).unwrap_or(10.0);
            let wave_growth = active.shockwave.as_ref().map(|w| w.growth).unwrap_or(2.0);
            let wave_kb = active
                .shockwave
                .as_ref()
                .map(|w| w.knockback_x)
                .unwrap_or(150.0);
            let wave_kd = active
                .shockwave
                .as_ref()
                .map(|w| w.knockdown)
                .unwrap_or(0.7);
            let wave_launch = active
                .shockwave
                .as_ref()
                .map(|w| w.launch)
                .filter(|&v| v != 0.0)
                .unwrap_or(-190.0);

            let wave_damage = ((wave_base
                + f64::from(state.player.level - 1) * wave_growth
                + state.player.attack_bonus
                + state.player.equip_attack_bonus)
                * state.player.skill_power
                * buff_scale(&state.player, "attackPower")
                * (1.0 + height_ratio * 0.35)
                + 0.5)
                .floor();

            let px = state.player.x;
            let pz = state.player.z;
            let prop_box = Rect {
                left: px - shockwave_radius,
                right: px + shockwave_radius,
                top: ARENA_GROUND_Y - 72.0,
                bottom: ARENA_GROUND_Y + 16.0,
            };
            swing_props(state, prop_box, Some(1.0), Some((px, pz)), None);

            for e_idx in 0..state.enemies.len() {
                if state.enemies[e_idx].dead {
                    continue;
                }
                if floor_distance(state.enemies[e_idx].x, state.enemies[e_idx].z, px, pz)
                    <= shockwave_radius
                {
                    let opts = DamageEnemyOptions {
                        knockdown: wave_kd,
                        launch: wave_launch,
                        juggle: true,
                        hit_stop: skill_hit_stop("silverFall", 0),
                        ..Default::default()
                    };
                    damage_enemy(state, e_idx, wave_damage, wave_kb, px, &opts);
                }
            }

            let mut eff = Effect::new("silverShockwave", 0.38);
            eff.x = px;
            eff.y = ARENA_GROUND_Y;
            eff.z = pz;
            eff.radius = shockwave_radius;
            state.effects.push(eff);
            push_skill_cue(state, "silverFallLand", "silverFall");
            crate::trigger_screen_shake(state, 6.5, 0.22);
            return;
        }

        // Hold airborne plunge state until landing
        state.player.skill_timer = (state.player.skill_timer - dt).max(0.28);
        return;
    }

    // Ground recovery after landing shockwave
    state.player.skill_timer = (state.player.skill_timer - dt).max(0.0);
    if state.player.skill_timer == 0.0 {
        state.player.skill_id = None;
        state.player.silver_fall_landed = false;
    }
}
