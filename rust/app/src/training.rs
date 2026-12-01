//! Session data that exists only while the player is in the training room.

mod inspection;

use crate::session::SessionKey;
use core_rs::types::{Input, State};
use render_rs::training::{CharacterInspection, TrainingCamera};
use std::collections::HashSet;

pub struct TrainingRoom {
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
            jump: std::mem::take(&mut self.pending_jump),
            ..Input::default()
        }
    }
}

fn axis(held: &HashSet<SessionKey>, positive: SessionKey, negative: SessionKey) -> f64 {
    f64::from(i32::from(held.contains(&positive)) - i32::from(held.contains(&negative)))
}
