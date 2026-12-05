//! Session data that exists only while the player is in the training room.

mod inspection;

use crate::session::{SessionKey, SKILL_SLOT_KEYS};
use core_rs::training::TrainingArena;
use core_rs::types::{Enemy, Input, State};
use core_rs::TABLES;
use loadout_rs::Loadout;
use render_rs::training::{CharacterInspection, TrainingCamera};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrainingView {
    #[default]
    ThreeD,
    TwoD,
}

pub struct TrainingRoom {
    pub arena: TrainingArena,
    pub view: TrainingView,
    pub camera: TrainingCamera,
    pub previous_state: State,
    pending_jump: Option<SessionKey>,
    pub inspection: Option<CharacterInspection>,
    /// Room cell and enemy ID of the remembered 3D lock.
    locked_target: Option<(usize, u32)>,
    suppressed_keys: HashSet<SessionKey>,
    /// The old slot still sustaining a channel after its normal binding is suppressed.
    channel_key: Option<SessionKey>,
}

impl TrainingRoom {
    pub fn new(previous_state: State, arena: TrainingArena) -> Self {
        let camera = match arena {
            TrainingArena::Graylamp => TrainingCamera::default(),
            TrainingArena::Forest => TrainingCamera {
                yaw: -0.75,
                pitch: 0.44,
                distance: 5.6,
            },
        };
        Self {
            arena,
            view: TrainingView::default(),
            camera,
            previous_state,
            pending_jump: None,
            inspection: None,
            locked_target: None,
            suppressed_keys: HashSet::new(),
            channel_key: None,
        }
    }

    pub fn switch_view(
        &mut self,
        state: &State,
        loadout: &Loadout,
        held: &mut HashSet<SessionKey>,
    ) {
        self.view = match self.view {
            TrainingView::ThreeD => TrainingView::TwoD,
            TrainingView::TwoD => {
                if self.channel_key.is_none() {
                    self.channel_key = active_channel_skill(state)
                        .and_then(|skill| loadout_rs::slot_of(loadout, skill))
                        .and_then(|slot| SKILL_SLOT_KEYS.get(slot))
                        .copied()
                        .filter(|key| held.contains(key));
                }
                self.clear_invalid_lock(state);
                TrainingView::ThreeD
            }
        };

        if self.pending_jump == Some(SessionKey::KeyC) {
            self.pending_jump = None;
        }

        // Arrows and WASD have different meanings across views. Other view-specific
        // controls also require a fresh press, while Space and X keep their bindings.
        held.retain(|key| {
            let view_specific = SKILL_SLOT_KEYS.contains(key)
                || matches!(
                    key,
                    SessionKey::ArrowLeft
                        | SessionKey::ArrowRight
                        | SessionKey::ArrowUp
                        | SessionKey::ArrowDown
                        | SessionKey::KeyC
                        | SessionKey::KeyE
                        | SessionKey::KeyI
                        | SessionKey::KeyQ
                        | SessionKey::KeyR
                        | SessionKey::KeyV
                        | SessionKey::KeyW
                        | SessionKey::KeyZ
                );
            if view_specific {
                self.suppressed_keys.insert(*key);
            }
            !view_specific
        });
    }

    pub fn suppresses_key(&self, key: SessionKey) -> bool {
        self.suppressed_keys.contains(&key)
    }

    pub fn release_key(&mut self, key: SessionKey) {
        self.suppressed_keys.remove(&key);
        if self.channel_key == Some(key) {
            self.channel_key = None;
        }
    }

    pub fn clear_input(&mut self) {
        self.pending_jump = None;
        self.suppressed_keys.clear();
        self.channel_key = None;
    }

    pub fn queue_jump(&mut self, key: SessionKey) {
        match key {
            SessionKey::Space => self.pending_jump = Some(key),
            SessionKey::KeyC
                if (self.arena == TrainingArena::Forest || self.view == TrainingView::TwoD)
                    && self.pending_jump.is_none() =>
            {
                self.pending_jump = Some(key);
            }
            _ => {}
        }
    }

    pub fn take_jump(&mut self) -> bool {
        self.pending_jump.take().is_some()
    }

