//! Skill loadout hotbar rules (`src/loadout.js`).

pub const SLOT_COUNT: usize = 12;
pub const SLOT_ROW_SIZE: usize = 6;
/// Lower row (`0..6`): `A..H`; upper row (`6..12`): `Q..Y`.
pub const SLOT_KEYS: [&str; SLOT_COUNT] =
    ["A", "S", "D", "F", "G", "H", "Q", "W", "E", "R", "T", "Y"];

/// Default 12-slot quickbar layout matching `00006-猛毒雷鸣废墟.mp4`
/// (lower row `A/S/D/F/G/H`, upper row `Q/W/E/R/T/Y`; `Q` = 裂波斩 in #18, `E` = 银光落刃 in #19).
pub const DEFAULT_SLOTS: [&str; SLOT_COUNT] = [
    "tripleSlash",
    "upSlash",
    "ghostSlash",
    "",
    "",
    "",
    "waveWheelSlasher",
    "",
    "silverFall",
    "crossSlash",
    "",
    "",
];

pub type Loadout = Vec<Option<String>>;

/// Return the default direct skill shortcut for a key code.
pub fn skill_for_key_code(code: &str) -> Option<&'static str> {
    match code {
        "KeyZ" => Some("upSlash"),
        "KeyV" => Some("hellbenter"),
        _ => None,
    }
}

/// Return the shortcut label for a skill ID if it has a direct shortcut.
pub fn shortcut_for_skill(skill_id: &str) -> Option<&'static str> {
    match skill_id {
        "upSlash" => Some("Z"),
        "hellbenter" => Some("V"),
        _ => None,
    }
}

/// Build the initial 12-slot loadout filtered by valid skill IDs and stage.
pub fn create(valid_skill_ids: &[&str], stage_id: Option<&str>) -> Loadout {
    let mut defaults: [&str; SLOT_COUNT] = DEFAULT_SLOTS;
    if stage_id == Some("mirkwooddeep") {
        defaults[2] = "normalWave";
    } else if stage_id == Some("sunderland") {
        defaults[0] = "ghostSlash";
        defaults[1] = "tripleSlash";
        defaults[2] = "upSlash";
        defaults[4] = "kazan";
    }
    defaults
        .iter()
        .map(|&id| {
            if !id.is_empty() && valid_skill_ids.contains(&id) {
                Some(id.to_string())
            } else {
                None
            }
        })
        .collect()
}

/// Find the slot index containing `skill_id`, or `None`.
pub fn slot_of(loadout: &[Option<String>], skill_id: &str) -> Option<usize> {
    loadout
        .iter()
        .position(|slot| slot.as_deref() == Some(skill_id))
}

/// Drop `skill_id` onto `slot_index`; if it already sits elsewhere, swap.
pub fn assign(loadout: &[Option<String>], slot_index: usize, skill_id: Option<&str>) -> Loadout {
    let mut next = loadout.to_vec();
    if slot_index >= SLOT_COUNT || slot_index >= next.len() {
        return next;
    }
    let Some(id) = skill_id.filter(|s| !s.is_empty()) else {
        next[slot_index] = None;
        return next;
    };
    if let Some(existing) = next.iter().position(|s| s.as_deref() == Some(id)) {
        if existing != slot_index {
            next[existing] = next[slot_index].clone();
        }
    }
    next[slot_index] = Some(id.to_string());
    next
}

/// Swap two slots in the loadout.
pub fn swap(loadout: &[Option<String>], from_index: usize, to_index: usize) -> Loadout {
    let mut next = loadout.to_vec();
    if from_index == to_index || from_index >= next.len() || to_index >= next.len() {
        return next;
    }
    next.swap(from_index, to_index);
    next
}

/// Clear a single slot.
pub fn clear_slot(loadout: &[Option<String>], slot_index: usize) -> Loadout {
    let mut next = loadout.to_vec();
    if slot_index < SLOT_COUNT && slot_index < next.len() {
        next[slot_index] = None;
    }
    next
}

/// Serialize loadout into comma-separated slot IDs.
pub fn serialize(loadout: &[Option<String>]) -> String {
    loadout
        .iter()
        .map(|slot| slot.as_deref().unwrap_or(""))
        .collect::<Vec<_>>()
        .join(",")
}

/// Deserialize comma-separated slot IDs, keeping only valid ones.
pub fn deserialize(text: &str, valid_skill_ids: &[&str]) -> Loadout {
    let parts: Vec<&str> = text.split(',').collect();
    (0..SLOT_COUNT)
        .map(|index| {
            let value = parts.get(index).copied().unwrap_or("").trim();
            if !value.is_empty() && valid_skill_ids.contains(&value) {
                Some(value.to_string())
            } else {
                None
            }
        })
        .collect()
}

