//! Post-clear 4-card reward state machine (`src/reward.js`).

use core_rs::constants::{DEFAULT_SEED, DEFAULT_STAGE};
use progress_rs::item_spec;
use serde::{Deserialize, Serialize};

pub const CARD_COUNT: usize = 4;

pub const TIME_STATS: f64 = 10.0;
pub const TIME_CHEST: f64 = 115.0 / 30.0;
pub const TIME_SPREAD: f64 = 1.2;
pub const TIME_FADE_START: f64 = 1.2;
pub const TIME_FLIP: f64 = 1.9;
pub const TIME_PROMPT: f64 = 2.0;
pub const TIME_COUNTDOWN_AT: f64 = 2.5;
pub const TIME_COUNTDOWN: f64 = 3.0;
pub const TIME_REVEAL: f64 = 3.0;
pub const TIME_FADE: f64 = 0.8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RewardPhase {
    Stats,
    Chest,
    Cards,
    Reveal,
    Fade,
    Done,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RewardState {
    pub seed: u32,
    pub stage: String,
    pub item_id: String,
    pub item: String,
    pub gold: u32,
    pub claimed: bool,
    pub phase: RewardPhase,
    pub t: f64,
    pub elapsed: f64,
    pub picked: Option<usize>,
    pub face_up: bool,
    pub countdown: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prize {
    pub item_id: String,
    pub gold: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RewardSnapshot {
    pub phase: RewardPhase,
    pub elapsed: f64,
    pub t: f64,
    pub opacity: f64,
    pub picked: Option<usize>,
    pub face_up: bool,
    pub countdown: u32,
    pub spread: f64,
    pub blue: f64,
    pub prompt_visible: bool,
    pub countdown_visible: bool,
    pub flash: f64,
    pub item_id: String,
    pub item: String,
    pub gold: u32,
    pub claimed: bool,
}

pub fn chest_duration(stage: &str) -> f64 {
    if stage == "mirkwooddeep" {
        66.0 / 30.0
    } else {
        TIME_CHEST
    }
}

const SUNDERLAND_POOL: [&str; 6] = [
    "leatherNecklace",
    "ironGreatsword",
    "syaShoulder",
    "copperRing",
    "kunicTotem",
    "ancientStaff",
];

const SUNDERLANDPOISON_POOL: [&str; 6] = [
    "guiquanBell",
    "steelKatana",
    "poisonScaleArmor",
    "antidoteHerb",
    "ironGreatsword",
    "leatherNecklace",
];

const GENERAL_STAGE_POOL: [&str; 8] = [
    "leatherNecklace",
    "ironGreatsword",
    "syaShoulder",
    "copperRing",
    "clothArmor",
    "rustyBlade",
    "ancientStaff",
    "kunicTotem",
];

fn reward_hash(seed: u32, stage: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ u64::from(seed);
    for b in stage.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^= h >> 33;
    h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
    h ^= h >> 33;
    h = h.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    h ^ (h >> 33)
}

fn seeded_stage_reward(seed: u32, stage: &str) -> (&'static str, u32) {
    let h = reward_hash(seed, stage);
    if stage == "sunderlandpoison" {
        let item_id = SUNDERLANDPOISON_POOL[(h as usize) % SUNDERLANDPOISON_POOL.len()];
        // Reference video 00006 clears for ~786G; Lv.8-11 range 700..=1599G.
        let gold = 700u32.saturating_add(((h >> 16) as u32) % 900);
        return (item_id, gold);
    }
    let pool: &[&str] = if stage == "sunderland" {
        &SUNDERLAND_POOL
    } else {
        &GENERAL_STAGE_POOL
    };
    let item_id = pool[(h as usize) % pool.len()];
    let [min_lv, max_lv] = core_rs::tables::TABLES
        .stages
        .get(stage)
        .map(|s| s.level)
        .filter(|&[lo, hi]| lo > 0 || hi > 0)
        .unwrap_or([6, 9]);
    let lv_sum = min_lv.saturating_add(max_lv);
    let base_gold = 1200u32.saturating_add(lv_sum.saturating_mul(450));
    let jitter = ((h >> 16) as u32) % 800;
    (item_id, base_gold.saturating_add(jitter))
}

pub fn create(seed: Option<u32>, stage: Option<&str>) -> Option<RewardState> {
    let st = stage.unwrap_or(DEFAULT_STAGE);
    let resolved_seed = seed.unwrap_or(DEFAULT_SEED);
    let (item_id, gold) = match st {
        "mirkwood" => ("ancientStaff", 3526),
        "mirkwooddeep" => ("kunicTotem", 6094),
        _ => seeded_stage_reward(resolved_seed, st),
    };
    let item_name = item_spec(item_id).map(|s| s.name).unwrap_or(item_id);
    Some(RewardState {
        seed: resolved_seed,
        stage: st.to_string(),
        item_id: item_id.to_string(),
        item: item_name.to_string(),
        gold,
        claimed: false,
        phase: RewardPhase::Stats,
        t: 0.0,
        elapsed: 0.0,
        picked: None,
        face_up: false,
        countdown: 3,
    })
}

fn sync_cards(reward: &mut RewardState) {
    reward.face_up = reward.t + 1e-9 >= TIME_FLIP;
    let left = TIME_COUNTDOWN - (reward.t - TIME_COUNTDOWN_AT).max(0.0);
    reward.countdown = (left - 1e-9).ceil().max(0.0) as u32;
}

pub fn fast_forward_stats(reward: &mut RewardState) -> bool {
    if reward.phase != RewardPhase::Stats {
        return false;
    }
    let remaining = (TIME_STATS - reward.t).max(0.0);
    reward.elapsed += remaining;
    reward.phase = RewardPhase::Chest;
    reward.t = 0.0;
    true
}

pub fn pick(reward: &mut RewardState, index: usize) -> bool {
    if reward.phase != RewardPhase::Cards || reward.picked.is_some() || !reward.face_up {
        return false;
    }
    if index >= CARD_COUNT {
        return false;
    }
    reward.picked = Some(index);
    reward.phase = RewardPhase::Reveal;
    reward.t = 0.0;
    true
}

pub fn step(reward: &mut RewardState, dt: f64) {
    if !dt.is_finite() || dt <= 0.0 {
        return;
    }
    reward.elapsed += dt;
    let mut remaining = dt;
    while remaining > 0.0 {
        let limit = match reward.phase {
            RewardPhase::Stats => TIME_STATS,
            RewardPhase::Chest => chest_duration(&reward.stage),
            RewardPhase::Cards => TIME_COUNTDOWN_AT + TIME_COUNTDOWN,
            RewardPhase::Reveal => TIME_REVEAL,
            RewardPhase::Fade => TIME_FADE,
            RewardPhase::Done => f64::INFINITY,
        };
        let advance = remaining.min((limit - reward.t).max(0.0));
        reward.t += advance;
        remaining -= advance;
        if reward.phase == RewardPhase::Cards {
            sync_cards(reward);
        }
        if reward.t + 1e-9 < limit {
            break;
        }
        match reward.phase {
            RewardPhase::Stats => reward.phase = RewardPhase::Chest,
            RewardPhase::Chest => {
                reward.phase = RewardPhase::Cards;
                reward.face_up = false;
                reward.countdown = 3;
            }
            RewardPhase::Cards => {
                pick(reward, 0);
            }
            RewardPhase::Reveal => reward.phase = RewardPhase::Fade,
            RewardPhase::Fade => reward.phase = RewardPhase::Done,
            RewardPhase::Done => {}
        }
        reward.t = 0.0;
    }
}

pub fn take_prize(reward: &mut RewardState) -> Option<Prize> {
    if reward.picked.is_none() || reward.claimed {
        return None;
    }
    if !matches!(
        reward.phase,
        RewardPhase::Reveal | RewardPhase::Fade | RewardPhase::Done
    ) {
        return None;
    }
    reward.claimed = true;
    Some(Prize {
        item_id: reward.item_id.clone(),
        gold: reward.gold,
    })
}

pub fn snapshot(reward: &RewardState) -> RewardSnapshot {
    let opacity = match reward.phase {
        RewardPhase::Done => 0.0,
        RewardPhase::Fade => 1.0 - (reward.t / TIME_FADE).clamp(0.0, 1.0),
        _ => 1.0,
    };
    let spread = if reward.phase == RewardPhase::Cards {
        (reward.t / TIME_SPREAD).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let blue = if reward.phase == RewardPhase::Cards {
        1.0 - ((reward.t - TIME_FADE_START) / (TIME_FLIP - TIME_FADE_START)).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let flash = if reward.phase == RewardPhase::Cards {
        1.0 - (reward.t / 0.7).clamp(0.0, 1.0)
    } else {
        0.0
    };
    RewardSnapshot {
        phase: reward.phase,
        elapsed: (reward.elapsed * 1000.0).round() / 1000.0,
        t: (reward.t * 1000.0).round() / 1000.0,
        opacity,
        picked: reward.picked,
        face_up: reward.face_up,
        countdown: reward.countdown,
        spread,
        blue,
        prompt_visible: reward.phase == RewardPhase::Cards && reward.t + 1e-9 >= TIME_PROMPT,
        countdown_visible: reward.phase == RewardPhase::Cards
            && reward.t + 1e-9 >= TIME_COUNTDOWN_AT,
        flash,
        item_id: reward.item_id.clone(),
        item: reward.item.clone(),
        gold: reward.gold,
        claimed: reward.claimed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reward_flow() {
        let mut r = create(Some(42), Some("mirkwood")).expect("reward");
        assert_eq!(r.phase, RewardPhase::Stats);
        step(&mut r, 10.0);
        assert_eq!(r.phase, RewardPhase::Chest);
        step(&mut r, TIME_CHEST);
        assert_eq!(r.phase, RewardPhase::Cards);
        assert!(!pick(&mut r, 1)); // not faceUp yet
        step(&mut r, 2.0);
        assert!(r.face_up);
        assert!(pick(&mut r, 2));
        assert_eq!(r.phase, RewardPhase::Reveal);
        let p = take_prize(&mut r).expect("prize");
        assert_eq!(p.gold, 3526);
        assert!(take_prize(&mut r).is_none());
    }

    #[test]
    fn test_all_stages_generate_seeded_card_flip_rewards_and_preserve_reference_stages() {
        let mw = create(Some(42), Some("mirkwood")).expect("mirkwood reward");
        assert_eq!(mw.item_id, "ancientStaff");
        assert_eq!(mw.item, "古老的法杖");
        assert_eq!(mw.gold, 3526);

        let mwd = create(Some(99), Some("mirkwooddeep")).expect("mirkwooddeep reward");
        assert_eq!(mwd.item_id, "kunicTotem");
        assert_eq!(mwd.item, "古老的库尼族图腾");
        assert_eq!(mwd.gold, 6094);

        for stage_id in core_rs::tables::TABLES.stages.keys() {
            let rw = create(Some(1234), Some(stage_id))
                .unwrap_or_else(|| panic!("stage {stage_id} must generate a card-flip reward"));
            let spec = item_spec(&rw.item_id)
                .unwrap_or_else(|| panic!("reward item_id {} must exist in ITEMS", rw.item_id));
            assert_eq!(rw.item, spec.name);
            assert!(rw.gold > 0, "stage {stage_id} reward gold must be positive");
            assert_eq!(rw.phase, RewardPhase::Stats);

            // Deterministic for the same (seed, stage)
            let rw_repeat = create(Some(1234), Some(stage_id)).expect("repeat reward");
            assert_eq!(rw.item_id, rw_repeat.item_id);
            assert_eq!(rw.gold, rw_repeat.gold);
        }

        // Sunderland and higher-level stages scale gold with stage level
        let sun = create(Some(7), Some("sunderland")).expect("sunderland reward");
        let dark = create(Some(7), Some("sunderlanddark")).expect("sunderlanddark reward");
        assert!(
            sun.gold > mw.gold,
            "sunderland gold ({}) should exceed mirkwood ({})",
            sun.gold,
            mw.gold
        );
        assert!(
            dark.gold > sun.gold,
            "sunderlanddark gold ({}) should exceed sunderland ({})",
            dark.gold,
            sun.gold
        );

        // Different seeds produce varied Sunderland rewards
        let distinct_items: std::collections::HashSet<String> = (1..=32)
            .map(|seed| {
                create(Some(seed), Some("sunderland"))
                    .expect("sunderland reward")
                    .item_id
            })
            .collect();
        assert!(
            distinct_items.len() >= 2,
            "sunderland reward pool should vary across seeds, got: {distinct_items:?}"
        );
    }

    #[test]
    fn test_fast_forward_stats_advances_only_from_stats_to_chest() {
        let mut r = create(Some(17), Some("sunderland")).expect("sunderland reward");
        step(&mut r, 1.5);
        assert_eq!(r.phase, RewardPhase::Stats);

        assert!(fast_forward_stats(&mut r));
        assert_eq!(r.phase, RewardPhase::Chest);
        assert!((r.t - 0.0).abs() < 1e-9);
        assert!((r.elapsed - TIME_STATS).abs() < 1e-9);

        // Calling again in Chest, Cards, Reveal, Fade, Done must be a no-op.
        assert!(!fast_forward_stats(&mut r));
        assert_eq!(r.phase, RewardPhase::Chest);

        step(&mut r, TIME_CHEST);
        assert_eq!(r.phase, RewardPhase::Cards);
        assert!(!fast_forward_stats(&mut r));
        assert_eq!(r.phase, RewardPhase::Cards);

        step(&mut r, TIME_FLIP);
        assert!(pick(&mut r, 1));
        assert_eq!(r.phase, RewardPhase::Reveal);
        assert!(!fast_forward_stats(&mut r));
        assert_eq!(r.phase, RewardPhase::Reveal);

        step(&mut r, TIME_REVEAL);
        assert_eq!(r.phase, RewardPhase::Fade);
        assert!(!fast_forward_stats(&mut r));
        assert_eq!(r.phase, RewardPhase::Fade);

        step(&mut r, TIME_FADE);
        assert_eq!(r.phase, RewardPhase::Done);
        assert!(!fast_forward_stats(&mut r));
        assert_eq!(r.phase, RewardPhase::Done);
    }

    #[test]
    fn test_sunderlandpoison_independent_reward_pool_contains_guiquan_bell_and_lv8_11_gold() {
        let allowed = [
            "guiquanBell",
            "steelKatana",
            "poisonScaleArmor",
            "antidoteHerb",
            "ironGreatsword",
            "leatherNecklace",
        ];
        let mut seen = std::collections::HashSet::new();
        let mut bell_seed = None;
        for seed in 1..=64u32 {
            let rw = create(Some(seed), Some("sunderlandpoison"))
                .expect("sunderlandpoison must create reward");
            assert!(
                allowed.contains(&rw.item_id.as_str()),
                "unexpected item {} in sunderlandpoison pool (seed={seed})",
                rw.item_id
            );
            assert!(
                (700..=1600).contains(&rw.gold),
                "sunderlandpoison gold {} out of Lv.8-11 range 700..=1600 (seed={seed})",
                rw.gold
            );
            if rw.item_id == "guiquanBell" {
                assert_eq!(rw.item, "归泉之铃");
                bell_seed.get_or_insert(seed);
            }
            seen.insert(rw.item_id);
        }
        assert!(
            bell_seed.is_some(),
            "sunderlandpoison reward pool must include reference item 归泉之铃 (guiquanBell)"
        );
        assert!(
            seen.len() >= 4,
            "sunderlandpoison reward pool should yield varied items across seeds, got {seen:?}"
        );
    }
}
