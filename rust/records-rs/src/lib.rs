//! Per-stage, per-seed run records (`src/records.js`).

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_SEEDS: usize = 40;
pub const DEFAULT_STAGE: &str = "mirkwood";
pub const DEFAULT_DIFFICULTY: u8 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordEntry {
    pub seconds: f64,
    pub level: u32,
    pub clears: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordStore {
    pub schema_version: u32,
    pub runs: u32,
    pub seeds: IndexMap<String, RecordEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BestOverall {
    pub stage: String,
    pub difficulty: u8,
    pub seed: u32,
    pub seconds: f64,
    pub level: u32,
    pub clears: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunInput<'a> {
    pub stage: Option<&'a str>,
    pub seed: Option<u32>,
    pub seconds: f64,
    pub level: u32,
    pub updated_at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordResult {
    pub store: RecordStore,
    pub improved: bool,
    pub entry: Option<RecordEntry>,
}

/// Normalize a numeric or decimal-string seed into `0..=0xffffffff`.
pub fn normalize_seed(seed_num: Option<f64>, seed_str: Option<&str>) -> Option<u32> {
    if let Some(n) = seed_num {
        if n.is_finite() && n.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&n) {
            return Some(n as u32);
        }
        return None;
    }
    let s = seed_str?;
    if s.is_empty() || s.len() > 10 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse::<u32>().ok()
}

/// Normalize a lowercase stage slug (`[a-z][a-z0-9]*`).
pub fn normalize_stage(stage: Option<&str>) -> Option<String> {
    let trimmed = stage?.trim();
    let mut bytes = trimmed.bytes();
    let first = bytes.next()?;
    if !first.is_ascii_lowercase() {
        return None;
    }
    if bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit()) {
        Some(trimmed.to_string())
    } else {
        None
    }
}

/// Clamp a difficulty tier into `1..=4` (`1=普通级..=4=王者级`).
pub fn normalize_difficulty(difficulty: u8) -> u8 {
    difficulty.clamp(1, 4)
}

fn parse_difficulty_segment(seg: &str) -> Option<u8> {
    let digits = seg.strip_prefix('d').unwrap_or(seg);
    let tier = digits.parse::<u8>().ok()?;
    if (1..=4).contains(&tier) {
        Some(tier)
    } else {
        None
    }
}

/// Build canonical `<stage>:<difficulty>:<seed>` key.
pub fn key_for_difficulty(stage: Option<&str>, difficulty: u8, seed: u32) -> String {
    let stage_name = normalize_stage(stage).unwrap_or_else(|| DEFAULT_STAGE.to_string());
    let tier = normalize_difficulty(difficulty);
    format!("{stage_name}:{tier}:{seed}")
}

/// Build canonical `<stage>:1:<seed>` key for Normal tier 1.
pub fn key_for(stage: Option<&str>, seed: u32) -> String {
    key_for_difficulty(stage, DEFAULT_DIFFICULTY, seed)
}

/// Parse `<stage>:<difficulty>:<seed>`, legacy `<stage>:<seed>`, or legacy bare `<seed>` key.
/// Legacy keys without a difficulty segment map to Normal tier `1`.
pub fn parse_key_with_difficulty(key: &str) -> Option<(String, u8, u32)> {
    let parts: Vec<&str> = key.split(':').collect();
    match parts.len() {
        1 => {
            let seed = normalize_seed(None, Some(parts[0]))?;
            Some((DEFAULT_STAGE.to_string(), DEFAULT_DIFFICULTY, seed))
        }
        2 => {
            let stage = normalize_stage(Some(parts[0]))?;
            let seed = normalize_seed(None, Some(parts[1]))?;
            Some((stage, DEFAULT_DIFFICULTY, seed))
        }
        3 => {
            let stage = normalize_stage(Some(parts[0]))?;
            let tier = parse_difficulty_segment(parts[1])?;
            let seed = normalize_seed(None, Some(parts[2]))?;
            Some((stage, tier, seed))
        }
        _ => None,
    }
}

/// Parse `<stage>:<difficulty>:<seed>`, `<stage>:<seed>`, or legacy bare `<seed>` key.
pub fn parse_key(key: &str) -> Option<(String, u32)> {
    parse_key_with_difficulty(key).map(|(stage, _, seed)| (stage, seed))
}

pub fn empty_store() -> RecordStore {
    RecordStore {
        schema_version: SCHEMA_VERSION,
        runs: 0,
        seeds: IndexMap::new(),
    }
}

fn improves_record(seconds: f64, level: u32, previous: Option<&RecordEntry>) -> bool {
    match previous {
        None => true,
        Some(prev) => seconds < prev.seconds || (seconds == prev.seconds && level > prev.level),
    }
}

fn normalize_raw_entry(raw: &serde_json::Value) -> Option<RecordEntry> {
    let obj = raw.as_object()?;
    let seconds = obj.get("seconds")?.as_f64()?;
    if !seconds.is_finite() || seconds <= 0.0 {
        return None;
    }
    let level = obj
        .get("level")
        .and_then(|v| v.as_f64())
        .map(|n| n.floor())
        .filter(|n| n.is_finite() && *n > 0.0)
        .map(|n| n as u32)
        .unwrap_or(1);
    let clears = obj
        .get("clears")
        .and_then(|v| v.as_f64())
        .map(|n| n.floor())
        .filter(|n| n.is_finite() && *n > 0.0)
        .map(|n| n as u32)
        .unwrap_or(1);
    let updated_at = obj
        .get("updatedAt")
        .and_then(|v| v.as_f64())
        .map(|n| n.floor())
        .filter(|n| n.is_finite() && *n > 0.0)
        .map(|n| n as u64);
    Some(RecordEntry {
        seconds,
        level,
        clears,
        updated_at,
    })
}

/// Deserialize JSON into a normalized `RecordStore`.
pub fn deserialize(text: &str) -> RecordStore {
    let mut store = empty_store();
    if text.is_empty() {
        return store;
    }
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(text) else {
        return store;
    };
    let Some(obj) = parsed.as_object() else {
        return store;
    };
    if obj.get("schemaVersion").and_then(|v| v.as_u64()) != Some(u64::from(SCHEMA_VERSION)) {
        return store;
    }
    if let Some(runs) = obj.get("runs").and_then(|v| v.as_f64()) {
        let r = runs.floor();
        if r.is_finite() && r > 0.0 {
            store.runs = r as u32;
        }
    }
    if let Some(seeds) = obj.get("seeds").and_then(|v| v.as_object()) {
        for (key, val) in seeds {
            let Some((stage, difficulty, seed)) = parse_key_with_difficulty(key) else {
                continue;
            };
            let Some(entry) = normalize_raw_entry(val) else {
                continue;
            };
            let canonical = key_for_difficulty(Some(&stage), difficulty, seed);
            if let Some(previous) = store.seeds.get(&canonical).cloned() {
                let mut winner = if improves_record(entry.seconds, entry.level, Some(&previous)) {
                    entry.clone()
                } else {
                    previous.clone()
                };
                winner.clears = previous.clears.max(entry.clears);
                let max_upd = previous
                    .updated_at
                    .unwrap_or(0)
                    .max(entry.updated_at.unwrap_or(0));
                winner.updated_at = if max_upd > 0 { Some(max_upd) } else { None };
                store.seeds.insert(canonical, winner);
            } else {
                store.seeds.insert(canonical, entry);
            }
        }
    }
    store
}

pub fn serialize(store: &RecordStore) -> String {
    serde_json::to_string(store).unwrap_or_else(|_| "{}".to_string())
}

pub fn best_for_difficulty<'a>(
    store: &'a RecordStore,
    stage: Option<&str>,
    difficulty: u8,
    seed: u32,
) -> Option<&'a RecordEntry> {
    let key = key_for_difficulty(stage, difficulty, seed);
    store.seeds.get(&key)
}

