//! Sprite sheet loading and derived sheet generation (`src/render.js`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use tiny_skia::Pixmap;

pub struct SpriteStore {
    pub sheets: HashMap<String, Pixmap>,
    pub raging_slayer: Option<Pixmap>,
    pub region_locked: Option<Pixmap>,
    pub loaded: usize,
    pub total: usize,
    root: PathBuf,
    slayer_katana: OnceLock<Option<Pixmap>>,
    slayer_greatsword: OnceLock<Option<Pixmap>>,
    slayer_shortsword: OnceLock<Option<Pixmap>>,
    raging_katana: OnceLock<Option<Pixmap>>,
    raging_greatsword: OnceLock<Option<Pixmap>>,
    raging_shortsword: OnceLock<Option<Pixmap>>,
}

pub const ASSET_ENTRIES: [(&str, &str); 42] = [
    ("slayer", "assets/slayer-reference.png"),
    ("skills", "assets/skills.png"),
    ("skillsDisabled", "assets/skills-disabled.png"),
    ("skillRanks", "assets/skill-ranks.png"),
    ("effects", "assets/effects.png"),
    ("normalWave", "assets/normal-wave.png"),
    ("normalWaveBody", "assets/normal-wave-body.png"),
    ("rift", "assets/rift.png"),
    ("region", "assets/region.png"),
    ("monsters", "assets/monsters.png"),
    ("throwerReference", "assets/thrower-reference.png"),
    ("goblinReference", "assets/goblin-reference.png"),
    ("casterReference", "assets/caster-reference.png"),
    ("goblinStone", "assets/goblin-stone.png"),
    ("goblinStoneDebris", "assets/goblin-stone-debris.png"),
    ("goblinBomb", "assets/goblin-bomb.png"),
    ("goblinBombFlash", "assets/goblin-bomb-flash.png"),
    ("goblinBombPieces", "assets/goblin-bomb-pieces.png"),
    ("goblinIce", "assets/goblin-ice.png"),
    ("goblinIceAura", "assets/goblin-ice-aura.png"),
    ("goblinFire", "assets/goblin-fire.png"),
    ("forest", "assets/forest.png"),
    ("nativeFlora", "assets/native-flora.png"),
    ("nativePathGate", "assets/native-pathgate.png"),
    ("nativePathGateEast", "assets/native-pathgate-east.png"),
    (
        "nativePathGateEastNormal",
        "assets/native-pathgate-east-normal.png",
    ),
    ("forestDeep", "assets/forest-deep.png"),
    ("sunderlandScene", "assets/sunderland-scene.png"),
    ("granflorisGates", "assets/granfloris-gates.png"),
    ("combatVfx", "assets/combat-vfx.png"),
    ("deepBossCloseback", "assets/deep-boss-closeback.png"),
    ("deepEntryCloseback", "assets/deep-entry-closeback.png"),
    ("deepRoom42Closeback", "assets/deep-room42-closeback.png"),
    ("deepRoom43Closeback", "assets/deep-room43-closeback.png"),
    ("deepRoom33Closeback", "assets/deep-room33-closeback.png"),
    ("deepRoom23Closeback", "assets/deep-room23-closeback.png"),
    ("deepRoom13Closeback", "assets/deep-room13-closeback.png"),
    ("deepRoom14Closeback", "assets/deep-room14-closeback.png"),
    ("deepRoom24Closeback", "assets/deep-room24-closeback.png"),
    ("deepRoom24Foreground", "assets/deep-room24-foreground.png"),
    ("weather", "assets/weather.png"),
    ("bossdeath", "assets/bossdeath.png"),
];

