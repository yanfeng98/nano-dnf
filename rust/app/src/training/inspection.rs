use super::axis;
use crate::session::SessionKey;
use render_rs::training::{CharacterInspection, InspectionFocus};
use std::collections::HashSet;

pub(super) fn frame(view: &mut CharacterInspection, key: SessionKey) {
    let focus = match key {
        SessionKey::Digit1 => InspectionFocus::Whole,
        SessionKey::Digit2 => InspectionFocus::Face,
        SessionKey::Digit3 if view.focus == InspectionFocus::FreeHand => {
            InspectionFocus::WeaponHand
        }
        SessionKey::Digit3 => InspectionFocus::FreeHand,
        SessionKey::Digit4 => InspectionFocus::Weapon,
        SessionKey::Digit5 => InspectionFocus::Armor,
        SessionKey::Digit6 => InspectionFocus::Boots,
        _ => return,
    };
    view.frame(focus);
}

pub(super) fn update(view: &mut CharacterInspection, held: &HashSet<SessionKey>, dt: f64) {
    view.orbit(
        axis(held, SessionKey::ArrowRight, SessionKey::ArrowLeft) * 1.65 * dt,
        axis(held, SessionKey::ArrowUp, SessionKey::ArrowDown) * dt,
        axis(held, SessionKey::KeyE, SessionKey::KeyQ) * 2.45 * dt,
    );
    view.pan(
        axis(held, SessionKey::KeyD, SessionKey::KeyA) * dt,
        axis(held, SessionKey::KeyW, SessionKey::KeyS) * dt,
    );
}
