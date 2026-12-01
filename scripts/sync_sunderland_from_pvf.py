#!/usr/bin/env python3
"""Sync all 11 Sunderland (雷鸣废墟) rooms, props, monsters, and scene/portrait rects
from local Script_70.pvf + baked sunderland-scene.json into:
  - rust/core-rs/src/tables.json (ENEMY_TYPES + STAGES.sunderland)
  - rust/render-rs/src/tables.json (PORTRAITS + SUNDERLAND_SCENE.pieces)

Coordinate conversion matches rust/core-rs/src/constants.rs:
  NATIVE_SCALE = (720 / 640) / ((540 / (1080 / 265)) / 84) = 0.7132075471698113
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
from client_pvf import PvfArchive  # noqa: E402

PVF_PATH = Path("/mnt/c/dnf/地下城与勇士/Script_70.pvf")
CORE_TABLES = ROOT / "rust" / "core-rs" / "src" / "tables.json"
RENDER_TABLES = ROOT / "rust" / "render-rs" / "src" / "tables.json"
SCENE_META = ROOT / "assets" / "dnf_src" / "sunderland-scene.json"

NATIVE_SCALE = (720.0 / 640.0) / ((540.0 / (1080.0 / 265.0)) / 84.0)
NS = round(NATIVE_SCALE, 4)

# Room index -> (name, kind, .map filename in map/sunderland/)
# Rooms 0..5: 6 main-route rooms aligned 1:1 with 00005-雷鸣废墟.mp4
# Rooms 6..10: 5 unvisited side rooms from Script_70.pvf matching exact door masks
ROOM_MAP_ASSIGNMENTS: list[tuple[int, str, str, str]] = [
    (0, "雷鸣废墟入口", "normal", "s602.map"),
    (1, "枯木林道", "normal", "n603.map"),
    (2, "断壁古径", "normal", "e608.map"),
    (3, "阴沉林地", "normal", "h602.map"),
    (4, "先锋遗迹", "normal", "e609.map"),
    (5, "落雷凯诺圣地", "boss", "b608.map"),
    # 5 side rooms (Script_70.pvf exact door-mask matches; (4,1)=room 9 pinned to 616=h605.map by sunderland.dgn)
    (6, "雷鸣东径", "normal", "e607.map"),
    (7, "幽林东隅", "normal", "n604.map"),
    (8, "西林岔口", "normal", "h611.map"),
    (9, "雾林深处", "normal", "h605.map"),
    (10, "西南遗迹", "normal", "h613.map"),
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
    "Glass1": "grassPatch",
    "Glass2": "grassWide",
    "Glass3": "grassFlower",
    "Glass4": "leaves",
    "Glass5": "leavesBroad",
    "Glass6": "leavesDense",
    "Glass7": "sprout",
    "CryPlant": "bush",
    "PoisonGlass2": "grassFlower",
}

# PVF .mob stem -> (core-rs kind, default_level, default_xp)
MOB_MAP: dict[str, tuple[str, int, int]] = {
    "Goblin": ("grunt", 4, 37),
    "CowardGoblin": ("coward", 6, 37),
    "FlagSeaGab": ("frostGoblin", 8, 46),
    "SeaGab": ("frostGoblin", 8, 46),
    "GoblinTaskmaster": ("deepElite", 8, 46),
    "GoblinThrowerTaskmaster": ("throwerElite", 8, 46),
    "Lugaru": ("cat", 8, 46),
    "Sirogaru": ("sirogaru", 8, 46),
    "TauAssaulter": ("tauVanguard", 8, 68),
    "Kinol": ("kinolBoss", 8, 420),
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


def parse_map(pvf: PvfArchive, mobs: dict[int, str], objs: dict[int, str], map_name: str, room_idx: int) -> dict:
    toks = pvf.tokens(f"map/sunderland/{map_name}")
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
        # Skip far off-map decorations outside room bounds
        if ax < -60 or ax > native_w + 60:
            continue
        wx = round(ax * NATIVE_SCALE, 1)
        if layer == "[closeback]":
            depth = 1.0
        elif layer == "[close]":
            # Foreground bottom-edge prop (e.g. DeadTree0 stump in n603.map)
            depth = 0.0
        else:
            depth = round(map_y_to_depth(ay), 3)
        props.append({
            "piece": piece,
            "x": wx,
            "depth": depth,
            "scale": [NS, NS],
        })

    # 2. [passive object] props (pillars, barrels, apple trees, swamps, grass, ruins)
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

    # Room 5 (Boss, b608.map) in 00005-雷鸣废墟.mp4 (t=264s) visibly has an appleTree top-left
    if room_idx == 5 and not any(p["piece"] == "appleTree" for p in props):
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
            kind, def_lvl, def_xp = MOB_MAP.get(mstem, ("grunt", 8, 37))
            lvl = raw_lvl if raw_lvl > 0 else def_lvl
            wx = round(max(60.0, min(width - 60.0, mx * NATIVE_SCALE)), 1)
            # core-rs enemy z is in world depth units (~0..500); band_depth ~ 130/0.22 = 590 -> use 20..520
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

    # Room 3 ((2,1), h602.map): 00005-雷鸣废墟.mp4 (t=175s) features 闪电之冰霜哥布林 champion
    if room_idx == 3:
        upgraded = False
        for e in enemies:
            if e["type"] == "frostGoblin":
                e["type"] = "frostGoblinChampion"
                e["level"] = 8
                e["xp"] = 93
                upgraded = True
                break
        if not upgraded:
            enemies.insert(0, {
                "type": "frostGoblinChampion",
                "x": round(width * 0.48, 1),
                "z": 240.0,
                "level": 8,
                "xp": 93,
            })

    # Room 4 ((3,1), e609.map): ensure tauVanguard + frostGoblin presence per video Room 5 (t=226s)
    if room_idx == 4:
        if not any(e["type"] == "tauVanguard" for e in enemies):
            enemies.append({
                "type": "tauVanguard",
                "x": round(width * 0.62, 1),
                "z": 260.0,
                "level": 8,
                "xp": 68,
            })
        if not any(e["type"] == "frostGoblin" for e in enemies):
            enemies.append({
                "type": "frostGoblin",
                "x": round(width * 0.52, 1),
                "z": 180.0,
                "level": 8,
                "xp": 46,
            })

    # Deduplicate overlapping identical props within 8px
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
    pvf = PvfArchive(PVF_PATH)
    mob_lst = pvf.tokens("monster/monster.lst")
    mobs = {mob_lst[i][1]: str(mob_lst[i + 1][1]) for i in range(0, len(mob_lst) - 1, 2)}
    obj_lst = pvf.tokens("passiveobject/passiveobject.lst")
    objs = {obj_lst[i][1]: str(obj_lst[i + 1][1]) for i in range(0, len(obj_lst) - 1, 2)}

    core_t = json.loads(CORE_TABLES.read_text(encoding="utf-8"))

    # 1. Add frostGoblin and sirogaru to ENEMY_TYPES
    goblin_blue = json.loads(json.dumps(core_t["ENEMY_TYPES"]["goblinBlue"]))
    goblin_blue["name"] = "冰霜哥布林"
    goblin_blue["level"] = 8
    goblin_blue["hp"] = 148
    goblin_blue["damage"] = 9
    goblin_blue["xp"] = 46
    core_t["ENEMY_TYPES"]["frostGoblin"] = goblin_blue

    cat = json.loads(json.dumps(core_t["ENEMY_TYPES"]["cat"]))
    cat["name"] = "萤火猫妖"
    cat["level"] = 8
    cat["hp"] = 164
    cat["damage"] = 10
    cat["speed"] = 128
    cat["xp"] = 46
    core_t["ENEMY_TYPES"]["sirogaru"] = cat

    # Ensure frostGoblinChampion displays Lv8 闪电之冰霜哥布林
    core_t["ENEMY_TYPES"]["frostGoblinChampion"]["level"] = 8
    core_t["ENEMY_TYPES"]["kinolBoss"]["level"] = 8
    core_t["ENEMY_TYPES"]["tauVanguard"]["level"] = 8

    # 2. Rebuild STAGES.sunderland dungeon layout (5x3, 11 cells, 10 links from sunderland.dgn) & rooms from PVF
    sunder = core_t["STAGES"]["sunderland"]
    sunder["propsAreMeasured"] = True
    sunder["dungeon"] = {
        "cols": 5,
        "rows": 3,
        "shape": [
            "RRRRR",
            ".RRRR",
            ".R.R.",
        ],
        "entry": [0, 0],
        "boss": [3, 2],
        "entryRoom": 0,
        "bossRoom": 5,
        "pins": {
            "0,0": 0,
            "1,0": 1,
            "2,0": 2,
            "2,1": 3,
            "3,1": 4,
            "3,2": 5,
            "3,0": 6,
            "4,0": 7,
            "1,1": 8,
            "4,1": 9,
            "1,2": 10,
        },
        "northX": {
            "2,1": 0.44,
            "3,2": 0.26,
            "1,2": 0.50,
        },
        "links": [
            [[0, 0], [1, 0]],
            [[1, 0], [2, 0]],
            [[2, 0], [3, 0]],
            [[3, 0], [4, 0]],
            [[2, 0], [2, 1]],
            [[1, 1], [2, 1]],
            [[2, 1], [3, 1]],
            [[3, 1], [4, 1]],
            [[1, 1], [1, 2]],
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
            f"Room {idx:2d} ({map_name:8s}): width={room['width']:6.1f}  "
            f"enemies={len(room['enemies']):2d}  props={len(room['props']):2d}"
        )
    sunder["rooms"] = new_rooms
    CORE_TABLES.write_text(json.dumps(core_t, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"Updated {CORE_TABLES}")

    # 3. Sync SUNDERLAND_SCENE.pieces & PORTRAITS into render-rs/src/tables.json
    if SCENE_META.exists():
        render_t = json.loads(RENDER_TABLES.read_text(encoding="utf-8"))
        scene_meta = json.loads(SCENE_META.read_text(encoding="utf-8"))
        render_t["SUNDERLAND_SCENE"]["pieces"] = scene_meta["pieces"]
        render_t["PORTRAITS"]["frostGoblin"] = [3173, 0, 24, 24]
        render_t["PORTRAITS"]["sirogaru"] = [3197, 0, 24, 24]
        RENDER_TABLES.write_text(json.dumps(render_t, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
        print(f"Updated {RENDER_TABLES} ({len(scene_meta['pieces'])} scene pieces + frostGoblin/sirogaru portraits)")
    else:
        print(f"Skipped {RENDER_TABLES} ({SCENE_META} not present; run assets/import_dnf_sunderland_scene.py to regenerate)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
