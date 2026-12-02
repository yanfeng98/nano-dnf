#!/usr/bin/env python3
"""Sync all 10 Sunderland Poison (猛毒雷鸣废墟) rooms, props, and monsters into
`rust/core-rs/src/tables.json` (`STAGES.sunderlandpoison`):
  - Rooms 0..6 (7 main-route spiral rooms): measured 1:1 against reference video
    `00006-猛毒雷鸣废墟.mp4` (ADR 0068).
  - Rooms 7..9 (3 off-route row-2 rooms): parsed from local `Script_70.pvf`
    (`map/sunderlandpoison/*.map`) with strict doorway clearance filtering.

Dungeon grid (4x3 10-room spiral):
  Row 0: (0,0) Entry -> (1,0)   [no E link]   (2,0) Boss <- (3,0)
  Row 1:   .            (1,1) -> (2,1) -> (3,1)
  Row 2:   .            (1,2) <-> (2,2) <-> (3,2)  (3 off-route PVF rooms)

Coordinate conversion matches `rust/core-rs/src/constants.rs`:
  NATIVE_SCALE = (720 / 640) / ((540 / (1080 / 265)) / 84) = 0.7132075471698113
"""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
from client_pvf import PvfArchive  # noqa: E402

DEFAULT_CLIENT = Path("/mnt/c/dnf/地下城与勇士")
CORE_TABLES = ROOT / "rust" / "core-rs" / "src" / "tables.json"

NATIVE_SCALE = (720.0 / 640.0) / ((540.0 / (1080.0 / 265.0)) / 84.0)
NS = round(NATIVE_SCALE, 4)

# Room index -> (name, kind, cell (col, row), open dirs, PVF map for off-route)
OFF_ROUTE_ASSIGNMENTS: list[tuple[int, str, str, tuple[int, int], str]] = [
    (7, "西南毒潭", "normal", (1, 2), "n820(1,3).map"),
    (8, "腐沼深处", "normal", (2, 2), "h828(2,2).map"),
    (9, "东南废墟", "normal", (3, 2), "h826(3,2).map"),
]

# North gate x-share per cell (measured from 00006-猛毒雷鸣废墟.mp4 for R2/R4)
NORTH_X: dict[str, float] = {
    "1,1": 0.62,
    "3,1": 0.82,
    "1,2": 0.50,
    "3,2": 0.50,
}

# Open directions per cell (matching dungeon.links below)
CELL_DIRS: dict[tuple[int, int], set[str]] = {
    (0, 0): {"E"},
    (1, 0): {"W", "S"},
    (1, 1): {"N", "E", "S"},
    (2, 1): {"W", "E"},
    (3, 1): {"W", "N", "S"},
    (3, 0): {"W", "S"},
    (2, 0): {"E"},
    (1, 2): {"N", "E"},
    (2, 2): {"W", "E"},
    (3, 2): {"W", "N"},
}

DECAL_PIECES = {
    "bush",
    "flower",
    "sprout",
    "grassPatch",
    "grassWide",
    "grassFlower",
    "leaves",
    "leavesBroad",
    "leavesDense",
    "pebble",
    "swampLarge",
    "swampMedium",
    "swampSmall",
    "poisonSwampLarge",
    "poisonSwampMedium",
    "poisonSwampSmall",
    "poisonGrass",
}

ANI_TO_PIECE: dict[str, str] = {
    "tree0": "trunkTall",
    "tree4": "trunkTall",
    "tree1": "trunkBent",
    "tree3": "trunkBent",
    "tree2": "trunkMossy",
    "smalltree0": "treeLeafy",
    "smalltree1": "stump",
    "stonepillar0": "pillarPale",
    "stonepillar1": "wallStone",
    "stonehead": "rockFlat",
    "stone0": "pebble",
    "stone1": "rockSmall",
    "stonetower0": "firSmall",
    "stonetower1": "firMid",
    "stonetower2": "firTall",
    "deadtree0": "snagTall",
    "deadtree1": "fallenTrunk",
    "burnttree0": "snagShort",
    "burnttree1": "snagStub",
    "burnttree2": "ruinStone",
    "burnttree3": "rockArch",
    "burnttree4": "logMossy",
    "burnttree5": "stumpBroken",
    "burnttree6": "trunkHollow",
    "grass0": "grassPatch",
    "grass1": "grassWide",
    "grass2": "grassFlower",
    "flower0": "bush",
    "flower1": "flower",
    "flower2": "flower",
    "aniflower": "sprout",
}

