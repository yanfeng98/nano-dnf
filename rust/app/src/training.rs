//! Session data for the standalone forest duel.

use crate::session::SessionKey;
use core_rs::types::State;
use render_rs::training::MotionCycles;

pub struct TrainingRoom {
    pub previous_state: State,
    pub motion: MotionCycles,
    pending_jump: bool,
}

impl TrainingRoom {
    pub fn new(previous_state: State) -> Self {
        Self {
            previous_state,
            motion: MotionCycles::default(),
            pending_jump: false,
        }
    }

    pub fn clear_input(&mut self) {
        self.pending_jump = false;
    }

    pub fn queue_jump(&mut self, key: SessionKey) {
        self.pending_jump |= matches!(key, SessionKey::Space | SessionKey::KeyC);
    }

    pub fn take_jump(&mut self) -> bool {
        std::mem::take(&mut self.pending_jump)
    }
}

#[cfg(test)]
mod forest_tests {
    use crate::session::{GameSession, ScreenMode, SessionKey};
    use core_rs::constants::DT;

    fn press(session: &mut GameSession, key: SessionKey) {
        session.on_key(key, true);
        session.on_key(key, false);
    }

    #[test]
    fn forest_uses_classic_movement_jump_and_skill_slots() {
        let mut session = GameSession::default_headless();
        assert_eq!(session.mode, ScreenMode::Title);
        press(&mut session, SessionKey::F6);
        assert_eq!(session.mode, ScreenMode::Training);
        let (x, z) = (session.state.player.x, session.state.player.z);
        session.on_key(SessionKey::ArrowRight, true);
        session.on_key(SessionKey::ArrowUp, true);
        session.tick(DT);
        session.on_key(SessionKey::ArrowRight, false);
        session.on_key(SessionKey::ArrowUp, false);
        assert!(session.state.player.x > x && session.state.player.z > z);
        press(&mut session, SessionKey::KeyC);
        session.tick(DT);
        assert!(!session.state.player.on_ground);

        press(&mut session, SessionKey::F6);
        session.loadout = loadout_rs::assign(&session.loadout, 9, Some("upSlash"));
        session.on_key(SessionKey::KeyR, true);
        session.tick(DT);
        assert_eq!(session.state.player.skill_id.as_deref(), Some("upSlash"));

        press(&mut session, SessionKey::F6);
        session.on_key(SessionKey::ArrowUp, true);
        session.on_key(SessionKey::KeyX, true);
        session.tick(DT);
        assert_eq!(session.state.player.skill_id.as_deref(), Some("upSlash"));
        assert_eq!(session.state.player.attack_timer, 0.0);
    }

    #[test]
    fn forest_goblin_approaches_and_retaliates_when_the_player_stands_in_range() {
        let mut session = GameSession::default_headless();
        press(&mut session, SessionKey::F6);
        let initial_enemy_x = session.state.enemies[0].x;
        let initial_player_hp = session.state.player.hp;
        session.on_key(SessionKey::ArrowRight, true);
        for _ in 0..150 {
            if session.state.enemies[0].x - session.state.player.x < 36.0 {
                break;
            }
            session.tick(DT);
        }
        session.on_key(SessionKey::ArrowRight, false);
        for _ in 0..180 {
            if session.state.player.hp < initial_player_hp {
                break;
            }
            session.tick(DT);
        }
        assert!(session.state.enemies[0].x < initial_enemy_x);
        assert!(session.state.player.hp < initial_player_hp);
    }

    #[test]
    fn forest_can_be_cleared_by_walking_and_attacking_with_classic_keys() {
        let mut session = GameSession::default_headless();
        session.on_mouse_down(740.0, 480.0);
        let initial_player_hp = session.state.player.hp;
        let initial_enemy_hp = session.state.enemies[0].hp;

        for _ in 0..1_200 {
            if session.state.room.as_ref().unwrap().cleared {
                break;
            }
            let goblin = &session.state.enemies[0];
            let gap = goblin.x - session.state.player.x;
            let alive = !goblin.dead;
            session.on_key(SessionKey::ArrowRight, alive && gap > 52.0);
            session.on_key(SessionKey::ArrowLeft, alive && gap < -52.0);
            session.on_key(SessionKey::KeyX, alive && gap.abs() <= 52.0);
            session.tick(DT);
        }

        assert!(session.state.room.as_ref().unwrap().cleared);
        assert!(session.state.enemies[0].dead);
        assert!(session.state.stats.swings > 0);
        assert!(session.state.player.hp > 0.0);
        assert!(session.state.player.hp <= initial_player_hp);

        press(&mut session, SessionKey::KeyP);
        let time = session.state.time;
        session.tick(DT);
        assert_eq!(session.state.time, time);

        press(&mut session, SessionKey::F6);
        assert!(!session.state.room.as_ref().unwrap().cleared);
        assert_eq!(session.state.enemies[0].hp, initial_enemy_hp);
        assert!(!session.paused);

        press(&mut session, SessionKey::Escape);
        assert_eq!(session.mode, ScreenMode::Title);
        assert!(session.training.is_none());
    }
}