pub const UI_ASSET_ENTRIES: [(&str, &str); 19] = [
    ("ui", "assets/ui.png"),
    ("hud", "assets/hud.png"),
    ("hudClassic", "assets/hud-classic.png"),
    ("consumables", "assets/consumables.png"),
    ("town", "assets/town.png"),
    ("sunderlandNpcs", "assets/sunderland-npcs.png"),
    ("hendonmyreNpcs", "assets/hendonmyre-npcs.png"),
    ("hendonmyre", "assets/hendonmyre.png"),
    ("seriaroom", "assets/seriaroom.png"),
    ("npc", "assets/npc.png"),
    ("gui", "assets/gui.png"),
    ("shopUi", "assets/shop-ui.png"),
    ("treeReference", "assets/tree-reference.png"),
    ("treeFruitReference", "assets/tree-fruit-reference.png"),
    ("goblinBunker", "assets/goblin-bunker.png"),
    ("pillarPale", "assets/pillar-pale.png"),
    ("pillarDebris", "assets/pillar-debris.png"),
    ("gateBlock", "assets/gate-block.png"),
    ("worldmapArad", "assets/worldmap-arad.png"),
];

pub const EXTRA_ASSET_ENTRIES: [(&str, &str); 29] = [
    ("minimap", "assets/minimap.png"),
    ("results", "assets/results-reference.png"),
    ("experienceDigits", "assets/experience-digits.png"),
    ("awakening", "assets/awakening.png"),
    ("portraits", "assets/portraits-reference.png"),
    ("impactFlash", "assets/impact-flash.png"),
    ("basicSlash", "assets/basic-slash.png"),
    ("damageDigits", "assets/damage-digits.png"),
    ("groundLoot", "assets/ground-loot.png"),
    ("monsterGibs", "assets/monster-gibs.png"),
    ("statusVfx", "assets/status-vfx.png"),
    ("sunderlandVfx", "assets/sunderland-vfx.png"),
    ("sunderlandMonsters", "assets/sunderland-monsters.png"),
    ("lugaruMonsters", "assets/lugaru-monsters.png"),
    ("curseVfx", "assets/curse-vfx.png"),
    ("sunderlandKazan", "assets/sunderland-kazan.png"),
    ("westcoast", "assets/westcoast.png"),
    ("granflorisEntrance", "assets/granfloris_entrance.png"),
    ("townmap", "assets/townmap.png"),
    ("weaponIcons", "assets/weapon-icons.png"),
    ("statusWindow", "assets/status-window.png"),
    ("profileWindow", "assets/profile-window.png"),
    ("campfire", "assets/campfire.png"),
    ("poisonTraps", "assets/poison-traps.png"),
    ("poisonVfx", "assets/poison-vfx.png"),
    ("waveWheelBody", "assets/wave-wheel-body.png"),
    ("waveWheelVfx", "assets/wave-wheel-vfx.png"),
    ("crossSlashVfx", "assets/cross-slash-vfx.png"),
    ("silverFallVfx", "assets/silver-fall-vfx.png"),
];

impl SpriteStore {
    pub fn load_from_root(root: &Path) -> Self {
        let mut sheets = HashMap::new();
        let all: Vec<(&str, &str)> = ASSET_ENTRIES
            .iter()
            .chain(UI_ASSET_ENTRIES.iter())
            .chain(EXTRA_ASSET_ENTRIES.iter())
            .copied()
            .collect();
        let total = all.len();
        let mut loaded = 0;

        for (key, rel_path) in all {
            let full = root.join(rel_path);
            if let Ok(img) = image::open(&full) {
                let rgba = img.to_rgba8();
                let (w, h) = rgba.dimensions();
                if let Some(mut pixmap) = Pixmap::new(w, h) {
                    // Convert straight RGBA to premultiplied RGBA for tiny_skia
                    let src = rgba.as_raw();
                    let dst = pixmap.data_mut();
                    for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                        let a = u16::from(s[3]);
                        d[0] = ((u16::from(s[0]) * a + 127) / 255) as u8;
                        d[1] = ((u16::from(s[1]) * a + 127) / 255) as u8;
                        d[2] = ((u16::from(s[2]) * a + 127) / 255) as u8;
                        d[3] = s[3];
                    }
                    sheets.insert(key.to_string(), pixmap);
                }
            }
            loaded += 1;
        }