OBJ_TO_PIECE: dict[str, str] = {
    "Barrel": "barrel",
    "StonePillar2": "pillarPale",
    "SmallPillar2": "pillar",
    "ActionStonePillar": "pillarPale",
    "StoneHead2": "rockFlat",
    "ActionTree1Sunderland": "appleTree",
    "ActionTree2Sunderland": "appleTree",
    "SmallTreeA2": "stump",
    "SmallTreeB1": "treeLeafy",
    "SmallTreeB2": "treeLeafy",
    "BurntTree2": "snagShort",
    "BurntTree3": "ruinStone",
    "LargeGrassSunderland": "grass",
    "SmallGrassSunderland": "grassThin",
    "SwampLarge": "swampLarge",
    "SwampMedium": "swampMedium",
    "SwampSmall": "swampSmall",
    "PoisonSwampLarge": "poisonSwampLarge",
    "PoisonSwampMedium": "poisonSwampMedium",
    "PoisonSwampSmall": "poisonSwampSmall",
    "Glass1": "grassPatch",
    "Glass2": "grassWide",
    "Glass3": "grassFlower",
    "Glass4": "leaves",
    "Glass5": "leavesBroad",
    "Glass6": "leavesDense",
    "Glass7": "sprout",
    "CryPlant": "bush",
    "PoisonGlass1": "poisonGrass",
    "PoisonGlass2": "poisonGrass",
    "PoisonGlass3": "poisonGrass",
    "PoisonGlass4": "poisonGrass",
    "PoisonGlass5": "poisonGrass",
    "PoisonGlass6": "poisonGrass",
    "PoisonGlass7": "poisonGrass",
}

MOB_MAP: dict[str, tuple[str, int, int]] = {
    "Goblin": ("goblinBlue", 6, 42),
    "CowardGoblin": ("coward", 8, 46),
    "SeaGab": ("goblinBlue", 6, 42),
    "FlagSeaGab": ("frostGoblin", 9, 125),
    "GoblinTaskmaster": ("deepElite", 9, 125),
    "GoblinThrowerTaskmaster": ("throwerElite", 10, 140),
    "Lugaru": ("lugaru", 9, 112),
    "Sirogaru": ("sirogaru", 9, 125),
    "Kurogaru": ("kurogaru", 10, 140),
    "TauAssaulter": ("tauVanguard", 10, 160),
    "TauBeast": ("tauVanguard", 10, 160),
    "Penril": ("penrilBoss", 11, 616),
}

ZERO_SCATTER = {
    "solid": 0,
    "barrels": 0,
    "stones": 0,
    "low": 0,
    "flowers": 0,
    "tall": 0,
}


def map_y_to_depth(y: float) -> float:
    return max(0.0, min(1.0, (348.0 - y) / (348.0 - 144.0)))


def p(piece: str, x: float, depth: float, scale: float = NS) -> dict:
    return {
        "piece": piece,
        "x": round(x, 1),
        "depth": round(depth, 3),
        "scale": [round(scale, 4), round(scale, 4)],
    }


def e(kind: str, x: float, z: float, level: int, xp: int) -> dict:
    # Map legacy z (140..360) or direct 0..1 share to normalized room depth (0.15..0.85)
    depth = z if z <= 1.0 else max(0.14, min(0.86, (z - 140.0) / 220.0))
    return {
        "type": kind,
        "x": round(x, 1),
        "depth": round(depth, 3),
        "level": level,
        "xp": xp,
    }


