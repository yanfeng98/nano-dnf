//! Standalone training room backed by the same state as a dungeon battle.

use crate::enemy::create_enemy;
use crate::{
    create_player, fresh_state, update_camera, RoomState, StageDifficulty, State, DEFAULT_SEED,
};

pub(crate) const STAGE_ID: &str = "training";

pub const LEFT_WALL: f64 = 70.0;
pub const RIGHT_WALL: f64 = 840.0;
pub const ENTRY_HEADING: f64 = 1.03;

pub fn create_training_state() -> State {
    let mut player = create_player(340.0);
    player.z = 200.0;
    player.heading = ENTRY_HEADING;
    player.name = Some("巡灯人".to_string());
    let mut state = fresh_state(
        DEFAULT_SEED,
        STAGE_ID.to_string(),
        StageDifficulty::Normal,
        player,
    );
    state.transition = 0.0;
    state.room = Some(RoomState {
        name: "灰灯训练房".to_string(),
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
    let mut enemy = create_enemy(&mut state, "grunt", 490.0, 295.0, None, Some(0));
    enemy.x = 490.0;
    enemy.label = "铆甲守卫".to_string();
    enemy.behavior = "training".to_string();
    enemy.hp = 100.0;
    enemy.max_hp = enemy.hp;
    enemy.evasion = 0.0;
    state.enemies.push(enemy);
    update_camera(&mut state);
    state
}