pub fn best<'a>(store: &'a RecordStore, stage: Option<&str>, seed: u32) -> Option<&'a RecordEntry> {
    best_for_difficulty(store, stage, DEFAULT_DIFFICULTY, seed)
}

/// Fastest clear across the store (optionally filtered to one valid stage and/or difficulty tier).
pub fn best_overall_for_difficulty(
    store: &RecordStore,
    stage: Option<&str>,
    difficulty: Option<u8>,
) -> Option<BestOverall> {
    let wanted_stage = match stage {
        Some(s) => Some(normalize_stage(Some(s))?),
        None => None,
    };
    let wanted_diff = difficulty.map(normalize_difficulty);
    let mut winner: Option<BestOverall> = None;
    for (key, entry) in &store.seeds {
        let Some((spot_stage, spot_diff, spot_seed)) = parse_key_with_difficulty(key) else {
            continue;
        };
        if !entry.seconds.is_finite() || entry.seconds <= 0.0 {
            continue;
        }
        if let Some(ref w) = wanted_stage {
            if &spot_stage != w {
                continue;
            }
        }
        if let Some(wd) = wanted_diff {
            if spot_diff != wd {
                continue;
            }
        }
        let better = match &winner {
            None => true,
            Some(w) => {
                entry.seconds < w.seconds
                    || (entry.seconds == w.seconds
                        && (spot_seed < w.seed
                            || (spot_seed == w.seed && spot_diff < w.difficulty)))
            }
        };
        if better {
            winner = Some(BestOverall {
                stage: spot_stage,
                difficulty: spot_diff,
                seed: spot_seed,
                seconds: entry.seconds,
                level: entry.level,
                clears: entry.clears,
            });
        }
    }
    winner
}