def filter_doorway_props(
    props: list[dict], width: float, cell: tuple[int, int]
) -> list[dict]:
    """Enforce visual doorway clearance so trees/logs/pillars never clip across gate arches."""
    dirs = CELL_DIRS.get(cell, set())
    ckey = f"{cell[0]},{cell[1]}"
    nx = NORTH_X.get(ckey, 0.50) * width
    sx = 0.50 * width
    out: list[dict] = []
    for prop in props:
        piece = prop["piece"]
        if piece in DECAL_PIECES:
            out.append(prop)
            continue
        px = float(prop["x"])
        d = float(prop["depth"])
        wide_log = piece in ("logMossy", "fallenTrunk")
        # Side gates (W / E): keep arch & adjacent root zone clean
        if "W" in dirs and px < (190.0 if wide_log else 145.0):
            continue
        if "E" in dirs and px > width - (190.0 if wide_log else 145.0):
            continue
        # North gate (N): native granflorispathtree03 frames the arch; keep logs & trees off it
        if "N" in dirs and d >= 0.68 and abs(px - nx) < (210.0 if wide_log else 140.0):
            continue
        # South gate (S): keep foreground gate entrance clear
        if "S" in dirs and d <= 0.22 and abs(px - sx) < (150.0 if wide_log else 110.0):
            continue
        out.append(prop)
    return out


