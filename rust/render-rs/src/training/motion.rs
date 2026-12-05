use core_rs::combat::{death_lie, smoke_life};
use core_rs::constants::{PHYSICS_JUMP_VELOCITY, PLAYER_HURT_STUN};
use core_rs::types::{Enemy, Player, State};
use core_rs::TABLES;
use std::f64::consts::FRAC_PI_2;

/// Ground travel advances the two gait cycles. Hit-stop and pause leave them still.
#[derive(Clone, Copy, Debug, Default)]
pub struct MotionCycles {
    player: f64,
    goblin: f64,
    defeated_for: f64,
}

impl MotionCycles {
    pub fn positions(state: &State) -> [(f64, f64); 2] {
        [
            (state.player.x, state.player.z),
            state
                .enemies
                .first()
                .map_or((0.0, 0.0), |enemy| (enemy.x, enemy.z)),
        ]
    }

    pub fn advance(&mut self, previous: [(f64, f64); 2], state: &State, dt: f64) {
        let distance =
            |before: (f64, f64), after: (f64, f64)| (after.0 - before.0).hypot(after.1 - before.1);
        let current = Self::positions(state);
        let player = &state.player;
        if player.on_ground && !player.dead && player.hurt_timer <= 0.0 {
            let cycle_length = if player.dashing { 88.0 } else { 64.0 };
            self.player = (self.player + distance(previous[0], current[0]) / cycle_length).fract();
        }
        if player.dead {
            self.defeated_for += dt;
        }
        if state.enemies.first().is_some_and(|enemy| {
            enemy.on_ground && !enemy.dead && enemy.hurt_timer <= 0.0 && enemy.attack_timer <= 0.0
        }) {
            self.goblin = (self.goblin + distance(previous[1], current[1]) / 51.0).fract();
        }
    }
}

// The clip order matches MODEL_SPECS in scripts/bake-forest-duel.py.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PlayerClip {
    Idle,
    Walk,
    Run,
    Slash,
    Reverse,
    Heavy,
    Up,
    Jump,
    AirSlash,
    Hurt,
    Fall,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum GoblinClip {
    Idle,
    Walk,
    Swipe,
    Hurt,
    Airborne,
    Fall,
}

fn phase(remaining: f64, duration: f64) -> f32 {
    (1.0 - remaining / duration.max(f64::EPSILON)).clamp(0.0, 1.0) as f32
}

/// Match the authored contact pose to the actual impact even when windups vary.
fn contact_phase(elapsed: f32, contact: f32, authored: f32) -> f32 {
    let contact = contact.clamp(0.01, 0.99);
    if elapsed < contact {
        elapsed * authored / contact
    } else {
        authored + (elapsed - contact) * (1.0 - authored) / (1.0 - contact)
    }
}

pub(super) fn player_pose(
    player: &Player,
    time: f64,
    motion: MotionCycles,
) -> (PlayerClip, f32, f32) {
    let facing = f64::from(player.facing) * FRAC_PI_2;
    let idle = (time * 0.65).fract() as f32;
    let (clip, progress, heading) = if player.dead {
        (
            PlayerClip::Fall,
            (motion.defeated_for / 0.24).min(1.0) as f32,
            player.heading,
        )
    } else if player.hurt_timer > 0.0 {
        (
            PlayerClip::Hurt,
            phase(player.hurt_timer, PLAYER_HURT_STUN),
            player.heading,
        )
    } else if player.skill_timer > 0.0 {
        let skill = player
            .skill_id
            .as_deref()
            .and_then(|id| TABLES.skills.get(id));
        let clip = match player.skill_id.as_deref() {
            Some("upSlash") => PlayerClip::Up,
            Some("ghostSlash" | "normalWave" | "crossSlash" | "waveWheelSlasher") => {
                PlayerClip::Reverse
            }
            Some("mountainBreaker" | "mountainRift" | "silverFall" | "hellbenterSlam") => {
                PlayerClip::Heavy
            }
            Some("tripleSlash" | "bloodSword" | "bloodyRave") => PlayerClip::Slash,
            Some("backstep") => PlayerClip::Jump,
            _ => PlayerClip::Idle,
        };
        if let Some(skill) = skill.filter(|_| clip != PlayerClip::Idle) {
            let elapsed = phase(player.skill_timer, skill.duration);
            let progress = match clip {
                PlayerClip::Jump => elapsed,
                _ => contact_phase(elapsed, (skill.active_from / skill.duration) as f32, 0.32),
            };
            (clip, progress, facing)
        } else {
            (PlayerClip::Idle, idle, player.heading)
        }
    } else if player.attack_timer > 0.0 {
        let clip = if !player.on_ground {
            PlayerClip::AirSlash
        } else {
            match player.combo_index {
                1 => PlayerClip::Reverse,
                2 => PlayerClip::Heavy,
                _ => PlayerClip::Slash,
            }
        };
        let elapsed = phase(player.attack_timer, player.attack_duration);
        let contact = core_rs::constants::PLAYER_ATTACK_ACTIVE_FROM as f32;
        (
            clip,
            contact_phase(elapsed, contact, 0.32),
            player.swing_direction.heading_3d().unwrap_or(facing),
        )
    } else if !player.on_ground {
        let jump = ((player.vy / PHYSICS_JUMP_VELOCITY - 1.0) * -0.5).clamp(0.0, 1.0);
        (PlayerClip::Jump, jump as f32, player.heading)
    } else if player.vx.hypot(player.vz) > 1.0 {
        let clip = if player.dashing {
            PlayerClip::Run
        } else {
            PlayerClip::Walk
        };
        (clip, motion.player as f32, player.heading)
    } else {
        (PlayerClip::Idle, idle, player.heading)
    };
    (clip, progress, heading as f32)
}

