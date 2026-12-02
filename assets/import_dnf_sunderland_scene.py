#!/usr/bin/env python3
"""Bake 雷鸣废墟 (Sunderland) Set 03 room art out of the local DNF client.

Outputs:
  - `assets/sunderland-scene.png` (shelf-packed RGBA atlas)
  - `assets/dnf_src/sunderland-scene.json` (piece name -> [x, y, w, h] rects)

All art is extracted 100% from native `.NPK` assets (Gran-Floris Set 03, verified
against `/home/luyanfeng/luyanfeng/dnf-素材/00005-雷鸣废墟.mp4`):
  - `sprite_map.NPK`: `03far1`, `03mid1`, `03tile00..03`, `03obj001..503`
  - `sprite_map_pathgate.NPK`: `granfloris*gate03`, `granfloris*door03`, `granflorisbush03`
  - `sprite_map_breakableobject.NPK`: `grass1sunderland`, `grass2sunderland`, `barrel` (0..12)
  - `sprite_map_breakableobject_actiontreerenew.NPK`: `actiontree1-sunderland`
"""

from __future__ import annotations

import io
import json
import pathlib
from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "sunderland-scene.png"
META = ROOT / "assets" / "dnf_src" / "sunderland-scene.json"

MAP = "sprite_map.NPK"
GATE = "sprite_map_pathgate.NPK"
BREAK = "sprite_map_breakableobject.NPK"
TREERENEW = "sprite_map_breakableobject_actiontreerenew.NPK"
TRAP = "sprite_map_trap.NPK"

PIECES: list[tuple[str, str, str, int]] = [
    # Backdrop & ground strips (Set 03)
    ("far", MAP, "sprite/map/03far1.img", 0),
    ("mid", MAP, "sprite/map/03mid1.img", 0),
    ("fog", MAP, "sprite/map/fog.img", 0),
    ("tile0", MAP, "sprite/map/03tile00.img", 0),
    ("tile1", MAP, "sprite/map/03tile01.img", 0),
    ("tile2", MAP, "sprite/map/03tile02.img", 0),
    ("tile3", MAP, "sprite/map/03tile03.img", 0),
    # Ground swamp puddles (Room 4 / side rooms)
    ("swampLarge", TRAP, "sprite/map/trap/swamp1.img", 0),
    ("swampMedium", TRAP, "sprite/map/trap/swamp2.img", 0),
    ("swampSmall", TRAP, "sprite/map/trap/swamp3.img", 0),
    # Set 03 trees, ruins, rocks, undergrowth
    ("trunkTall", MAP, "sprite/map/03obj101.img", 0),
    ("trunkBent", MAP, "sprite/map/03obj102.img", 0),
    ("trunkMossy", MAP, "sprite/map/03obj103.img", 0),
    ("treeLeafy", MAP, "sprite/map/03obj300.img", 0),
    ("appleTree", TREERENEW, "sprite/map/breakableobject/actiontreerenew/actiontree1-sunderland.img", 0),
    ("stump", MAP, "sprite/map/03obj400.img", 0),
    ("wallStone", MAP, "sprite/map/03obj008.img", 0),
    ("rockFlat", MAP, "sprite/map/03obj009.img", 0),
    ("rockSmall", MAP, "sprite/map/03obj010.img", 0),
    ("pillar", MAP, "sprite/map/03obj006.img", 0),
    ("bush", MAP, "sprite/map/03obj001.img", 0),
    ("flower", MAP, "sprite/map/03obj002.img", 0),
    ("poisonFlower", TRAP, "sprite/map/trap/cryplant.img", 0),
    ("grass", BREAK, "sprite/map/breakableobject/grass1sunderland.img", 0),
    ("grassThin", BREAK, "sprite/map/breakableobject/grass2sunderland.img", 0),
    ("grassFlower", MAP, "sprite/map/03obj202.img", 0),
    ("sprout", MAP, "sprite/map/03obj500.img", 0),
    ("firSmall", MAP, "sprite/map/03obj003.img", 0),
    ("firMid", MAP, "sprite/map/03obj004.img", 0),
    ("firTall", MAP, "sprite/map/03obj005.img", 0),
    ("pebble", MAP, "sprite/map/03obj007.img", 0),
    ("snagTall", MAP, "sprite/map/03obj011.img", 0),
    ("fallenTrunk", MAP, "sprite/map/03obj012.img", 0),
    ("stumpBroken", MAP, "sprite/map/03obj105.img", 0),
    ("trunkHollow", MAP, "sprite/map/03obj106.img", 0),
    ("snagShort", MAP, "sprite/map/03obj107.img", 0),
    ("snagStub", MAP, "sprite/map/03obj108.img", 0),
    ("ruinStone", MAP, "sprite/map/03obj109.img", 0),
    ("rockArch", MAP, "sprite/map/03obj110.img", 0),
    ("logMossy", MAP, "sprite/map/03obj111.img", 0),
    ("grassPatch", MAP, "sprite/map/03obj200.img", 0),
    ("grassWide", MAP, "sprite/map/03obj201.img", 0),
    ("treeDead", MAP, "sprite/map/03obj401.img", 0),
    ("treeDeadTall", MAP, "sprite/map/03obj402.img", 0),
    ("leaves", MAP, "sprite/map/03obj501.img", 0),
    ("leavesBroad", MAP, "sprite/map/03obj502.img", 0),
    ("leavesDense", MAP, "sprite/map/03obj503.img", 0),
    ("fgBush", GATE, "sprite/map/pathgate/granflorisbush03.img", 0),
    # Set 03 Gothic stone rune gates & iron-barred doors
    ("gate", GATE, "sprite/map/pathgate/granflorissidegate03.img", 0),
    ("gateUp", GATE, "sprite/map/pathgate/granflorisupgate03.img", 0),
    ("gateDown", GATE, "sprite/map/pathgate/granflorisdowngate03.img", 0),
    ("door", GATE, "sprite/map/pathgate/granflorissidedoor03.img", 0),
    ("doorUp", GATE, "sprite/map/pathgate/granflorisupdoor03.img", 0),
    ("doorDown", GATE, "sprite/map/pathgate/granflorisdowndoor03.img", 0),
    # Breakable wooden barrel (`barrel` = intact frame 0, `barrel1..12` = shards)
    ("barrel", BREAK, "sprite/map/breakableobject/barrel.img", 0),
    *[
        (f"barrel{i}", BREAK, "sprite/map/breakableobject/barrel.img", i)
        for i in range(1, 13)
    ],
]


