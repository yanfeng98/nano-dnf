#!/usr/bin/env python3
"""Sync all 10 Sunderland Poison (猛毒雷鸣废墟) rooms, props, and monsters
from local Script_70.pvf (`map/sunderlandpoison/*.map`) into:
  - rust/core-rs/src/tables.json (STAGES.sunderlandpoison)

Dungeon grid follows ADR 0068 (reference video `00006-猛毒雷鸣废墟.mp4` 4x3 10-room spiral):
  Row 0: (0,0) Entry -> (1,0)   [no E link]   (2,0) Boss <- (3,0)
  Row 1:   .            (1,1) -> (2,1) -> (3,1)
  Row 2:   .            (1,2) <-> (2,2) <-> (3,2)  (3 off-route PVF rooms)

Coordinate conversion matches rust/core-rs/src/constants.rs:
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

# Room index -> (name, kind, .map filename in map/sunderlandpoison/)
# Rooms 0..6: 7 main-route spiral rooms aligned 1:1 with 00006-猛毒雷鸣废墟.mp4
# Rooms 7..9: 3 off-route row-2 rooms from Script_70.pvf
ROOM_MAP_ASSIGNMENTS: list[tuple[int, str, str, str]] = [
    (0, "猛毒废墟入口", "normal", "s801(1,0).map"),
    (1, "枯林毒径", "normal", "e803(2,0).map"),
    (2, "毒雾林地", "normal", "n818(1,2).map"),
    (3, "诅咒沼地", "normal", "n804(2,0).map"),
    (4, "暗咒林道", "normal", "n824(3,3).map"),
    (5, "毒猫领地", "normal", "n808(3,1).map"),
    (6, "毒猫王巢穴", "boss", "b827(2,2).map"),
    # 3 off-route rooms on row 2
    (7, "西南毒潭", "normal", "n820(1,3).map"),
    (8, "腐沼深处", "normal", "h828(2,2).map"),
    (9, "东南废墟", "normal", "h826(3,2).map"),
]

# Animation filename (lowercase stem) -> sunderland-scene.png piece name
ANI_TO_PIECE: dict[str, str] = {
    "tree0": "trunkTall",
    "tree4": "trunkTall",
    "tree1": "trunkBent",
    "tree3": "trunkBent",
    "tree2": "trunkMossy",
    "smalltree0": "treeLeafy",
    "smalltree1": "stump",
    "stonepillar0": "pillar",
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

# Passive object name (stem) -> sunderland-scene.png piece name
# Ticket #10 will upgrade PoisonSwamp* and PoisonGlass* to native poison hazard/decal pieces.
OBJ_TO_PIECE: dict[str, str] = {
    "Barrel": "barrel",
    "StonePillar2": "wallStone",
    "SmallPillar2": "pillar",
    "ActionStonePillar": "pillar",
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

# PVF .mob stem -> (core-rs kind, default_level, default_xp)
# Ticket #11 replaces Kurogaru/champion with kurogaru/kurogaruChampion;
# Ticket #12 replaces Penril placeholder with penrilBoss.
MOB_MAP: dict[str, tuple[str, int, int]] = {
    "Goblin": ("goblinBlue", 8, 46),
    "CowardGoblin": ("coward", 8, 46),
    "SeaGab": ("goblinBlue", 8, 48),
    "FlagSeaGab": ("frostGoblin", 9, 54),
    "GoblinTaskmaster": ("deepElite", 9, 58),
    "GoblinThrowerTaskmaster": ("throwerElite", 10, 62),
    "Lugaru": ("lugaru", 8, 52),
    "Sirogaru": ("sirogaru", 9, 54),
    "Kurogaru": ("kurogaru", 9, 58),
    "TauAssaulter": ("tauVanguard", 10, 76),
    "TauBeast": ("tauVanguard", 10, 76),
    "Penril": ("penrilBoss", 11, 520),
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


def parse_map(
    pvf: PvfArchive,
    mobs: dict[int, str],
    objs: dict[int, str],
    map_name: str,
    room_idx: int,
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

    # 1. Background / map [animation] props
    a_raw = data.get("[animation]", [])
    for j in range(0, len(a_raw) - 4, 5):
        ani_stem = str(a_raw[j]).replace("\\", "/").split("/")[-1].replace(".ani", "").lower()
        layer = str(a_raw[j + 1]).lower()
        ax = float(a_raw[j + 2])
        ay = float(a_raw[j + 3])
        piece = ANI_TO_PIECE.get(ani_stem)
        if not piece:
            continue
        if ax < -60 or ax > native_w + 60:
            continue
        wx = round(ax * NATIVE_SCALE, 1)
        if layer == "[closeback]":
            depth = 1.0
        elif layer == "[close]":
            depth = 0.0
        else:
            depth = round(map_y_to_depth(ay), 3)
        props.append({
            "piece": piece,
            "x": wx,
            "depth": depth,
            "scale": [NS, NS],
        })

    # 2. [passive object] props
    o_raw = data.get("[passive object]", [])
    for j in range(0, len(o_raw) - 3, 4):
        oid = o_raw[j]
        ox = float(o_raw[j + 1])
        oy = float(o_raw[j + 2])
        oname = objs.get(oid, "").replace("\\", "/").split("/")[-1].replace(".obj", "")
        piece = OBJ_TO_PIECE.get(oname)
        if not piece:
            continue
        if ox < -40 or ox > native_w + 40:
            continue
        wx = round(ox * NATIVE_SCALE, 1)
        depth = round(map_y_to_depth(oy), 3)
        props.append({
            "piece": piece,
            "x": wx,
            "depth": depth,
            "scale": [NS, NS],
        })

    # Boss room (room 6) includes appleTree per reference video
    if room_idx == 6 and not any(p["piece"] == "appleTree" for p in props):
        props.append({
            "piece": "appleTree",
            "x": round(160.0 * NATIVE_SCALE, 1),
            "depth": 0.98,
            "scale": [NS, NS],
        })

    # 3. [monster] roster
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
            kind, def_lvl, def_xp = MOB_MAP.get(mstem, ("goblinBlue", 8, 48))
            lvl = raw_lvl if raw_lvl >= 6 else def_lvl
            wx = round(max(60.0, min(width - 60.0, mx * NATIVE_SCALE)), 1)
            share = map_y_to_depth(my)
            wz = round(25.0 + share * 480.0, 1)
            enemies.append({
                "type": kind,
                "x": wx,
                "z": wz,
                "level": lvl,
                "xp": def_xp,
            })
            j += 10
        else:
            j += 1

    # Room 3 ((2,1)): green-named champion 「诅咒之暗咒猫妖」 (Lv.9)
    if room_idx == 3:
        upgraded = False
        for e in enemies:
            if e["type"] == "kurogaru":
                e["type"] = "kurogaruChampion"
                e["level"] = 9
                e["xp"] = 105
                upgraded = True
                break
        if not upgraded:
            enemies.insert(0, {
                "type": "kurogaruChampion",
                "x": round(width * 0.48, 1),
                "z": 240.0,
                "level": 9,
                "xp": 105,
            })

    # Deduplicate overlapping identical props within ~10px
    dedup_props: list[dict] = []
    seen = set()
    for p in props:
        key = (p["piece"], int(p["x"] // 10), int(p["depth"] * 20))
        if key not in seen:
            seen.add(key)
            dedup_props.append(p)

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
        "northX": {
            "1,1": 0.44,
            "3,0": 0.50,
            "1,2": 0.50,
            "3,2": 0.50,
        },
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

    new_rooms = []
    for idx, title, kind, map_name in ROOM_MAP_ASSIGNMENTS:
        parsed = parse_map(pvf, mobs, objs, map_name, idx)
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