    pub fn apply_held_channel(&mut self, state: &State, input: &mut Input) {
        if let Some(skill) = active_channel_skill(state) {
            if self.channel_key.is_some() {
                input.set_skill(skill, true);
            }
        } else {
            self.channel_key = None;
        }
    }

    pub fn toggle_target_lock(&mut self, state: &State) {
        self.locked_target = if self.locked_enemy(state).is_some() {
            None
        } else {
            state.room.as_ref().and_then(|room| {
                state
                    .enemies
                    .iter()
                    .find(|enemy| can_lock(enemy))
                    .map(|enemy| (room.cell, enemy.id))
            })
        };
    }

    pub fn locked_enemy<'a>(&self, state: &'a State) -> Option<&'a Enemy> {
        let (cell, id) = self.locked_target?;
        let room = state.room.as_ref()?;
        if room.cell != cell {
            return None;
        }
        state
            .enemies
            .iter()
            .find(|enemy| enemy.id == id && can_lock(enemy))
    }

    pub fn clear_invalid_lock(&mut self, state: &State) {
        if self.locked_enemy(state).is_none() {
            self.locked_target = None;
        }
    }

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

    pub fn input(&mut self, held: &HashSet<SessionKey>, state: &State) -> Input {
        let right = axis(held, SessionKey::KeyD, SessionKey::KeyA);
        let forward = axis(held, SessionKey::KeyW, SessionKey::KeyS);
        let (sin, cos) = self.camera.yaw.sin_cos();
        Input {
            ground_move: Some([right * cos + forward * sin, forward * cos - right * sin]),
            ground_aim: self.locked_enemy(state).map(|enemy| [enemy.x, enemy.z]),
            attack: held.contains(&SessionKey::KeyX),
            jump: self.take_jump(),
            ..Input::default()
        }
    }
}

fn active_channel_skill(state: &State) -> Option<&str> {
    let player = &state.player;
    let skill = player.skill_id.as_deref()?;
    (player.skill_timer > 0.0
        && player.channel_released_at.is_none()
        && TABLES
            .skills
            .get(skill)
            .is_some_and(|spec| spec.channel.is_some()))
    .then_some(skill)
}

fn can_lock(enemy: &Enemy) -> bool {
    !enemy.dead && !enemy.gone && enemy.hp > 0.0
}

fn axis(held: &HashSet<SessionKey>, positive: SessionKey, negative: SessionKey) -> f64 {
    f64::from(i32::from(held.contains(&positive)) - i32::from(held.contains(&negative)))
}

#[cfg(test)]
mod forest_tests {
    use crate::session::{GameSession, ScreenMode, SessionKey};
    use core_rs::constants::DT;
    use core_rs::training::TrainingArena;

    fn press(session: &mut GameSession, key: SessionKey) {
        session.on_key(key, true);
        session.on_key(key, false);
    }

