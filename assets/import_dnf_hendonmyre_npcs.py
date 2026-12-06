#!/usr/bin/env python3
"""Bake classic Hendon Myre & West Coast NPC idle animations from native DNF .NPK.

Extracts verified idle frames from `ImagePacks2_70/sprite_map_npc.NPK` matching
`Script_70.pvf` (`hendon_auction.map`, `(f)hendon.map`, `hendon_city.map`,
`hendon_ura.map`, `hendon_pub.map`, `(f)westcoast.map`, `(f)westcoast_magic.map`)
into `assets/hendonmyre-npcs.png` + `assets/dnf_src/hendonmyre-npcs.json`.

Usage:
    python3 assets/import_dnf_hendonmyre_npcs.py
    python3 assets/import_dnf_hendonmyre_npcs.py --client /mnt/c/dnf/地下城与勇士
"""

from __future__ import annotations

import argparse
import json
import pathlib
import sys

from PIL import Image

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from import_dnf_scene import shelf_pack  # noqa: E402
from import_dnf_ui import decode_run  # noqa: E402


def npc_cell(frames):
    """Place each frame at its native `.img` canvas coordinate `(fx - min_x, fy - min_y)`.

    DNF `.img` frame `(x, y)` is top-left in shared canvas space (increasing right & down),
    so using positive `(fx - min_x, fy - min_y)` keeps pedestals/feet rock-steady across frames.
    """
    min_x = min(fx for _, fx, _ in frames)
    min_y = min(fy for _, _, fy in frames)
    max_x = max(fx + p.width for p, fx, _ in frames)
    max_y = max(fy + p.height for p, _, fy in frames)
    width = max_x - min_x
    height = max_y - min_y
    run = []
    for picture, fx, fy in frames:
        art = Image.new("RGBA", (width, height), (0, 0, 0, 0))
        art.alpha_composite(picture, (fx - min_x, fy - min_y))
        run.append(art)
    spot = None
    for art in run:
        box = art.getbbox()
        if box is None:
            continue
        spot = box if spot is None else (
            min(spot[0], box[0]), min(spot[1], box[1]),
            max(spot[2], box[2]), max(spot[3], box[3]),
        )
    ink = [0, 0, 0, 0] if spot is None else [
        spot[0], spot[1], spot[2] - spot[0], spot[3] - spot[1],
    ]
    return run, (width, height), (-min_x, -min_y), ink

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
NPC_PACK = "sprite_map_npc.NPK"
OUT = ROOT / "assets" / "hendonmyre-npcs.png"
META = ROOT / "assets" / "dnf_src" / "hendonmyre-npcs.json"

# (id, npk_entry, first_frame, max_frames, note)
HENDONMYRE_NPCS = [
    ("shylock", "sprite/map/npc/npc_gbn.img", 0, 6, "后街：夏洛克 (id=9)"),
    ("birken", "sprite/map/npc/npc_bk.img", 0, 4, "赫顿玛尔：博肯 (id=18)"),
    ("shusia", "sprite/map/npc/npc_su.img", 0, 6, "月光酒馆：索西雅 (id=5)"),
    ("norton", "sprite/map/npc/npc_rt.img", 0, 4, "赫顿玛尔市区：诺顿 (id=13)"),
    ("kiri", "sprite/map/npc/npc_kr.img", 0, 4, "赫顿玛尔市区：凯丽 (id=17)"),
    ("grandis", "sprite/map/npc/npc_gd.img", 0, 4, "赫顿玛尔：歌兰蒂斯 (id=45)"),
    ("albert", "sprite/map/npc/npc_al.img", 0, 4, "赫顿玛尔：阿尔伯特 (id=27)"),
    ("lorian", "sprite/map/npc/npc_lo.img", 0, 6, "西海岸：罗莉安 (id=10)"),
    ("kagon", "sprite/map/npc/npc_kg.img", 0, 4, "西海岸：卡坤 (id=11)"),
    ("roger", "sprite/map/npc/npc_rg.img", 0, 4, "西海岸：罗杰 (id=29)"),
    ("daphne", "sprite/map/npc/npc_dp.img", 0, 4, "西海岸：达芙妮 (id=30)"),
    ("woodpot", "sprite/map/npc/npc_dj2.img", 0, 4, "西海岸主街：木罐 (id=21)"),
    ("iris", "sprite/map/npc/npc_ir.img", 0, 5, "魔导师公会：艾丽丝 (id=28)"),
    ("waterpot", "sprite/map/npc/npc_dj3.img", 0, 4, "魔导师公会：水罐 (id=38)"),
    ("robato", "sprite/map/npc/npc_lobato.img", 0, 6, "赫顿玛尔市区：洛巴赫 (id=149)"),
    ("aisha", "sprite/map/npc/chobung.img", 0, 6, "赫顿玛尔中心街热血斗兽场：爱莎"),
    ("bead", "sprite/map/npc/bead.img", 0, 5, "赫顿玛尔中心街热血斗兽场：预言水晶球 (id=204)"),
]


def bake_hendonmyre_npcs(client: pathlib.Path) -> None:
    art: list[tuple[str, Image.Image]] = []
    meta: dict[str, dict] = {}
    for name, entry, first, count, note in HENDONMYRE_NPCS:
        frames = decode_run(client, NPC_PACK, entry, first, count)
        if not frames:
            raise SystemExit(f"No frames decoded for {name} ({entry})")
        run, size, anchor, ink = npc_cell(frames)
        for idx, picture in enumerate(run):
            art.append((f"{name}{idx}", picture))
        meta[name] = {
            "pack": NPC_PACK,
            "entry": entry,
            "first": first,
            "frames": len(run),
            "cell": list(size),
            "anchor": list(anchor),
            "ink": ink,
            "note": note,
        }

    width = 1024
    spots, height = shelf_pack([(p.width, p.height) for _, p in art], width)
    sheet = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    rects: dict[str, dict[str, int]] = {}
    for (frame_key, picture), (x, y, w, h) in zip(art, spots):
        sheet.alpha_composite(picture, (x, y))
        rects[frame_key] = {"x": x, "y": y, "w": w, "h": h}

    for name, block in meta.items():
        block["rects"] = [rects[f"{name}{i}"] for i in range(block["frames"])]

    sheet.save(OUT)
    META.parent.mkdir(parents=True, exist_ok=True)
    META.write_text(
        json.dumps(
            {"sheet": {"w": sheet.width, "h": sheet.height}, "runs": meta},
            ensure_ascii=False,
            indent=2,
        ),
        encoding="utf-8",
    )
    print(f"hendonmyre-npcs: {len(art)} frames ({len(meta)} NPCs) -> {OUT} ({sheet.width}x{sheet.height})")
    for name, block in meta.items():
        rlist = ", ".join(f"[{r['x']}, {r['y']}, {r['w']}, {r['h']}]" for r in block["rects"])
        print(f"  {name:10s} ({block['frames']}f): {rlist}")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--client", type=pathlib.Path, default=DEFAULT_CLIENT)
    args = ap.parse_args()
    bake_hendonmyre_npcs(args.client)


if __name__ == "__main__":
    main()