def build_recorded_rooms() -> list[dict]:
    """7 main-route rooms measured 1:1 from `00006-猛毒雷鸣废墟.mp4`."""
    rooms: list[dict] = []

    # ── R0 (0,0) 猛毒废墟入口 (width 958.6, E gate only) ──
    # Video 16.4..49.8s: Lv6 青哥布林 x5 (42 Exp) + Lv10 投掷十夫长 x3 (140 Exp)
    # Props: 3 tall pale stone pillars, 2 broken stone pillars, central giant trunk + flanking trees, tall grass
    r0_props = [
        # Back-wall Set 03 leafy green-canopy trees (keep x < 810 so E gate is framed cleanly)
        p("stump", 85, 1.0),
        p("treeDeadTall", 215, 1.0),
        p("treeLeafy", 355, 1.0),
        p("treeLeafy", 470, 1.0),
        p("treeDeadTall", 615, 1.0),
        p("treeLeafy", 745, 1.0),
        # 3 complete pale stone pillars (left-mid back, center back, right-mid)
        p("pillarPale", 235, 0.56),
        p("pillarPale", 455, 0.70),
        p("pillarPale", 685, 0.52),
        # 2 broken stone pillars (front center-left, front center-right)
        p("pillar", 405, 0.20),
        p("pillar", 625, 0.16),
        # Tall grass & subtle floor foliage
        p("grass", 145, 0.42),
        p("grassThin", 275, 0.78),
        p("grass", 365, 0.58),
        p("grassThin", 540, 0.66),
        p("grass", 735, 0.34),
        p("grassThin", 790, 0.72),
        p("grassPatch", 180, 0.14),
        p("grassFlower", 520, 0.18),
        p("bush", 295, 0.08),
    ]
    r0_enemies = [
        e("goblinBlue", 415, 310, 6, 42),
        e("goblinBlue", 520, 210, 6, 42),
        e("goblinBlue", 595, 160, 6, 42),
        e("goblinBlue", 705, 295, 6, 42),
        e("goblinBlue", 760, 185, 6, 42),
        e("throwerElite", 650, 240, 10, 140),
        e("throwerElite", 790, 320, 10, 140),
        e("throwerElite", 830, 225, 10, 140),
    ]
    rooms.append({
        "name": "猛毒废墟入口",
        "kind": "normal",
        "width": 958.6,
        "scatter": ZERO_SCATTER,
        "enemies": r0_enemies,
        "props": filter_doorway_props(r0_props, 958.6, (0, 0)),
    })

    # ── R1 (1,0) 枯林毒径 (width 1118.3, W + S gates) ──
    # Video 50.1..83.9s: Lv6 青哥布林 x5 + Lv8/9 冰霜哥布林 x2 + Lv10 投掷十夫长 x2
    # Props: 3 barrels, 2 red apple trees, 2 foreground logs, 2 green swamps, 1 moss boulder
    r1_props = [
        p("treeLeafy", 215, 1.0),
        p("treeDead", 465, 1.0),
        p("treeDeadTall", 620, 1.0),
        p("treeDeadTall", 865, 1.0),
        p("treeLeafy", 995, 1.0),
        # 2 red apple trees
        p("appleTree", 365, 0.84),
        p("appleTree", 745, 0.82),
        # 3 barrels
        p("barrel", 310, 0.66),
        p("barrel", 345, 0.22),
        p("barrel", 785, 0.24),
        # 2 green swamps (left-mid & right-mid)
        p("swampMedium", 335, 0.44),
        p("swampMedium", 775, 0.48),
        # 1 moss boulder (front right-mid)
        p("rockFlat", 910, 0.28),
        # 2 foreground logs (clear of S gate at x≈559)
        p("logMossy", 255, 0.05),
        p("logMossy", 825, 0.05),
        # Grass & flowers
        p("grass", 240, 0.56),
        p("grassThin", 515, 0.68),
        p("grass", 660, 0.36),
        p("grassFlower", 770, 0.46),
        p("flower", 320, 0.42),
    ]
    r1_enemies = [
        e("goblinBlue", 420, 290, 6, 42),
        e("goblinBlue", 485, 190, 6, 42),
        e("goblinBlue", 590, 320, 6, 42),
        e("goblinBlue", 675, 215, 6, 42),
        e("goblinBlue", 780, 285, 6, 42),
        e("frostGoblin", 640, 260, 8, 112),
        e("frostGoblin", 845, 200, 9, 125),
        e("throwerElite", 730, 330, 10, 140),
        e("throwerElite", 905, 255, 10, 140),
    ]
    rooms.append({
        "name": "枯林毒径",
        "kind": "normal",
        "width": 1118.3,
        "scatter": ZERO_SCATTER,
        "enemies": r1_enemies,
        "props": filter_doorway_props(r1_props, 1118.3, (1, 0)),
    })

    # ── R2 (1,1) 毒雾林地 (width 1118.3, N @ 0.62 + E + S gates) ──
    # Video 84.3..133.0s: Lv8/10 萤光猫妖 x2 + Lv9 投掷十夫长 x2 + Lv10 暗咒猫妖 x1
    #   + 精英暗咒猫妖 x1 + Lv12 冰霜哥布林 x2
    # Props: 6 broken stone pillars (3 pairs), 1 medium poison swamp, 1 barrel, 1 apple tree
    r2_props = [
        p("treeLeafy", 110, 1.0),
        p("treeDeadTall", 275, 1.0),
        p("treeLeafy", 435, 1.0),
        p("treeDeadTall", 895, 1.0),
        # 1 apple tree (far left front-mid)
        p("appleTree", 165, 0.60),
        # 1 medium purple poison swamp (left-mid front)
        p("poisonSwampMedium", 315, 0.34),
        # 6 broken stone pillars in 3 pairs (avoiding N gate x≈693)
        p("pillar", 520, 0.72),
        p("pillar", 575, 0.72),
        p("pillar", 470, 0.28),
        p("pillar", 530, 0.28),
        p("pillar", 790, 0.28),
        p("pillar", 850, 0.28),
        # 1 barrel (back center-right beside pillar pair)
        p("barrel", 620, 0.70),
        # Tall grass & decals
        p("grass", 245, 0.48),
        p("grassThin", 390, 0.62),
        p("grass", 740, 0.50),
        p("grassPatch", 310, 0.22),
    ]
    r2_enemies = [
        e("sirogaru", 435, 290, 8, 112),
        e("sirogaru", 615, 195, 10, 140),
        e("throwerElite", 735, 310, 9, 125),
        e("throwerElite", 870, 225, 9, 125),
        e("kurogaru", 545, 240, 10, 140),
        e("kurogaruChampion", 665, 275, 10, 280),
        e("frostGoblin", 785, 185, 12, 188),
        e("frostGoblin", 915, 280, 12, 188),
    ]
    rooms.append({
        "name": "毒雾林地",
        "kind": "normal",
        "width": 1118.3,
        "scatter": ZERO_SCATTER,
        "enemies": r2_enemies,
        "props": filter_doorway_props(r2_props, 1118.3, (1, 1)),
    })

    # ── R3 (2,1) 诅咒沼地 (width 1118.3, W + E gates) ──
    # Video 133.4..177.9s: Lv6 青哥布林 x3 + Lv9 冰霜哥布林 x2 + Lv10 投掷十夫长 x2
    #   + Lv10 萤光猫妖 x1 + 精英 Lv9 诅咒之暗咒猫妖 x1
    # Props: 1 red treasure chest, 1 medium poison swamp, 1 green swamp, 1 apple tree, 3 barrels, 2 logs
    r3_props = [
        p("treeLeafy", 230, 1.0),
        p("treeDeadTall", 410, 1.0),
        p("treeDead", 775, 1.0),
        p("treeLeafy", 915, 1.0),
        # 1 red wooden treasure chest (front left-mid)
        p("chest", 220, 0.24),
        # 1 green swamp (front center-left) & 1 purple poison swamp (mid right)
        p("swampMedium", 405, 0.28),
        p("poisonSwampMedium", 690, 0.48),
        # 1 apple tree (center-right)
        p("appleTree", 615, 0.82),
        # 3 barrels (1 behind tree, 2 paired front-right)
        p("barrel", 685, 0.76),
        p("barrel", 830, 0.24),
        p("barrel", 880, 0.22),
        # 2 foreground logs (bottom-left near chest, bottom-right)
        p("logMossy", 235, 0.04),
        p("logMossy", 865, 0.04),
        # Grass
        p("grass", 315, 0.56),
        p("grassThin", 510, 0.64),
        p("grass", 770, 0.42),
    ]
    r3_enemies = [
        e("goblinBlue", 415, 295, 6, 42),
        e("goblinBlue", 505, 200, 6, 42),
        e("goblinBlue", 620, 325, 6, 42),
        e("frostGoblin", 695, 220, 9, 125),
        e("frostGoblin", 825, 295, 9, 125),
        e("throwerElite", 760, 185, 10, 140),
        e("throwerElite", 905, 260, 10, 140),
        e("sirogaru", 565, 250, 10, 140),
        e("kurogaruChampion", 660, 275, 9, 251),
    ]
    rooms.append({
        "name": "诅咒沼地",
        "kind": "normal",
        "width": 1118.3,
        "scatter": ZERO_SCATTER,
        "enemies": r3_enemies,
        "props": filter_doorway_props(r3_props, 1118.3, (2, 1)),
    })

    # ── R4 (3,1) 暗咒林道 (width 1118.3, W + N @ 0.82 + S gates) ──
    # Video 178.3..228.0s: Lv9/10 暗咒猫妖 x2 + Lv8/10 萤光猫妖 x2 + Lv8/9/11 冰霜哥布林 x5 (no SeaGab)
    # Props: 1 large poison swamp, 1 green swamp, 2 tall pale pillars, 3 broken pillars, 5 barrels
    r4_props = [
        p("treeLeafy", 225, 1.0),
        p("treeDead", 415, 1.0),
        p("treeDeadTall", 630, 1.0),
        # 1 large purple poison swamp (left-mid back) + 1 green swamp (left-mid front)
        p("poisonSwampLarge", 325, 0.62),
        p("swampMedium", 335, 0.24),
        # 2 complete pale stone pillars
        p("pillarPale", 545, 0.72),
        p("pillarPale", 675, 0.28),
        # 3 broken stone pillars in triangle (left-front of N gate at x≈917)
        p("pillar", 735, 0.66),
        p("pillar", 795, 0.66),
        p("pillar", 765, 0.36),
        # 5 barrels (2 right of poison swamp, 3 clustered front right-mid)
        p("barrel", 455, 0.60),
        p("barrel", 465, 0.28),
        p("barrel", 730, 0.18),
        p("barrel", 770, 0.18),
        p("barrel", 810, 0.18),
        # Grass
        p("grass", 240, 0.44),
        p("grassThin", 585, 0.56),
        p("grass", 855, 0.42),
    ]
    r4_enemies = [
        e("kurogaru", 450, 295, 9, 125),
        e("kurogaru", 665, 225, 10, 140),
        e("sirogaru", 525, 200, 8, 112),
        e("sirogaru", 775, 295, 10, 140),
        e("frostGoblin", 590, 315, 8, 112),
        e("frostGoblin", 690, 185, 8, 112),
        e("frostGoblin", 810, 235, 9, 125),
        e("frostGoblin", 875, 300, 9, 125),
        e("frostGoblin", 930, 215, 11, 154),
    ]
    rooms.append({
        "name": "暗咒林道",
        "kind": "normal",
        "width": 1118.3,
        "scatter": ZERO_SCATTER,
        "enemies": r4_enemies,
        "props": filter_doorway_props(r4_props, 1118.3, (3, 1)),
    })

    # ── R5 (3,0) 毒猫领地 (width 1118.3, W Boss gate + S gate) ──
    # Video 228.3..257.6s: open arena; Lv9 暗咒 x1, Lv8 猫妖 x1, Lv8/10 萤光 x2,
    #   Lv10 投掷十夫长 x2, Lv9 冰霜哥布林 x1, Lv6 青哥布林 x1
    # Props: 1 apple tree, 3 barrels, open floor
    r5_props = [
        p("treeDead", 240, 1.0),
        p("treeDeadTall", 440, 1.0),
        p("treeDead", 615, 1.0),
        p("treeDeadTall", 865, 1.0),
        p("treeLeafy", 990, 1.0),
        # 1 apple tree (mid-right back)
        p("appleTree", 735, 0.82),
        # 3 barrels (far left mid, 2 side-by-side center front)
        p("barrel", 185, 0.50),
        p("barrel", 475, 0.24),
        p("barrel", 525, 0.24),
        # Open meadow foliage
        p("grass", 285, 0.62),
        p("grassThin", 615, 0.48),
        p("grass", 845, 0.54),
        p("grassPatch", 365, 0.30),
        p("grassFlower", 760, 0.32),
    ]
    r5_enemies = [
        e("kurogaru", 435, 290, 9, 125),
        e("lugaru", 530, 215, 8, 112),
        e("sirogaru", 605, 310, 8, 112),
        e("sirogaru", 715, 210, 10, 140),
        e("throwerElite", 345, 240, 10, 140),
        e("throwerElite", 810, 285, 10, 140),
        e("frostGoblin", 650, 255, 9, 125),
        e("goblinBlue", 480, 185, 6, 42),
    ]
    rooms.append({
        "name": "毒猫领地",
        "kind": "normal",
        "width": 1118.3,
        "scatter": ZERO_SCATTER,
        "enemies": r5_enemies,
        "props": filter_doorway_props(r5_props, 1118.3, (3, 0)),
    })

    # ── R6 (2,0) 毒猫王巢穴 (Boss, width 1278.1, E gate only) ──
    # Video 258.0..326.0s: Lv11 领主-毒猫王 x1 (616 Exp) + Lv8 猫妖 x1 + Lv9 萤光猫妖 x1 + 暗咒猫妖 x3 + 冰霜哥布林 x2
    # Props: 2 giant slanted logs along back, 2 moss stone heads right-back, 1 large poison swamp,
    #   3 clusters of purple poison flowers, 2 red chests left, 2 barrels, 1 large green swamp, 1 apple tree
    r6_props = [
        p("treeDeadTall", 125, 1.0),
        p("treeLeafy", 385, 1.0),
        p("treeDeadTall", 620, 1.0),
        p("treeLeafy", 995, 1.0),
        # 2 giant slanted fallen logs spanning back forest
        p("logMossy", 445, 0.98),
        p("logMossy", 815, 0.98),
        # 2 large moss stone heads / statues (back-right, left of E gate)
        p("rockFlat", 1020, 0.84),
        p("rockFlat", 1095, 0.72),
        # 1 apple tree (mid-left)
        p("appleTree", 285, 0.78),
        # 2 red wooden treasure chests (left back & left front)
        p("chest", 145, 0.72),
        p("chest", 165, 0.24),
        # 1 large green swamp (mid-left) & 1 large purple poison swamp (mid-right)
        p("swampLarge", 435, 0.44),
        p("poisonSwampLarge", 810, 0.46),
        # 3 clusters of purple poison flowers (behind swamp x2, front of swamp x2, mid-left front x1)
        p("poisonGrass", 785, 0.70),
        p("poisonGrass", 825, 0.68),
        p("poisonGrass", 795, 0.26),
        p("poisonGrass", 830, 0.22),
        p("poisonGrass", 495, 0.22),
        # 2 barrels (front beside poison swamp & mid-left front)
        p("barrel", 915, 0.26),
        p("barrel", 535, 0.24),
        # Tall grass & flowers
        p("grass", 215, 0.48),
        p("grass", 355, 0.56),
        p("grassThin", 640, 0.60),
        p("grass", 720, 0.48),
        p("grassThin", 940, 0.52),
        p("flower", 250, 0.36),
        p("flower", 695, 0.56),
    ]
    r6_enemies = [
        e("penrilBoss", 370, 260, 11, 616),
        e("lugaru", 460, 195, 8, 112),
        e("sirogaru", 545, 315, 9, 125),
        e("kurogaru", 595, 235, 9, 125),
        e("kurogaru", 700, 295, 9, 125),
        e("kurogaru", 780, 195, 10, 140),
        e("frostGoblin", 490, 275, 9, 125),
        e("frostGoblin", 650, 185, 10, 140),
    ]
    rooms.append({
        "name": "毒猫王巢穴",
        "kind": "boss",
        "width": 1278.1,
        "scatter": ZERO_SCATTER,
        "enemies": r6_enemies,
        "props": filter_doorway_props(r6_props, 1278.1, (2, 0)),
    })

    return rooms