/// Fastest clear across the store (optionally filtered to one valid stage, across all difficulties).
pub fn best_overall(store: &RecordStore, stage: Option<&str>) -> Option<BestOverall> {
    best_overall_for_difficulty(store, stage, None)
}

fn prune(seeds: &mut IndexMap<String, RecordEntry>) {
    if seeds.len() <= MAX_SEEDS {
        return;
    }
    let mut keys: Vec<String> = seeds.keys().cloned().collect();
    keys.sort_by_key(|k| seeds.get(k).and_then(|e| e.updated_at).unwrap_or(0));
    let remove_count = keys.len() - MAX_SEEDS;
    for key in keys.into_iter().take(remove_count) {
        seeds.shift_remove(&key);
    }
}

/// Fold one cleared run at `difficulty` (`1..=4`) into the store.
pub fn record_for_difficulty(
    store: &RecordStore,
    run: &RunInput<'_>,
    difficulty: u8,
) -> RecordResult {
    let Some(seed) = run.seed else {
        return RecordResult {
            store: store.clone(),
            improved: false,
            entry: None,
        };
    };
    if !run.seconds.is_finite() || run.seconds <= 0.0 || run.level == 0 {
        return RecordResult {
            store: store.clone(),
            improved: false,
            entry: None,
        };
    }
    let key = key_for_difficulty(run.stage, difficulty, seed);
    let mut seeds = store.seeds.clone();
    let previous = seeds.get(&key).cloned();
    let improved = improves_record(run.seconds, run.level, previous.as_ref());
    let clears = previous.as_ref().map(|p| p.clears).unwrap_or(0) + 1;
    let entry = RecordEntry {
        seconds: if improved {
            run.seconds
        } else {
            previous.as_ref().map(|p| p.seconds).unwrap_or(run.seconds)
        },
        level: if improved {
            run.level
        } else {
            previous.as_ref().map(|p| p.level).unwrap_or(run.level)
        },
        clears,
        updated_at: run
            .updated_at
            .filter(|&u| u > 0)
            .or_else(|| previous.as_ref().and_then(|p| p.updated_at)),
    };
    seeds.insert(key, entry.clone());
    prune(&mut seeds);
    RecordResult {
        store: RecordStore {
            schema_version: SCHEMA_VERSION,
            runs: store.runs + 1,
            seeds,
        },
        improved,
        entry: Some(entry),
    }
}

/// Fold one cleared run into the store at Normal tier 1.
pub fn record(store: &RecordStore, run: &RunInput<'_>) -> RecordResult {
    record_for_difficulty(store, run, DEFAULT_DIFFICULTY)
}