    #[test]
    fn forest_uses_classic_movement_jump_and_skill_slots() {
        let mut session = GameSession::default_headless();
        assert_eq!(session.mode, ScreenMode::Title);
        press(&mut session, SessionKey::F6);
        assert_eq!(
            session.training.as_ref().unwrap().arena,
            TrainingArena::Forest
        );
        let camera = session.training.as_ref().unwrap().camera;
        let (x, z) = (session.state.player.x, session.state.player.z);
        session.on_key(SessionKey::ArrowRight, true);
        session.on_key(SessionKey::ArrowUp, true);
        session.tick(DT);
        session.on_key(SessionKey::ArrowRight, false);
        session.on_key(SessionKey::ArrowUp, false);
        assert!(session.state.player.x > x && session.state.player.z > z);
        assert_eq!(session.training.as_ref().unwrap().camera, camera);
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
    fn training_lock_aims_at_the_guard_while_strafing_and_slashing() {
        let mut session = GameSession::default_headless();
        approach_guard_diagonally(&mut session);
        let before = session.state.enemies[0].hp;
        let start_x = session.state.player.x;
        let start_z = session.state.player.z;

        session.on_key(SessionKey::KeyR, true);
        hold(&mut session, &[SessionKey::KeyD], 2);
        // Auto-repeat must leave the lock in effect.
        session.on_key(SessionKey::KeyR, true);
        assert!(session.state.player.x > start_x);
        assert!(session.state.player.z < start_z);
        assert!(session.state.player.heading.sin() < 0.0);
        assert!(session.state.player.heading.cos() > 0.0);

        session.on_key(SessionKey::KeyD, true);
        tap_attack(&mut session);
        session.on_key(SessionKey::KeyD, false);
        for _ in 0..40 {
            session.tick(DT);
        }
        assert_eq!(session.state.enemies[0].hp, before - 8.0);

        session.on_key(SessionKey::KeyR, false);
        hold(&mut session, &[SessionKey::KeyR], 1);
        hold(&mut session, &[SessionKey::KeyD], 1);
        assert!(session.state.player.heading.sin() > 0.0);
        assert!(session.state.player.heading.cos() < 0.0);
    }

    #[test]
    fn training_switch_restores_camera_and_live_lock_after_classic_combat() {
        let mut session = GameSession::default_headless();
        approach_guard_diagonally(&mut session);
        hold(&mut session, &[SessionKey::KeyR], 1);
        hold(
            &mut session,
            &[
                SessionKey::ArrowRight,
                SessionKey::ArrowUp,
                SessionKey::KeyQ,
            ],
            15,
        );
        let camera = session.training.as_ref().unwrap().camera;

        hold(&mut session, &[SessionKey::Tab], 1);
        let classic_z = session.state.player.z;
        hold(&mut session, &[SessionKey::ArrowRight, SessionKey::KeyR], 2);
        assert_eq!(session.state.player.facing, 1);
        assert_eq!(session.state.player.z, classic_z);
        assert!(session.state.player.x > session.state.enemies[0].x);
        let before = session.state.enemies[0].hp;
        tap_attack(&mut session);
        for _ in 0..40 {
            session.tick(DT);
        }
        assert_eq!(session.state.enemies[0].hp, before);

        hold(&mut session, &[SessionKey::Tab], 1);
        assert_eq!(session.training.as_ref().unwrap().camera, camera);
        let start = session.state.player.x;
        hold(&mut session, &[SessionKey::KeyD], 1);
        assert!(session.state.player.x > start);
        assert!(session.state.player.heading.sin() < 0.0);
        assert!(session.state.player.heading.cos() > 0.0);
    }

    #[test]
    fn training_switch_after_classic_clear_restores_free_movement_and_camera() {
        let mut session = GameSession::default_headless();
        session.on_key(SessionKey::F5, true);
        hold(&mut session, &[SessionKey::KeyR], 1);
        hold(&mut session, &[SessionKey::KeyA, SessionKey::KeyQ], 2);
        assert!(session.state.player.heading.sin() > 0.0);
        let saved_camera = session.training.as_ref().unwrap().camera;
        hold(&mut session, &[SessionKey::Tab], 1);
        hold(&mut session, &[SessionKey::ArrowUp], 30);

        for _ in 0..1_800 {
            if session.state.room.as_ref().unwrap().cleared {
                break;
            }
            let guard = &session.state.enemies[0];
            let alive = guard.hp > 0.0;
            let approach = alive && guard.x - session.state.player.x > 64.0;
            session.on_key(SessionKey::ArrowRight, approach);
            session.on_key(SessionKey::KeyX, alive && !approach);
            session.tick(DT);
        }
        session.on_key(SessionKey::ArrowRight, false);
        session.on_key(SessionKey::KeyX, false);
        assert!(session.state.room.as_ref().unwrap().cleared);

        hold(&mut session, &[SessionKey::Tab], 1);
        assert_eq!(session.training.as_ref().unwrap().camera, saved_camera);
        for _ in 0..40 {
            session.tick(DT);
        }
        let start = session.state.player.x;
        hold(&mut session, &[SessionKey::KeyR, SessionKey::KeyA], 2);
        assert!(session.state.player.x < start);
        assert!(session.state.player.heading.sin() < 0.0);
        hold(&mut session, &[SessionKey::ArrowRight], 2);
        assert!(session.training.as_ref().unwrap().camera.yaw > saved_camera.yaw);
    }

    #[test]
    fn training_inspection_ignores_the_lock_control_and_preserves_the_lock() {
        let mut session = GameSession::default_headless();
        approach_guard_diagonally(&mut session);
        hold(&mut session, &[SessionKey::KeyR], 1);
        hold(&mut session, &[SessionKey::KeyI], 1);
        hold(&mut session, &[SessionKey::KeyR], 1);
        hold(&mut session, &[SessionKey::KeyI], 1);

        hold(&mut session, &[SessionKey::KeyD], 1);
        assert!(session.state.player.heading.sin() < 0.0);
    }

    fn switch_view(session: &mut GameSession) {
        session.on_key(SessionKey::Tab, true);
        session.on_key(SessionKey::Tab, false);
    }

    #[test]
    fn training_classic_swing_keeps_its_starting_direction_after_switching_to_3d() {
        let mut session = GameSession::default_headless();
        session.on_key(SessionKey::F5, true);
        switch_view(&mut session);
        hold(&mut session, &[SessionKey::ArrowRight], 45);
        hold(&mut session, &[SessionKey::ArrowUp], 30);
        let before = session.state.enemies[0].hp;

        tap_attack(&mut session);
        switch_view(&mut session);
        session.tick(DT);
        switch_view(&mut session);
        hold(&mut session, &[SessionKey::ArrowLeft], 1);
        switch_view(&mut session);
        assert_eq!(session.state.player.facing, -1);
        assert_eq!(session.state.enemies[0].hp, before);

        for _ in 0..40 {
            session.tick(DT);
        }
        assert_eq!(session.state.enemies[0].hp, before - 8.0);
    }

    #[test]
    fn training_diagonal_swing_hits_once_through_repeated_view_switches() {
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
        for tick in 0..40 {
            if [0, 1, 2, 8, 9].contains(&tick) {
                switch_view(&mut session);
            }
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
    fn training_swing_aimed_away_in_3d_stays_a_miss_when_viewed_in_2d() {
        let mut session = GameSession::default_headless();
        session.on_key(SessionKey::F5, true);
        switch_view(&mut session);
        hold(&mut session, &[SessionKey::ArrowRight], 48);
        hold(&mut session, &[SessionKey::ArrowUp], 30);
        switch_view(&mut session);
        hold(&mut session, &[SessionKey::KeyS], 1);
        let before = session.state.enemies[0].hp;

        tap_attack(&mut session);
        switch_view(&mut session);
        hold(&mut session, &[SessionKey::ArrowRight], 1);
        hold(&mut session, &[], 14);
        assert_eq!(session.state.enemies[0].hp, before);

        // The next 2D attack reaches the guard and deals the second combo hit's damage.
        tap_attack(&mut session);
        hold(&mut session, &[], 40);
        assert_eq!(session.state.enemies[0].hp, before - 10.0);
    }

    #[test]
    fn training_next_combo_swing_uses_3d_rules_after_a_2d_depth_miss() {
        let mut session = GameSession::default_headless();
        approach_guard_diagonally(&mut session);
        switch_view(&mut session);
        let before = session.state.enemies[0].hp;

        tap_attack(&mut session);
        switch_view(&mut session);
        hold(&mut session, &[], 15);
        assert_eq!(session.state.enemies[0].hp, before);

        tap_attack(&mut session);
        hold(&mut session, &[], 40);
        assert_eq!(session.state.enemies[0].hp, before - 10.0);
    }

    #[test]
    fn training_2d_upslash_launches_the_guard_once_after_switching_to_3d() {
        let mut session = GameSession::default_headless();
        session.on_key(SessionKey::F5, true);
        switch_view(&mut session);
        hold(&mut session, &[SessionKey::ArrowRight], 45);
        hold(&mut session, &[SessionKey::ArrowUp], 30);
        let before = session.state.enemies[0].hp;

        hold(&mut session, &[SessionKey::KeyZ], 1);
        assert_eq!(session.state.enemies[0].hp, before);
        switch_view(&mut session);
        hold(&mut session, &[], 12);

        assert_eq!(session.state.enemies[0].hp, before - 12.0);
        assert!(!session.state.enemies[0].on_ground);
        switch_view(&mut session);
        hold(&mut session, &[], 40);
        assert_eq!(session.state.enemies[0].hp, before - 12.0);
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
