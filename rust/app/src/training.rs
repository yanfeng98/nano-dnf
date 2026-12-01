//! Session data that exists only while the player is in the training room.

mod inspection;

use crate::session::SessionKey;
use core_rs::types::{Input, State};
use render_rs::training::{CharacterInspection, TrainingCamera};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrainingView {
    #[default]
    ThreeD,
    TwoD,
}

pub struct TrainingRoom {
    pub view: TrainingView,
    pub camera: TrainingCamera,
    pub previous_state: State,
    pub pending_jump: bool,
    pub inspection: Option<CharacterInspection>,
}

impl TrainingRoom {
    pub fn frame_inspection(&mut self, key: SessionKey) {
        if let Some(view) = &mut self.inspection {
            inspection::frame(view, key);
        }
    }

    pub fn update_inspection(&mut self, held: &HashSet<SessionKey>, dt: f64) -> bool {
        if let Some(view) = &mut self.inspection {
            inspection::update(view, held, dt);
        }
        self.inspection.is_some()
    }

    pub fn update_camera(&mut self, held: &HashSet<SessionKey>, dt: f64) {
        self.camera.orbit(
            axis(held, SessionKey::ArrowRight, SessionKey::ArrowLeft) * 1.65 * dt,
            axis(held, SessionKey::ArrowUp, SessionKey::ArrowDown) * 0.85 * dt,
            axis(held, SessionKey::KeyE, SessionKey::KeyQ) * 3.5 * dt,
        );
    }

    pub fn input(&mut self, held: &HashSet<SessionKey>) -> Input {
        let right = axis(held, SessionKey::KeyD, SessionKey::KeyA);
        let forward = axis(held, SessionKey::KeyW, SessionKey::KeyS);
        let (sin, cos) = self.camera.yaw.sin_cos();
        Input {
            ground_move: Some([right * cos + forward * sin, forward * cos - right * sin]),
            attack: held.contains(&SessionKey::KeyX),
            jump: std::mem::take(&mut self.pending_jump),
            ..Input::default()
        }
    }
}

fn axis(held: &HashSet<SessionKey>, positive: SessionKey, negative: SessionKey) -> f64 {
    f64::from(i32::from(held.contains(&positive)) - i32::from(held.contains(&negative)))
}

#[cfg(test)]
mod attack_tests {
    use crate::session::{GameSession, SessionKey};
    use core_rs::constants::DT;

    fn hold(session: &mut GameSession, keys: &[SessionKey], ticks: usize) {
        for &key in keys {
            session.on_key(key, true);
        }
        for _ in 0..ticks {
            session.tick(DT);
        }
        for &key in keys {
            session.on_key(key, false);
        }
    }

    fn approach_guard_diagonally(session: &mut GameSession) {
        session.on_key(SessionKey::F5, true);
        // Circle to the far side, then approach along a diagonal with a depth
        // gap wider than the classic melee band.
        hold(session, &[SessionKey::KeyD], 140);
        hold(session, &[SessionKey::KeyW, SessionKey::KeyA], 100);
    }

    fn tap_attack(session: &mut GameSession) {
        session.on_key(SessionKey::KeyX, true);
        session.tick(DT);
        session.on_key(SessionKey::KeyX, false);
    }

    #[test]
    fn a_diagonal_3d_swing_damages_the_guard_once() {
        let mut session = GameSession::default_headless();
        approach_guard_diagonally(&mut session);

        let guard = &session.state.enemies[0];
        let before = guard.hp;
        assert!(session.state.player.x > guard.x);
        assert!(guard.z - session.state.player.z > 47.0);

        tap_attack(&mut session);
        let mut damage_ticks = 0;
        let mut previous_hp = before;
        let mut saw_hit_reaction = false;
        for _ in 0..40 {
            session.tick(DT);
            let guard = &session.state.enemies[0];
            damage_ticks += i32::from(guard.hp < previous_hp);
            previous_hp = guard.hp;
            saw_hit_reaction |= guard.hit_flash_timer > 0.0;
        }
        assert_eq!(session.state.enemies[0].hp, before - 8.0);
        assert_eq!(damage_ticks, 1);
        assert!(saw_hit_reaction);
    }

    #[test]
    fn a_3d_swing_away_from_the_guard_misses_at_the_same_distance() {
        let mut session = GameSession::default_headless();
        approach_guard_diagonally(&mut session);
        let player = &session.state.player;
        let origin = (player.x, player.z);

        hold(&mut session, &[SessionKey::KeyW, SessionKey::KeyA], 1);
        hold(&mut session, &[SessionKey::KeyS, SessionKey::KeyD], 1);
        let player = &session.state.player;
        assert_eq!((player.x, player.z), origin);

        let before = session.state.enemies[0].hp;
        tap_attack(&mut session);
        for _ in 0..40 {
            session.tick(DT);
        }
        assert_eq!(session.state.enemies[0].hp, before);
        assert_eq!(session.state.stats.swings, 1);
    }

    #[test]
    fn orbiting_the_unlocked_camera_leaves_the_swing_direction_unchanged() {
        let mut session = GameSession::default_headless();
        approach_guard_diagonally(&mut session);
        let heading = session.state.player.heading;
        let before = session.state.enemies[0].hp;

        hold(&mut session, &[SessionKey::ArrowRight], 60);
        assert_eq!(session.state.player.heading, heading);
        session.on_key(SessionKey::ArrowRight, true);
        tap_attack(&mut session);
        for _ in 0..40 {
            session.tick(DT);
        }
        assert_eq!(session.state.player.heading, heading);
        assert_eq!(session.state.enemies[0].hp, before - 8.0);
    }
}