        let raging_slayer = sheets.get("slayer").and_then(make_raging_sheet);
        let region_locked = sheets.get("region").and_then(make_greyscale_sheet);
        Self {
            sheets,
            raging_slayer,
            region_locked,
            loaded,
            total,
            root: root.to_path_buf(),
            slayer_katana: OnceLock::new(),
            slayer_greatsword: OnceLock::new(),
            slayer_shortsword: OnceLock::new(),
            raging_katana: OnceLock::new(),
            raging_greatsword: OnceLock::new(),
            raging_shortsword: OnceLock::new(),
        }
    }

    pub fn get(&self, key: &str) -> Option<&Pixmap> {
        self.sheets.get(key)
    }

    fn load_pixmap(path: &Path) -> Option<Pixmap> {
        let img = image::open(path).ok()?;
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        let mut pixmap = Pixmap::new(w, h)?;
        let src = rgba.as_raw();
        let dst = pixmap.data_mut();
        for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
            let a = u16::from(s[3]);
            d[0] = ((u16::from(s[0]) * a + 127) / 255) as u8;
            d[1] = ((u16::from(s[1]) * a + 127) / 255) as u8;
            d[2] = ((u16::from(s[2]) * a + 127) / 255) as u8;
            d[3] = s[3];
        }
        Some(pixmap)
    }

    pub fn slayer_sheet(&self, weapon_kind: &str, raging: bool) -> Option<&Pixmap> {
        let base = match weapon_kind {
            "katana" => self
                .slayer_katana
                .get_or_init(|| Self::load_pixmap(&self.root.join("assets/slayer-katana.png")))
                .as_ref(),
            "greatsword" => self
                .slayer_greatsword
                .get_or_init(|| Self::load_pixmap(&self.root.join("assets/slayer-greatsword.png")))
                .as_ref(),
            "shortsword" => self
                .slayer_shortsword
                .get_or_init(|| Self::load_pixmap(&self.root.join("assets/slayer-shortsword.png")))
                .as_ref(),
            // Unequipped ("none") and fallback render the unified 60/70 reference Slayer
            // holding the default basic .NPK short sword (`sswd0000`, `slayer-reference.png`).
            _ => self.get("slayer"),
        };
        if !raging {
            return base.or_else(|| self.get("slayer"));
        }
        let raging_opt = match weapon_kind {
            "katana" => self
                .raging_katana
                .get_or_init(|| base.and_then(make_raging_sheet))
                .as_ref(),
            "greatsword" => self
                .raging_greatsword
                .get_or_init(|| base.and_then(make_raging_sheet))
                .as_ref(),
            "shortsword" => self
                .raging_shortsword
                .get_or_init(|| base.and_then(make_raging_sheet))
                .as_ref(),
            _ => self.raging_slayer.as_ref(),
        };
        raging_opt
            .or(self.raging_slayer.as_ref())
            .or_else(|| self.get("slayer"))
    }
}

fn make_greyscale_sheet(src: &Pixmap) -> Option<Pixmap> {
    let mut out = Pixmap::new(src.width(), src.height())?;
    for (s, d) in src
        .data()
        .chunks_exact(4)
        .zip(out.data_mut().chunks_exact_mut(4))
    {
        let a = s[3];
        if a == 0 {
            continue;
        }
        // Warm desaturated stone-grey for locked dungeon preview cards
        let lum = (u16::from(s[0]) * 77 + u16::from(s[1]) * 150 + u16::from(s[2]) * 29) >> 8;
        let v = ((lum * 78) / 100).min(u16::from(a));
        d[0] = ((v * 104) / 100).min(u16::from(a)) as u8;
        d[1] = v as u8;
        d[2] = ((v * 92) / 100) as u8;
        d[3] = a;
    }
    Some(out)
}