/// Slot index for a keyboard code such as `"KeyD"` (`None` if not a slot key).
pub fn slot_for_code(code: &str) -> Option<usize> {
    let suffix = code.strip_prefix("Key")?;
    SLOT_KEYS.iter().position(|&k| k == suffix)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_twelve_slot_constants_and_key_codes() {
        assert_eq!(SLOT_COUNT, 12);
        assert_eq!(SLOT_ROW_SIZE, 6);
        assert_eq!(
            SLOT_KEYS,
            ["A", "S", "D", "F", "G", "H", "Q", "W", "E", "R", "T", "Y"]
        );
        assert_eq!(slot_for_code("KeyA"), Some(0));
        assert_eq!(slot_for_code("KeyH"), Some(5));
        assert_eq!(slot_for_code("KeyQ"), Some(6));
        assert_eq!(slot_for_code("KeyR"), Some(9));
        assert_eq!(slot_for_code("KeyY"), Some(11));
        assert_eq!(slot_for_code("KeyZ"), None);
    }

    #[test]
    fn test_create_and_stage_override() {
        let valid = [
            "tripleSlash",
            "upSlash",
            "ghostSlash",
            "crossSlash",
            "waveWheelSlasher",
            "silverFall",
            "normalWave",
            "kazan",
            "bloodSword",
        ];
        let l1 = create(&valid, Some("sunderlandpoison"));
        assert_eq!(l1.len(), 12);
        assert_eq!(l1[0].as_deref(), Some("tripleSlash")); // A
        assert_eq!(l1[1].as_deref(), Some("upSlash")); // S
        assert_eq!(l1[2].as_deref(), Some("ghostSlash")); // D
        assert_eq!(l1[3], None); // F
        assert_eq!(l1[6].as_deref(), Some("waveWheelSlasher")); // Q
        assert_eq!(l1[8].as_deref(), Some("silverFall")); // E
        assert_eq!(l1[9].as_deref(), Some("crossSlash")); // R
        assert_eq!(l1[11], None); // Y

        let l2 = create(&valid, Some("mirkwooddeep"));
        assert_eq!(l2[2].as_deref(), Some("normalWave"));

        let l3 = create(&valid, Some("sunderland"));
        assert_eq!(l3[0].as_deref(), Some("ghostSlash"));
        assert_eq!(l3[1].as_deref(), Some("tripleSlash"));
        assert_eq!(l3[4].as_deref(), Some("kazan"));
    }

    #[test]
    fn test_assign_swap_and_clear_across_both_rows() {
        let valid = ["tripleSlash", "upSlash", "ghostSlash", "crossSlash"];
        let l = create(&valid, None);
        // Assign an existing upper-row skill (R=9, crossSlash) onto lower-row slot A=0 -> swaps!
        let l2 = assign(&l, 0, Some("crossSlash"));
        assert_eq!(l2[0].as_deref(), Some("crossSlash"));
        assert_eq!(l2[9].as_deref(), Some("tripleSlash"));

        // Swap lower-row S=1 with upper-row Q=6 (empty)
        let l3 = swap(&l2, 1, 6);
        assert_eq!(l3[1], None);
        assert_eq!(l3[6].as_deref(), Some("upSlash"));

        // Clear upper-row slot Q=6
        let l4 = clear_slot(&l3, 6);
        assert_eq!(l4[6], None);
    }

    #[test]
    fn test_serialize_roundtrip_and_legacy_six_slot_upgrade() {
        let valid = [
            "tripleSlash",
            "upSlash",
            "ghostSlash",
            "crossSlash",
            "bloodSword",
            "graspHead",
            "mountainRift",
        ];
        let l = create(&valid, None);
        let s = serialize(&l);
        assert_eq!(s.split(',').count(), 12);
        let l2 = deserialize(&s, &valid);
        assert_eq!(l, l2);

        // Legacy 6-slot save maps cleanly to lower row A..H (0..6), upper row Q..Y (6..12) empty
        let legacy = "ghostSlash,upSlash,crossSlash,bloodSword,graspHead,mountainRift";
        let upgraded = deserialize(legacy, &valid);
        assert_eq!(upgraded.len(), 12);
        assert_eq!(upgraded[0].as_deref(), Some("ghostSlash"));
        assert_eq!(upgraded[1].as_deref(), Some("upSlash"));
        assert_eq!(upgraded[2].as_deref(), Some("crossSlash"));
        assert_eq!(upgraded[3].as_deref(), Some("bloodSword"));
        assert_eq!(upgraded[4].as_deref(), Some("graspHead"));
        assert_eq!(upgraded[5].as_deref(), Some("mountainRift"));
        for slot in &upgraded[6..12] {
            assert_eq!(*slot, None);
        }
    }
}