def parse_pvf_off_route_map(
    pvf: PvfArchive,
    mobs: dict[int, str],
    objs: dict[int, str],
    map_name: str,
    cell: tuple[int, int],
) -> dict:
    toks = pvf.tokens(f"map/sunderlandpoison/{map_name}")
    sec = None
    data: dict[str, list] = {}
    for k, v in toks:
        if k == 5:
            sec = v
            data.setdefault(sec, [])
        elif sec:
            data[sec].append(v)

    ntiles = max(5, len(data.get("[tile]", [])))
    native_w = ntiles * 224.0
    width = round(native_w * NATIVE_SCALE, 1)

    props: list[dict] = []

    a_raw = data.get("[animation]", [])
    for j in range(0, len(a_raw) - 4, 5):
        ani_stem = str(a_raw[j]).replace("\\", "/").split("/")[-1].replace(".ani", "").lower()
        layer = str(a_raw[j + 1]).lower()
        ax = float(a_raw[j + 2])
        ay = float(a_raw[j + 3])
        piece = ANI_TO_PIECE.get(ani_stem)
        if not piece or ax < -60 or ax > native_w + 60:
            continue
        wx = round(ax * NATIVE_SCALE, 1)
        if layer == "[closeback]":
            depth = 1.0
        elif layer == "[close]":
            depth = 0.0
        else:
            depth = round(map_y_to_depth(ay), 3)
        props.append(p(piece, wx, depth))

    o_raw = data.get("[passive object]", [])
    for j in range(0, len(o_raw) - 3, 4):
        oid = o_raw[j]
        ox = float(o_raw[j + 1])
        oy = float(o_raw[j + 2])
        oname = objs.get(oid, "").replace("\\", "/").split("/")[-1].replace(".obj", "")
        piece = OBJ_TO_PIECE.get(oname)
        if not piece or ox < -40 or ox > native_w + 40:
            continue
        wx = round(ox * NATIVE_SCALE, 1)
        depth = round(map_y_to_depth(oy), 3)
        props.append(p(piece, wx, depth))

    m_raw = data.get("[monster]", [])
    enemies: list[dict] = []
    j = 0
    while j + 9 < len(m_raw):
        mid = m_raw[j]
        if isinstance(mid, int) and mid in mobs:
            mstem = mobs[mid].replace("\\", "/").split("/")[-1].replace(".mob", "")
            raw_lvl = int(m_raw[j + 2])
            mx = float(m_raw[j + 3])
            my = float(m_raw[j + 4])
            kind, def_lvl, def_xp = MOB_MAP.get(mstem, ("goblinBlue", 6, 42))
            lvl = raw_lvl if raw_lvl >= 6 else def_lvl
            wx = round(max(60.0, min(width - 60.0, mx * NATIVE_SCALE)), 1)
            share = map_y_to_depth(my)
            enemies.append(e(kind, wx, max(0.14, min(0.86, share)), lvl, def_xp))
            j += 10
        else:
            j += 1

    dedup_props: list[dict] = []
    seen = set()
    for prop in filter_doorway_props(props, width, cell):
        key = (prop["piece"], int(prop["x"] // 10), int(prop["depth"] * 20))
        if key not in seen:
            seen.add(key)
            dedup_props.append(prop)

    return {
        "width": width,
        "scatter": ZERO_SCATTER,
        "enemies": enemies,
        "props": dedup_props,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--client",
        type=Path,
        default=DEFAULT_CLIENT,
        help="Path to local DNF client root directory",
    )
    args = parser.parse_args()

    pvf = PvfArchive(args.client / "Script_70.pvf")
    mob_lst = pvf.tokens("monster/monster.lst")
    mobs = {mob_lst[i][1]: str(mob_lst[i + 1][1]) for i in range(0, len(mob_lst) - 1, 2)}
    obj_lst = pvf.tokens("passiveobject/passiveobject.lst")
    objs = {obj_lst[i][1]: str(obj_lst[i + 1][1]) for i in range(0, len(obj_lst) - 1, 2)}

    core_t = json.loads(CORE_TABLES.read_text(encoding="utf-8"))

    poison = core_t["STAGES"]["sunderlandpoison"]
    poison["level"] = [8, 11]
    poison["bossBanner"] = "领主 - 毒猫王"
    poison["propsAreMeasured"] = True
    poison["dungeon"] = {
        "cols": 4,
        "rows": 3,
        "shape": [
            "RRRR",
            ".RRR",
            ".RRR",
        ],
        "entry": [0, 0],
        "boss": [2, 0],
        "entryRoom": 0,
        "bossRoom": 6,
        "pins": {
            "0,0": 0,
            "1,0": 1,
            "1,1": 2,
            "2,1": 3,
            "3,1": 4,
            "3,0": 5,
            "2,0": 6,
            "1,2": 7,
            "2,2": 8,
            "3,2": 9,
        },
        "northX": NORTH_X,
        "links": [
            # Main 7-room spiral: (0,0)->(1,0)->(1,1)->(2,1)->(3,1)->(3,0)->(2,0) Boss
            [[0, 0], [1, 0]],
            [[1, 0], [1, 1]],
            [[1, 1], [2, 1]],
            [[2, 1], [3, 1]],
            [[3, 1], [3, 0]],
            [[3, 0], [2, 0]],
            # Off-route row-2 rooms: (1,1)<->(1,2)<->(2,2)<->(3,2)<->(3,1)
            [[1, 1], [1, 2]],
            [[1, 2], [2, 2]],
            [[2, 2], [3, 2]],
            [[3, 1], [3, 2]],
        ],
    }

    new_rooms = build_recorded_rooms()
    for idx, room in enumerate(new_rooms):
        print(
            f"Room {idx:2d} (00006 video   ): width={room['width']:6.1f}  "
            f"enemies={len(room['enemies']):2d}  props={len(room['props']):2d}"
        )

    for idx, title, kind, cell, map_name in OFF_ROUTE_ASSIGNMENTS:
        parsed = parse_pvf_off_route_map(pvf, mobs, objs, map_name, cell)
        room = {
            "name": title,
            "kind": kind,
            "width": parsed["width"],
            "scatter": parsed["scatter"],
            "enemies": parsed["enemies"],
            "props": parsed["props"],
        }
        new_rooms.append(room)
        print(
            f"Room {idx:2d} ({map_name:14s}): width={room['width']:6.1f}  "
            f"enemies={len(room['enemies']):2d}  props={len(room['props']):2d}"
        )

    poison["rooms"] = new_rooms
    CORE_TABLES.write_text(
        json.dumps(core_t, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(f"Updated {CORE_TABLES}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
