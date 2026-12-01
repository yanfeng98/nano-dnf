#!/usr/bin/env python3
"""Bake native client .NPK 60/70 Arad Continent Town Map (`assets/townmap.png`, 800x660).

Top 800x600 (y=0..600):
1. Native parchment canvas:
   `ImagePacks2_70/sprite_interface2(ex).NPK` (fallback `sprite_interface2.NPK`)
   :: `sprite/interface2/worldmap_background.img` frame 0 (800x600).
2. Native 60/70 Simplified Chinese Arad continent road & region network:
   `ImagePacks2_70/sprite_interface2(ex).NPK`
   :: `sprite/interface2/arad_worldmap.img` frames 0..18 composited at native `(x, y)`.
3. Native dungeon entrance crossed-swords icons:
   `minimap_minimap_town.img` frame 1 (18x20) at dungeon nodes.
4. Native Town Map top/bottom chrome bar:
   `ImagePacks2_70/sprite_interface2_minimap_town(简体补丁).NPK`
   (fallback `sprite_interface2_minimap_town.NPK`)
   :: `sprite/interface2/minimap/town/minimap_minimap_town.img` frame 0 (800x600).

Bottom icon strip (800x60, y=600..660):
- (0, 600, 10, 16):   Native blue player pin (`minimap_minimap_town.img` frame 3)
- (16, 600, 24, 30):  Native cyan pin glow (`minimap_minimap_town.img` frame 5)
- (48, 600, 44, 44):  Native cyan pulse ring (`minimap_minimap_town.img` frame 6)
- (100 + i*20, 600, 15, 15): Native 15x15 NPC head icons from
  `sprite_interface2_minimap_town.NPK :: minimap_npcicon.img`:
    0=seria(3), 1=oran(36), 2=sinda(6), 3=gsd(7),
    4=firepot(8), 5=kanna(5), 6=fengzhen(14), 7=sharan(11).
"""

from __future__ import annotations

import argparse
import io
import pathlib
from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "townmap.png"

# Crossed-swords dungeon entrance icons (native 800x600 coordinates matching 00003-过去的城镇1.mp4)
DUNGEON_SWORDS_NODES: list[tuple[int, int]] = [
    (96, 300),   # 格兰之森
    (105, 412),  # 格兰之森山麓
    (50, 134),   # 万年雪山
    (188, 76),   # 诺斯玛尔
    (330, 62),   # 亡者峡谷
    (424, 72),   # 堕落之殿
    (600, 120),  # 陌路者要塞
    (706, 98),   # 天帷巨兽
    (710, 264),  # 天空之城
    (656, 358),  # 洛兰
    (718, 434),  # 诺伊佩拉
    (654, 480),  # 暗黑城
    (318, 490),  # 异次元裂缝
    (404, 212),  # 月光酒馆
]

# Open-zone NPC head icon frame indices in `minimap_npcicon.img`
# Indexed 1:1 by `Script_70.pvf` `npc/npc.lst` ID:
#   2=赛丽亚(Seria), 36=奥兰(Oran), 4=辛达(Sinda), 7=G.S.D,
#   20=火罐(Danjin1), 3=卡妮娜(Kanna), 6=风振(Poongjin), 12=莎兰(Sharan)
NPC_ICON_INDICES: list[tuple[str, int]] = [
    ("seria", 2),
    ("oran", 36),
    ("sinda", 4),
    ("gsd", 7),
    ("firepot", 20),
    ("kanna", 3),
    ("fengzhen", 6),
    ("sharan", 12),
]


def locate_npk(client: pathlib.Path, candidates: list[str]) -> pathlib.Path:
    for subdir in ("ImagePacks2_70", "ImagePacks2"):
        for name in candidates:
            candidate = client / subdir / name
            if candidate.exists():
                return candidate
    raise SystemExit(f"missing client NPK under {client}: {candidates}")


def open_img(npk_path: pathlib.Path, img_path: str):
    with open(npk_path, "rb") as f:
        npk = NPK.open(f)
        npk.load_all()
        target = next((e for e in npk.files if e.name == img_path), None)
        if target is None:
            raise SystemExit(f"missing {img_path} in {npk_path}")
        return IMGFactory.open(io.BytesIO(target.data))