/// Format seconds as `m:ss.t` (tenths).
pub fn format_seconds(seconds: f64) -> String {
    if !seconds.is_finite() || seconds <= 0.0 {
        return "--".to_string();
    }
    let total = (seconds * 10.0 + 1e-6).floor() as u64;
    let minutes = total / 600;
    let rest = total - minutes * 600;
    let whole = rest / 10;
    let tenths = rest - whole * 10;
    format!("{minutes}:{whole:02}.{tenths}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_record_and_improve() {
        let s0 = empty_store();
        let r1 = record(
            &s0,
            &RunInput {
                stage: Some("mirkwood"),
                seed: Some(12345),
                seconds: 44.4,
                level: 3,
                updated_at: Some(100),
            },
        );
        assert!(r1.improved);
        assert_eq!(r1.store.runs, 1);
        assert_eq!(format_seconds(44.4), "0:44.4");

        let r2 = record(
            &r1.store,
            &RunInput {
                stage: Some("mirkwood"),
                seed: Some(12345),
                seconds: 50.0,
                level: 4,
                updated_at: Some(200),
            },
        );
        assert!(!r2.improved);
        assert_eq!(r2.entry.as_ref().map(|e| e.clears), Some(2));
        assert_eq!(r2.entry.as_ref().map(|e| e.seconds), Some(44.4));
    }

    #[test]
    fn test_legacy_bare_key_merges() {
        let json = r#"{"schemaVersion":1,"runs":2,"seeds":{"42":{"seconds":30,"level":2,"clears":1},"mirkwood:42":{"seconds":25,"level":3,"clears":2}}}"#;
        let store = deserialize(json);
        let entry = best(&store, Some("mirkwood"), 42);
        assert_eq!(entry.map(|e| e.seconds), Some(25.0));
        assert_eq!(entry.map(|e| e.clears), Some(2));
    }

    #[test]
    fn test_per_difficulty_records_and_best_overall_for_difficulty() {
        let s0 = empty_store();
        let r_norm = record_for_difficulty(
            &s0,
            &RunInput {
                stage: Some("sunderland"),
                seed: Some(777),
                seconds: 40.0,
                level: 8,
                updated_at: Some(100),
            },
            1,
        );
        let r_exp = record_for_difficulty(
            &r_norm.store,
            &RunInput {
                stage: Some("sunderland"),
                seed: Some(777),
                seconds: 55.5,
                level: 8,
                updated_at: Some(200),
            },
            2,
        );
        let r_king = record_for_difficulty(
            &r_exp.store,
            &RunInput {
                stage: Some("sunderland"),
                seed: Some(888),
                seconds: 62.0,
                level: 9,
                updated_at: Some(300),
            },
            4,
        );

        assert_eq!(
            best_for_difficulty(&r_king.store, Some("sunderland"), 1, 777).map(|e| e.seconds),
            Some(40.0)
        );
        assert_eq!(
            best_for_difficulty(&r_king.store, Some("sunderland"), 2, 777).map(|e| e.seconds),
            Some(55.5)
        );
        assert_eq!(
            best_for_difficulty(&r_king.store, Some("sunderland"), 4, 888).map(|e| e.seconds),
            Some(62.0)
        );
        assert!(best_for_difficulty(&r_king.store, Some("sunderland"), 3, 777).is_none());

        let best_exp = best_overall_for_difficulty(&r_king.store, Some("sunderland"), Some(2))
            .expect("expert best");
        assert_eq!(best_exp.stage, "sunderland");
        assert_eq!(best_exp.difficulty, 2);
        assert_eq!(best_exp.seed, 777);
        assert_eq!(best_exp.seconds, 55.5);

        let best_king = best_overall_for_difficulty(&r_king.store, Some("sunderland"), Some(4))
            .expect("king best");
        assert_eq!(best_king.difficulty, 4);
        assert_eq!(best_king.seed, 888);

        let best_any = best_overall(&r_king.store, Some("sunderland")).expect("overall best");
        assert_eq!(best_any.difficulty, 1);
        assert_eq!(best_any.seconds, 40.0);

        // Round-trip serialization preserves per-difficulty separation
        let json = serialize(&r_king.store);
        let reloaded = deserialize(&json);
        assert_eq!(
            best_for_difficulty(&reloaded, Some("sunderland"), 2, 777).map(|e| e.seconds),
            Some(55.5)
        );
        assert_eq!(
            best_for_difficulty(&reloaded, Some("sunderland"), 4, 888).map(|e| e.seconds),
            Some(62.0)
        );
    }

    #[test]
    fn test_legacy_stage_seed_key_maps_to_normal_tier_1() {
        let json = r#"{"schemaVersion":1,"runs":3,"seeds":{"sunderland:101":{"seconds":48.0,"level":7,"clears":1},"sunderland:1:101":{"seconds":42.0,"level":8,"clears":2},"sunderland:2:101":{"seconds":60.0,"level":8,"clears":1}}}"#;
        let store = deserialize(json);
        assert_eq!(
            parse_key_with_difficulty("sunderland:101"),
            Some(("sunderland".to_string(), 1, 101))
        );
        assert_eq!(
            best_for_difficulty(&store, Some("sunderland"), 1, 101).map(|e| e.seconds),
            Some(42.0)
        );
        assert_eq!(
            best_for_difficulty(&store, Some("sunderland"), 2, 101).map(|e| e.seconds),
            Some(60.0)
        );
    }
}
