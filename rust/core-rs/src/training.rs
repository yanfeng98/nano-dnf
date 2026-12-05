//! Standalone training room backed by the same state as a dungeon battle.

use crate::enemy::create_enemy;
use crate::{
    create_player, fresh_state, update_camera, RoomState, StageDifficulty, State, DEFAULT_SEED,
};

pub(crate) const STAGE_ID: &str = "training";

pub const LEFT_WALL: f64 = 70.0;
pub const RIGHT_WALL: f64 = 840.0;
pub const ENTRY_HEADING: f64 = 1.03;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrainingArena {
    Graylamp,
    Forest,
}

pub fn create_training_state() -> State {
    create_training_arena(TrainingArena::Graylamp)
}

pub fn create_training_arena(arena: TrainingArena) -> State {
    let mut player = create_player(340.0);
    player.z = 200.0;
    player.heading = match arena {
        TrainingArena::Graylamp => ENTRY_HEADING,
        TrainingArena::Forest => std::f64::consts::FRAC_PI_2,
    };
    let (room_name, player_name) = match arena {
        TrainingArena::Graylamp => ("灰灯训练房", "巡灯人"),
        TrainingArena::Forest => ("林地试战", "鬼剑士"),
    };
    player.name = Some(player_name.to_string());
    let mut state = fresh_state(
        DEFAULT_SEED,
        STAGE_ID.to_string(),
        StageDifficulty::Normal,
        player,
    );
    state.transition = 0.0;
    state.room = Some(RoomState {
        name: room_name.to_string(),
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
    let (enemy_x, enemy_z) = match arena {
        TrainingArena::Graylamp => (490.0, 295.0),
        TrainingArena::Forest => (560.0, state.player.z),
    };
    let mut enemy = create_enemy(&mut state, "grunt", enemy_x, enemy_z, None, Some(0));
    enemy.x = enemy_x;
    if arena == TrainingArena::Graylamp {
        enemy.label = "铆甲守卫".to_string();
        enemy.behavior = "training".to_string();
        enemy.hp = 100.0;
        enemy.max_hp = enemy.hp;
    }
    enemy.evasion = 0.0;
    state.enemies.push(enemy);
    update_camera(&mut state);
    state
}