def additive_to_alpha(im: Image.Image) -> Image.Image:
    """Convert DNF additive-on-black glow/ring sprite to transparent RGBA."""
    rgba = im.convert("RGBA")
    px = rgba.load()
    w, h = rgba.size
    for y in range(h):
        for x in range(w):
            r, g, b, _a = px[x, y]
            lum = max(r, g, b)
            if lum < 12:
                px[x, y] = (0, 0, 0, 0)
            else:
                # Normalize color to full brightness and store luminance in alpha
                scale = 255.0 / lum
                px[x, y] = (
                    min(255, int(r * scale)),
                    min(255, int(g * scale)),
                    min(255, int(b * scale)),
                    lum,
                )
    return rgba


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Bake native client .NPK 60/70 Arad Continent Town Map atlas."
    )
    parser.add_argument(
        "--client",
        type=pathlib.Path,
        default=DEFAULT_CLIENT,
        help="Path to the DNF client directory containing ImagePacks2_70/ and ImagePacks2/",
    )
    args = parser.parse_args()
    client = args.client

    interface2_npk = locate_npk(
        client, ["sprite_interface2(ex).NPK", "sprite_interface2.NPK"]
    )
    chrome_npk = locate_npk(
        client,
        [
            "sprite_interface2_minimap_town(简体补丁).NPK",
            "sprite_interface2_minimap_town.NPK",
        ],
    )
    npcicon_npk = locate_npk(client, ["sprite_interface2_minimap_town.NPK"])

    # 1. Native parchment background (800x600)
    bg_img = open_img(interface2_npk, "sprite/interface2/worldmap_background.img")
    map_canvas = bg_img.build(bg_img.images[0]).convert("RGBA")

    # 2. Native Simplified Chinese Arad continent & road layers (19 frames)
    arad_img = open_img(interface2_npk, "sprite/interface2/arad_worldmap.img")
    for im in arad_img.images:
        layer = arad_img.build(im).convert("RGBA")
        if 0 <= im.x < 800 and 0 <= im.y < 600:
            map_canvas.alpha_composite(layer, (im.x, im.y))

    # 3. Native Town Map chrome & marker frames
    chrome_img = open_img(
        chrome_npk, "sprite/interface2/minimap/town/minimap_minimap_town.img"
    )
    chrome_frame = chrome_img.build(chrome_img.images[0]).convert("RGBA")
    swords_icon = chrome_img.build(chrome_img.images[1]).convert("RGBA")
    player_pin = chrome_img.build(chrome_img.images[3]).convert("RGBA")
    player_glow = additive_to_alpha(chrome_img.build(chrome_img.images[5]))
    player_ring = additive_to_alpha(chrome_img.build(chrome_img.images[6]))

    # Composite crossed-swords icons onto dungeon entrance landmarks
    for sx, sy in DUNGEON_SWORDS_NODES:
        map_canvas.alpha_composite(
            swords_icon, (sx - swords_icon.width // 2, sy - swords_icon.height // 2)
        )

    # Composite native top & bottom chrome frame
    map_canvas.alpha_composite(chrome_frame, (0, 0))

    # 4. Pack 800x600 map + 800x60 native marker & NPC icon strip into 800x660 atlas
    atlas = Image.new("RGBA", (800, 660), (0, 0, 0, 0))
    atlas.alpha_composite(map_canvas, (0, 0))
    atlas.alpha_composite(player_pin, (0, 600))
    atlas.alpha_composite(player_glow, (16, 600))
    atlas.alpha_composite(player_ring, (48, 600))

    npc_img = open_img(
        npcicon_npk, "sprite/interface2/minimap/town/minimap_npcicon.img"
    )
    for idx, (_name, frame_idx) in enumerate(NPC_ICON_INDICES):
        icon = npc_img.build(npc_img.images[frame_idx]).convert("RGBA")
        atlas.alpha_composite(icon, (100 + idx * 20, 600))

    OUT.parent.mkdir(parents=True, exist_ok=True)
    atlas.save(OUT)
    print(
        f"baked {OUT} ({atlas.width}x{atlas.height}) from "
        f"{interface2_npk.name} + {chrome_npk.name} + {npcicon_npk.name}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
