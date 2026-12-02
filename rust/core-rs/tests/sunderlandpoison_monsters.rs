//! Integration tests for `猛毒雷鸣废墟` (`sunderlandpoison`) main-route monster
//! species, counts, levels, and display labels against `00006-猛毒雷鸣废墟.mp4` (Ticket #16).
//!
//! Seams under test:
//! - `core_rs::TABLES` (`enemy_types`, `stages["sunderlandpoison"]`) and `core_rs::create_state`
//!   + `core_rs::enemy::create_enemy` display labels.

use core_rs::enemy::create_enemy;
use core_rs::{create_state, CreateStateOptions, TABLES};
use std::collections::BTreeMap;

#[test]
fn sunderlandpoison_enemy_labels_match_native_names() {
    let expected = [
        ("goblinBlue", "青哥布林"),
        ("throwerElite", "投掷十夫长"),
        ("frostGoblin", "冰霜哥布林"),
        ("sirogaru", "萤光猫妖"),
        ("kurogaru", "暗咒猫妖"),
        ("kurogaruChampion", "诅咒之暗咒猫妖"),
        ("lugaru", "猫妖"),
        ("penrilBoss", "领主 - 毒猫王"),
        ("tauVanguard", "牛头先锋"),
    ];

    let mut state = create_state(&CreateStateOptions {
        stage: Some("sunderlandpoison"),
        ..Default::default()
    });

    for (kind, want_label) in expected {
        let spec = TABLES
            .enemy_types
            .get(kind)
            .unwrap_or_else(|| panic!("missing ENEMY_TYPES.{kind}"));
        assert_eq!(
            spec.label, want_label,
            "ENEMY_TYPES.{kind}.label must be `{want_label}`, got `{}`",
            spec.label
        );
        let spawned = create_enemy(&mut state, kind, 360.0, 20.0, None, None);
        assert_eq!(
            spawned.label, want_label,
            "spawned enemy `{kind}` must carry display label `{want_label}`, got `{}`",
            spawned.label
        );
    }
}

#[test]
fn sunderlandpoison_main_route_rooms_match_00006_roster_and_levels() {
    let stage = TABLES
        .stages
        .get("sunderlandpoison")
        .expect("sunderlandpoison stage must exist");
    assert_eq!(stage.rooms.len(), 10, "4x3 spiral has 10 rooms (R0..R9)");

    // Expected (kind, level) -> count per main-route room R0..R6 from `00006-猛毒雷鸣废墟.mp4`.
    type RoomSpec<'a> = (&'a str, &'a [(&'a str, u32, usize)]);
    let expected_rooms: [RoomSpec<'_>; 7] = [
        (
            "R0 猛毒废墟入口",
            &[("goblinBlue", 6, 5), ("throwerElite", 10, 3)],
        ),
        (
            "R1 枯林毒径",
            &[
                ("goblinBlue", 6, 5),
                ("frostGoblin", 8, 1),
                ("frostGoblin", 9, 1),
                ("throwerElite", 10, 2),
            ],
        ),
        (
            "R2 毒雾林地",
            &[
                ("sirogaru", 8, 1),
                ("sirogaru", 10, 1),
                ("throwerElite", 9, 2),
                ("kurogaru", 10, 1),
                ("kurogaruChampion", 10, 1),
                ("frostGoblin", 12, 2),
            ],
        ),
        (
            "R3 诅咒沼地",
            &[
                ("goblinBlue", 6, 3),
                ("frostGoblin", 9, 2),
                ("throwerElite", 10, 2),
                ("sirogaru", 10, 1),
                ("kurogaruChampion", 9, 1),
            ],
        ),
        (
            "R4 暗咒林道",
            &[
                ("kurogaru", 9, 1),
                ("kurogaru", 10, 1),
                ("sirogaru", 8, 1),
                ("sirogaru", 10, 1),
                ("frostGoblin", 8, 2),
                ("frostGoblin", 9, 2),
                ("frostGoblin", 11, 1),
            ],
        ),
        (
            "R5 毒猫领地",
            &[
                ("kurogaru", 9, 1),
                ("lugaru", 8, 1),
                ("sirogaru", 8, 1),
                ("sirogaru", 10, 1),
                ("throwerElite", 10, 2),
                ("frostGoblin", 9, 1),
                ("goblinBlue", 6, 1),
            ],
        ),
        (
            "R6 毒猫王巢穴",
            &[
                ("penrilBoss", 11, 1),
                ("lugaru", 8, 1),
                ("sirogaru", 9, 1),
                ("kurogaru", 9, 2),
                ("kurogaru", 10, 1),
                ("frostGoblin", 9, 1),
                ("frostGoblin", 10, 1),
            ],
        ),
    ];

    for (idx, (room_desc, want_entries)) in expected_rooms.iter().enumerate() {
        let room = &stage.rooms[idx];
        let mut actual: BTreeMap<(String, u32), usize> = BTreeMap::new();
        for enemy in &room.enemies {
            *actual
                .entry((enemy.kind.clone(), enemy.level.unwrap_or(0)))
                .or_insert(0) += 1;
        }
        let mut expected: BTreeMap<(String, u32), usize> = BTreeMap::new();
        for &(kind, level, count) in *want_entries {
            expected.insert((kind.to_string(), level), count);
        }
        assert_eq!(
            actual, expected,
            "{room_desc} monster roster/levels mismatch"
        );
    }

    // Off-route rooms R7..R9 remain populated from Script_70.pvf (including Tau Vanguard).
    for idx in 7..10 {
        let room = &stage.rooms[idx];
        assert!(
            !room.enemies.is_empty(),
            "off-route PVF room R{idx} must keep its Script_70.pvf enemies"
        );
    }
    let off_route_has_tau = (7..10).any(|idx| {
        stage.rooms[idx]
            .enemies
            .iter()
            .any(|e| e.kind == "tauVanguard")
    });
    assert!(
        off_route_has_tau,
        "off-route PVF rooms R7..R9 must preserve Script_70.pvf tauVanguard spawns"
    );
}