def locate_npk(filename: str) -> pathlib.Path:
    for subdir in ("ImagePacks2", "ImagePacks2_70"):
        p = CLIENT / subdir / filename
        if p.exists():
            return p
    raise SystemExit(f"missing {filename}")


def load_pieces() -> list[tuple[str, Image.Image]]:
    packs: dict[str, NPK] = {}
    handles = []
    out: list[tuple[str, Image.Image]] = []
    try:
        for name, pack_name, entry_name, frame_idx in PIECES:
            if pack_name not in packs:
                h = open(locate_npk(pack_name), "rb")
                handles.append(h)
                npk = NPK.open(h)
                npk.load_all()
                packs[pack_name] = npk
            npk = packs[pack_name]
            target = next((e for e in npk.files if e.name == entry_name), None)
            if target is None:
                raise SystemExit(f"missing {entry_name} in {pack_name}")
            img = IMGFactory.open(io.BytesIO(target.data))
            pic = img.build(img.images[min(frame_idx, len(img.images) - 1)]).convert("RGBA")
            if name not in ("far", "mid", "tile0", "tile1", "tile2", "tile3"):
                bbox = pic.getbbox()
                if bbox:
                    pic = pic.crop(bbox)
            out.append((name, pic))
    finally:
        for h in handles:
            h.close()
    return out


def pack_atlas(pieces: list[tuple[str, Image.Image]], max_w: int = 2048, pad: int = 2) -> tuple[Image.Image, dict[str, list[int]]]:
    # Sort tallest first for compact shelf packing
    ordered = sorted(pieces, key=lambda kv: (-kv[1].height, -kv[1].width, kv[0]))
    x, y, row_h = pad, pad, 0
    placements: list[tuple[str, Image.Image, int, int]] = []
    used_w = 0
    for name, im in ordered:
        if x + im.width + pad > max_w:
            y += row_h + pad
            x = pad
            row_h = 0
        placements.append((name, im, x, y))
        used_w = max(used_w, x + im.width + pad)
        row_h = max(row_h, im.height)
        x += im.width + pad
    total_h = y + row_h + pad
    atlas = Image.new("RGBA", (used_w, total_h), (0, 0, 0, 0))
    rects: dict[str, list[int]] = {}
    for name, im, px, py in placements:
        atlas.alpha_composite(im, (px, py))
        rects[name] = [px, py, im.width, im.height]
    return atlas, rects


def main() -> int:
    pieces = load_pieces()
    atlas, rects = pack_atlas(pieces)
    OUT.parent.mkdir(parents=True, exist_ok=True)
    META.parent.mkdir(parents=True, exist_ok=True)
    atlas.save(OUT, optimize=True)
    META.write_text(json.dumps({"pieces": rects}, indent=2, sort_keys=True) + "\n")
    print(f"baked {OUT} ({atlas.width}x{atlas.height}), {len(rects)} pieces -> {META}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