fn make_raging_sheet(src: &Pixmap) -> Option<Pixmap> {
    let mut out = Pixmap::new(src.width(), src.height())?;
    for (s, d) in src
        .data()
        .chunks_exact(4)
        .zip(out.data_mut().chunks_exact_mut(4))
    {
        let a = s[3];
        if a == 0 {
            continue;
        }
        let r = s[0];
        let g = s[1];
        let b = s[2];
        // Reddish tint matching render.js ragingSheet
        d[0] = ((u16::from(r) * 140 / 100).min(u16::from(a))) as u8;
        d[1] = (u16::from(g) * 45 / 100) as u8;
        d[2] = (u16::from(b) * 45 / 100) as u8;
        d[3] = a;
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn repo_root() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
    }

    fn cell_pixels(
        sheet: &Pixmap,
        row: u32,
        col: u32,
        cell_w: u32,
        cell_h: u32,
    ) -> impl Iterator<Item = (u32, u32, &[u8])> {
        let w = sheet.width();
        let data = sheet.data();
        let x0 = col * cell_w;
        let y0 = row * cell_h;
        (0..cell_h).flat_map(move |dy| {
            (0..cell_w).map(move |dx| {
                let idx = (((y0 + dy) * w + (x0 + dx)) * 4) as usize;
                (dx, dy, &data[idx..idx + 4])
            })
        })
    }

    #[test]
    fn reference_slayer_sheet_geometry_appearance_and_raging_variant() {
        let store = SpriteStore::load_from_root(&repo_root());
        let slayer = store.get("slayer").expect("slayer-reference.png loaded");
        assert_eq!((slayer.width(), slayer.height()), (13312, 2640));

        // Verify key combat + town animation rows are non-empty.
        let required_cells: &[(u32, u32, &str)] = &[
            (0, 0, "idle"),
            (0, 3, "idle_end"),
            (1, 0, "run"),
            (1, 7, "run_end"),
            (2, 0, "attack"),
            (2, 3, "attack_slash"),
            (3, 0, "skill"),
            (4, 0, "extras_hit"),
            (4, 2, "extras_knockdown"),
            (5, 0, "clips"),
            (6, 0, "clips2"),
            (7, 2, "bloodblade"),
            (8, 0, "flare"),
            (9, 0, "rage"),
            (11, 0, "awaken"),
            (12, 0, "town_walk"),
            (12, 7, "town_walk_end"),
            (13, 0, "ghostSlash"),
            (14, 0, "normalWave"),
        ];
        for &(row, col, label) in required_cells {
            let opaque = cell_pixels(slayer, row, col, 208, 176)
                .filter(|(_, _, px)| px[3] > 24)
                .count();
            assert!(
                opaque > 150,
                "expected non-empty slayer cell for {label} ({row},{col}), got {opaque} opaque px"
            );
        }

        // Verify reference appearance (60/70 long spiky ivory-white hair, cream vest, grey pants, no legacy royal-blue coat/pants).
        for &(row, col, label) in &[(0, 0, "idle"), (1, 0, "run"), (12, 0, "town_walk")] {
            let mut royal_blue = 0usize;
            let mut bright_hair = 0usize;
            let mut crown_above_80 = 0usize;
            let mut min_y = 176u32;
            for (_dx, dy, px) in cell_pixels(slayer, row, col, 208, 176) {
                let a = px[3];
                if a < 128 {
                    continue;
                }
                min_y = min_y.min(dy);
                if dy < 80 {
                    crown_above_80 += 1;
                }
                // Unpremultiply for color checks
                let r = (u16::from(px[0]) * 255 / u16::from(a)).min(255) as u8;
                let g = (u16::from(px[1]) * 255 / u16::from(a)).min(255) as u8;
                let b = (u16::from(px[2]) * 255 / u16::from(a)).min(255) as u8;
                if b > 120 && b > r.saturating_add(40) && b > g.saturating_add(20) {
                    royal_blue += 1;
                }
                if (55..95).contains(&dy) && r >= 200 && g >= 195 && b >= 175 {
                    bright_hair += 1;
                }
            }
            assert!(
                royal_blue <= 5,
                "{label} still has {royal_blue} legacy royal-blue avatar pixels"
            );
            assert!(
                bright_hair >= 15,
                "{label} missing bright ivory/white hair pixels (got {bright_hair})"
            );
            if matches!(label, "idle" | "town_walk") {
                assert!(
                    (72..=74).contains(&min_y),
                    "{label} hair silhouette height out of 60/70 classic spiky range (min_y={min_y}, expected 72..=74)"
                );
                assert!(
                    crown_above_80 >= 55,
                    "{label} hair crown too flat/short (crown_above_80={crown_above_80}, expected >= 55 for 60/70 long spiky hair)"
                );
            }
        }

        // Verify raging_slayer preserves exact dimensions and alpha mask with red tint.
        let raging = store
            .raging_slayer
            .as_ref()
            .expect("raging_slayer derived sheet");
        assert_eq!((raging.width(), raging.height()), (13312, 2640));
        for &(row, col) in &[(0, 0), (1, 0), (12, 0)] {
            let mut sum_r = 0u64;
            let mut sum_g = 0u64;
            let mut sum_b = 0u64;
            for ((_, _, s), (_, _, d)) in
                cell_pixels(slayer, row, col, 208, 176).zip(cell_pixels(raging, row, col, 208, 176))
            {
                assert_eq!(s[3], d[3], "raging_slayer alpha mismatch");
                if d[3] > 64 {
                    sum_r += u64::from(d[0]);
                    sum_g += u64::from(d[1]);
                    sum_b += u64::from(d[2]);
                }
            }
            assert!(
                sum_r > sum_g * 2 && sum_r > sum_b * 2,
                "raging_slayer cell ({row},{col}) not strongly red-tinted: R={sum_r} G={sum_g} B={sum_b}"
            );
        }

        // Verify native normalWaveBody also matches reference appearance.
        let wave_body = store
            .get("normalWaveBody")
            .expect("normal-wave-body.png loaded");
        assert_eq!((wave_body.width(), wave_body.height()), (9 * 384, 320));
        let wave_opaque = cell_pixels(wave_body, 0, 0, 384, 320)
            .filter(|(_, _, px)| px[3] > 24)
            .count();
        assert!(wave_opaque > 500, "normalWaveBody frame 0 empty");

        // Verify native .NPK Sunderland VFX sheet (TripleSlash rows 0..2 + Lightning row 3).
        let vfx = store
            .get("sunderlandVfx")
            .expect("sunderland-vfx.png loaded");
        assert_eq!((vfx.width(), vfx.height()), (1024, 1024));
        for row in 0..4u32 {
            let opaque = cell_pixels(vfx, row, 0, 256, 256)
                .filter(|(_, _, px)| px[3] > 24)
                .count();
            assert!(
                opaque > 500,
                "sunderlandVfx row {row} col 0 unexpectedly sparse ({opaque} px)"
            );
        }

        // Verify native .NPK Sunderland Monsters sheet (kinolBoss, tauVanguard, flagSeaGab, sirogaru).
        let smon = store
            .get("sunderlandMonsters")
            .expect("sunderland-monsters.png loaded");
        assert_eq!((smon.width(), smon.height()), (32 * 360, 4 * 420));
        for row in 0..4u32 {
            let opaque = cell_pixels(smon, row, 0, 360, 420)
                .filter(|(_, _, px)| px[3] > 24)
                .count();
            assert!(
                opaque > 800,
                "sunderlandMonsters row {row} col 0 unexpectedly sparse ({opaque} px)"
            );
        }

        // Verify native .NPK Kazan circle + ghost apparition sheet.
        let kazan = store
            .get("sunderlandKazan")
            .expect("sunderland-kazan.png loaded");
        assert_eq!((kazan.width(), kazan.height()), (2048, 256));
        let circle_opaque = cell_pixels(kazan, 0, 0, 512, 128)
            .filter(|(_, _, px)| px[3] > 24)
            .count();
        assert!(
            circle_opaque > 2000,
            "sunderlandKazan circle frame 0 unexpectedly sparse ({circle_opaque} px)"
        );
        let ghost_opaque = cell_pixels(kazan, 1, 0, 128, 128)
            .filter(|(_, _, px)| px[3] > 24)
            .count();
        assert!(
            ghost_opaque > 1500,
            "sunderlandKazan ghost frame 0 unexpectedly sparse ({ghost_opaque} px)"
        );

        // Verify native .NPK West Coast scene & flying-eagle cutscene atlas.
        let wc = store.get("westcoast").expect("westcoast.png loaded");
        // The coastal town layers and harbor occupy the expanded atlas.
        assert_eq!((wc.width(), wc.height()), (2400, 2600));
        let cutscene_opaque = cell_pixels(wc, 0, 0, 800, 600)
            .filter(|(_, _, px)| px[3] > 24)
            .count();
        assert!(
            cutscene_opaque > 400_000,
            "westcoast cutscene unexpectedly sparse ({cutscene_opaque} px)"
        );
    }

    #[test]
    fn all_four_weapon_sheets_share_reference_avatar_are_distinct_and_support_raging() {
        let store = SpriteStore::load_from_root(&repo_root());
        let kinds = ["none", "katana", "shortsword", "greatsword"];

        // 1. All 4 weapon states must use the unified 60/70 reference Slayer avatar
        // (no legacy royal-blue coat/pants, bright ivory-white spiky hair crown)
        // and support red-tinted Blood Rage (raging = true) cleanly.
        let mut idle_cells: Vec<(&str, Vec<[u8; 4]>)> = Vec::new();
        for &kind in &kinds {
            let sheet = store
                .slayer_sheet(kind, false)
                .unwrap_or_else(|| panic!("slayer_sheet({kind}, false) missing"));
            assert_eq!(
                (sheet.width(), sheet.height()),
                (13312, 2640),
                "{kind} sheet geometry mismatch"
            );

            for &(row, col, label) in &[(0, 0, "idle"), (1, 0, "run"), (12, 0, "town_walk")] {
                let mut royal_blue = 0usize;
                let mut bright_hair = 0usize;
                let mut crown_above_80 = 0usize;
                let mut min_y = 176u32;
                for (_dx, dy, px) in cell_pixels(sheet, row, col, 208, 176) {
                    let a = px[3];
                    if a < 128 {
                        continue;
                    }
                    min_y = min_y.min(dy);
                    if dy < 80 {
                        crown_above_80 += 1;
                    }
                    let r = (u16::from(px[0]) * 255 / u16::from(a)).min(255) as u8;
                    let g = (u16::from(px[1]) * 255 / u16::from(a)).min(255) as u8;
                    let b = (u16::from(px[2]) * 255 / u16::from(a)).min(255) as u8;
                    if b > 120 && b > r.saturating_add(40) && b > g.saturating_add(20) {
                        royal_blue += 1;
                    }
                    if (55..95).contains(&dy) && r >= 200 && g >= 195 && b >= 175 {
                        bright_hair += 1;
                    }
                }
                assert!(
                    royal_blue <= 5,
                    "{kind} {label} still has {royal_blue} legacy royal-blue avatar pixels"
                );
                assert!(
                    bright_hair >= 15,
                    "{kind} {label} missing bright ivory/white hair pixels (got {bright_hair})"
                );
                if matches!(label, "idle" | "town_walk") {
                    assert!(
                        (72..=74).contains(&min_y),
                        "{kind} {label} hair silhouette height out of 60/70 spiky range (min_y={min_y})"
                    );
                    assert!(
                        crown_above_80 >= 55,
                        "{kind} {label} hair crown too flat/short (crown_above_80={crown_above_80})"
                    );
                }
            }

            // Raging variant preserves alpha mask and applies strong red tint
            let raging = store
                .slayer_sheet(kind, true)
                .unwrap_or_else(|| panic!("slayer_sheet({kind}, true) missing"));
            assert_eq!((raging.width(), raging.height()), (13312, 2640));
            let mut sum_r = 0u64;
            let mut sum_g = 0u64;
            let mut sum_b = 0u64;
            for ((_, _, s), (_, _, d)) in
                cell_pixels(sheet, 0, 0, 208, 176).zip(cell_pixels(raging, 0, 0, 208, 176))
            {
                assert_eq!(s[3], d[3], "{kind} raging alpha mismatch");
                if d[3] > 64 {
                    sum_r += u64::from(d[0]);
                    sum_g += u64::from(d[1]);
                    sum_b += u64::from(d[2]);
                }
            }
            assert!(
                sum_r > sum_g * 2 && sum_r > sum_b * 2,
                "{kind} raging idle not strongly red-tinted: R={sum_r} G={sum_g} B={sum_b}"
            );

            let pixels: Vec<[u8; 4]> = cell_pixels(sheet, 0, 0, 208, 176)
                .map(|(_, _, px)| [px[0], px[1], px[2], px[3]])
                .collect();
            idle_cells.push((kind, pixels));
        }

        // 2. Head/hair region (dy in 70..95) must match the unified reference Slayer avatar
        // within tiny 0.68x Lanczos sub-pixel resampling tolerance (weapon bbox can shift by 1px).
        let base_head: Vec<[u8; 4]> = idle_cells[0]
            .1
            .iter()
            .enumerate()
            .filter(|(idx, _)| {
                let dy = (*idx as u32) / 208;
                (70..95).contains(&dy)
            })
            .map(|(_, &px)| px)
            .collect();
        for (kind, pixels) in &idle_cells[1..] {
            let head: Vec<[u8; 4]> = pixels
                .iter()
                .enumerate()
                .filter(|(idx, _)| {
                    let dy = (*idx as u32) / 208;
                    (70..95).contains(&dy)
                })
                .map(|(_, &px)| px)
                .collect();
            let total_diff: u64 = base_head
                .iter()
                .zip(head.iter())
                .map(|(a, b)| {
                    u64::from(a[0].abs_diff(b[0]))
                        + u64::from(a[1].abs_diff(b[1]))
                        + u64::from(a[2].abs_diff(b[2]))
                        + u64::from(a[3].abs_diff(b[3]))
                })
                .sum();
            let mean_channel_diff = total_diff as f64 / (base_head.len() * 4) as f64;
            assert!(
                mean_channel_diff < 4.0,
                "{kind} head/hair region diverges from unified reference Slayer avatar (mean_channel_diff={mean_channel_diff:.2})"
            );
        }

        // 3. All 4 weapon sheets must be pairwise distinct (none=sswd0000, katana=katana0000,
        // shortsword=sswd0006, greatsword=mswd0001).
        for i in 0..idle_cells.len() {
            for j in (i + 1)..idle_cells.len() {
                let (k1, p1) = &idle_cells[i];
                let (k2, p2) = &idle_cells[j];
                let diff = p1.iter().zip(p2.iter()).filter(|(a, b)| a != b).count();
                assert!(
                    diff >= 80,
                    "weapon sheets {k1} and {k2} are not visually distinct (only {diff} differing px in idle cell)"
                );
            }
        }

        // 4. Unequipped "none" must NOT be barehand: sword blade extends in front of the hand (dx >= 96, dy in 115..160).
        let none_weapon_px = idle_cells[0]
            .1
            .iter()
            .enumerate()
            .filter(|(idx, px)| {
                let dx = (*idx as u32) % 208;
                let dy = (*idx as u32) / 208;
                dx >= 96 && (115..160).contains(&dy) && px[3] > 64
            })
            .count();
        assert!(
            none_weapon_px >= 60,
            "unequipped 'none' appears barehand (only {none_weapon_px} opaque px in weapon region)"
        );

        // 5. Greatsword must have a broader/heavier blade footprint than katana in the weapon region (dx >= 96, dy >= 115).
        let katana_weapon_px = idle_cells[1]
            .1
            .iter()
            .enumerate()
            .filter(|(idx, px)| {
                let dx = (*idx as u32) % 208;
                let dy = (*idx as u32) / 208;
                dx >= 96 && dy >= 115 && px[3] > 64
            })
            .count();
        let greatsword_weapon_px = idle_cells[3]
            .1
            .iter()
            .enumerate()
            .filter(|(idx, px)| {
                let dx = (*idx as u32) % 208;
                let dy = (*idx as u32) / 208;
                dx >= 96 && dy >= 115 && px[3] > 64
            })
            .count();
        assert!(
            greatsword_weapon_px > katana_weapon_px + 100,
            "greatsword blade ({greatsword_weapon_px} px) should be visibly broader/heavier than katana ({katana_weapon_px} px)"
        );
    }
}