pub(super) fn goblin_pose(enemy: &Enemy, time: f64, motion: MotionCycles) -> (GoblinClip, f32) {
    if enemy.dead {
        let elapsed = death_lie(enemy) + smoke_life(enemy) - enemy.dying;
        (GoblinClip::Fall, (elapsed / 0.24).clamp(0.0, 1.0) as f32)
    } else if !enemy.on_ground {
        (GoblinClip::Airborne, 0.0)
    } else if enemy.knockdown > 0.0 {
        (GoblinClip::Fall, 1.0)
    } else if enemy.hurt_timer > 0.0 {
        (GoblinClip::Hurt, phase(enemy.hurt_timer, 0.24))
    } else if enemy.attack_timer > 0.0 {
        let elapsed = phase(enemy.attack_timer, enemy.attack_duration);
        let contact = (enemy.attack_windup / enemy.attack_duration) as f32;
        (GoblinClip::Swipe, contact_phase(elapsed, contact, 0.56))
    } else if enemy.vx.hypot(enemy.vz) > 1.0 {
        (GoblinClip::Walk, motion.goblin as f32)
    } else {
        (GoblinClip::Idle, (time * 0.70).fract() as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combo_air_slash_and_upslash_have_distinct_clips() {
        let mut state = core_rs::training::create_training_state();
        let motion = MotionCycles::default();
        let player = &mut state.player;
        player.attack_duration = 0.4;
        player.attack_timer = 0.28;

        for (index, expected) in [PlayerClip::Slash, PlayerClip::Reverse, PlayerClip::Heavy]
            .into_iter()
            .enumerate()
        {
            player.combo_index = index;
            let (clip, progress, _) = player_pose(player, 0.0, motion);
            assert_eq!(clip, expected);
            assert!((progress - 0.32).abs() < 0.001);
        }
        player.on_ground = false;
        assert_eq!(player_pose(player, 0.0, motion).0, PlayerClip::AirSlash);

        let skill = &TABLES.skills["upSlash"];
        player.attack_timer = 0.0;
        player.skill_id = Some(skill.id.clone());
        player.skill_timer = skill.duration - skill.active_from;
        let (clip, progress, _) = player_pose(player, 0.0, motion);
        assert_eq!(clip, PlayerClip::Up);
        assert!((progress - 0.32).abs() < 0.001);
    }

    #[test]
    fn goblin_swipe_at_actual_windup_uses_its_contact_pose() {
        let mut state = core_rs::training::create_training_state();
        let enemy = &mut state.enemies[0];
        enemy.attack_timer = enemy.attack_duration - enemy.attack_windup;
        let (clip, progress) = goblin_pose(enemy, 0.0, MotionCycles::default());
        assert_eq!(clip, GoblinClip::Swipe);
        assert!((progress - 0.56).abs() < 0.001);
    }
}
