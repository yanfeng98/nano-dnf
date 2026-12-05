//! Standalone training room backed by the same state as a dungeon battle.

use crate::constants::band_depth;
use crate::dungeon::{room_left, room_right};
use crate::enemy::create_enemy;
use crate::types::{Player, SwingDirection};
use crate::{
    create_player, fresh_state, update_camera, RoomState, StageDifficulty, State, DEFAULT_SEED,
};

pub(crate) const STAGE_ID: &str = "training";

pub const LEFT_WALL: f64 = 70.0;
pub const RIGHT_WALL: f64 = 840.0;
#[derive(Clone, Copy)]
pub struct ComboBeat {
    pub duration: f64,
    pub contact: f64,
    advance: f64,
}

const FOREST_BEATS: [ComboBeat; 3] = [
    ComboBeat {
        duration: 0.34,
        contact: 0.41,
        advance: 0.0,
    },
    ComboBeat {
        duration: 0.36,
        contact: 0.36,
        advance: 0.0,
    },
    ComboBeat {
        duration: 0.40,
        contact: 0.38,
        advance: 26.0,
    },
];

pub(crate) fn combo_beat(index: usize) -> ComboBeat {
    FOREST_BEATS[index.min(FOREST_BEATS.len() - 1)]
}

pub fn active_combo(player: &Player) -> Option<ComboBeat> {
    matches!(
        player.swing_direction,
        SwingDirection::Training3D {
            forest_combo: true,
            ..
        }
    )
    .then(|| combo_beat(player.combo_index))
}

pub(crate) fn advance_combo(state: &mut State, beat: ComboBeat, elapsed: f64, dt: f64) {
    if beat.advance == 0.0 || !state.player.on_ground {
        return;
    }
    let player = &state.player;
    let Some(heading) = player.swing_direction.heading_3d() else {
        return;
    };
    let progress = |time: f64| {
        let step = ((time / player.attack_duration - 0.20) / (beat.contact - 0.20)).clamp(0.0, 1.0);
        step * step * (3.0 - 2.0 * step)
    };
    let mut distance = beat.advance * (progress(elapsed) - progress(elapsed - dt));
    if distance <= 0.0 {
        return;
    }
    let (sin, cos) = heading.sin_cos();
    for enemy in state
        .enemies
        .iter()
        .filter(|enemy| !enemy.dead && !enemy.gone && enemy.on_ground)
    {
        let x = enemy.x - player.x;
        let z = enemy.z - player.z;
        let forward = x * sin + z * cos;
        let side = x * cos - z * sin;
        let radius = (player.walk_width + enemy.width) * 0.42;
        if forward >= 0.0 && side.abs() < radius {
            let clearance = (radius * radius - side * side).sqrt();
            distance = distance.min((forward - clearance).max(0.0));
        }
    }
    let half_width = player.walk_width / 2.0;
    let x = (player.x + distance * sin).clamp(
        room_left(state) + half_width,
        room_right(state) - half_width,
    );
    let z = (player.z + distance * cos).clamp(0.0, band_depth(state.band_back_y));
    state.player.x = x;
    state.player.z = z;
}

pub fn create_training_state() -> State {
    let mut player = create_player(340.0);
    player.z = 200.0;
    player.heading = std::f64::consts::FRAC_PI_2;
    player.name = Some("鬼剑士".to_string());
    let mut state = fresh_state(
        DEFAULT_SEED,
        STAGE_ID.to_string(),
        StageDifficulty::Normal,
        player,
    );
    state.transition = 0.0;
    state.room = Some(RoomState {
        name: "林地试战".to_string(),
        total: 1,
        cleared: false,
        native_gate_opened_at: None,
        cell: 0,
        width: 910.0,
        north_gate_bottom: None,
        left_wall: LEFT_WALL,
        right_wall: RIGHT_WALL,
        scatter: None,
        pending_wave: Vec::new(),
        pending_waves: Vec::new(),
        entered_at: 0.0,
        last_wave_at: 0.0,
        wave_triggered: false,
        wave_cap: 1,
        wave_spawned: 1,
    });
    let enemy_z = state.player.z;
    let mut enemy = create_enemy(&mut state, "grunt", 560.0, enemy_z, None, Some(0));
    enemy.x = 560.0;
    enemy.evasion = 0.0;
    state.enemies.push(enemy);
    update_camera(&mut state);
    state
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::{DT, PLAYER_ATTACK_DURATION};
    use crate::types::Input;

    fn third_swing(target_x: f64) -> State {
        let mut state = create_training_state();
        state.player.combo_index = 1;
        state.player.combo_timer = 0.25;
        state.enemies[0].x = target_x;
        // Isolate the player's trajectory from the opponent's AI.
        state.enemies[0].stun = 2.0;
        let input = Input {
            attack: true,
            ground_move: Some([0.0, 0.0]),
            ..Input::default()
        };
        crate::step(&mut state, &input, Some(DT));
        state
    }

    #[test]
    fn forest_combo_uses_its_own_tempo_and_advances_at_the_third_contact() {
        let mut state = third_swing(800.0);
        let start = state.player.x;
        let beat = active_combo(&state.player).expect("grounded forest combo");
        assert_eq!(state.player.combo_index, 2);
        assert_eq!(state.player.attack_duration, beat.duration);
        for _ in 0..4 {
            crate::step(&mut state, &Input::default(), Some(DT));
        }
        assert_eq!(state.player.x, start);
        for _ in 0..40 {
            crate::step(&mut state, &Input::default(), Some(DT));
        }
        assert!((state.player.x - start - 26.0).abs() < 1e-6);
    }

    #[test]
    fn forest_step_stops_before_the_enemy_and_still_connects() {
        let mut state = third_swing(388.0);
        let beat = active_combo(&state.player).unwrap();
        let old_hp = state.enemies[0].hp;
        for _ in 0..20 {
            crate::step(&mut state, &Input::default(), Some(DT));
            if state.player.attack_hit_done {
                let minimum_gap = (state.player.walk_width + state.enemies[0].width) * 0.42;
                assert!(state.enemies[0].x - state.player.x >= minimum_gap - 1e-6);
                assert!(
                    state.player.attack_duration - state.player.attack_timer
                        >= beat.contact * beat.duration
                );
                break;
            }
            assert_eq!(state.enemies[0].hp, old_hp);
        }
        assert!(state.player.x > 340.0);
        assert!(state.enemies[0].hp < old_hp);
    }

    #[test]
    fn ordinary_two_dimensional_attack_keeps_its_combat_tempo() {
        let mut state = create_training_state();
        let input = Input {
            attack: true,
            ..Input::default()
        };
        crate::step(&mut state, &input, Some(DT));
        assert!(active_combo(&state.player).is_none());
        assert_eq!(state.player.attack_duration, PLAYER_ATTACK_DURATION);
    }
}
