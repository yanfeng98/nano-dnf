#!/usr/bin/env python3
"""Bake the Gran Floris Entrance (格兰之森入口 / D_Hendon.map) atlas from DNF 70-era client NPKs.

Extracts:
- `sprite_map_hendonmyre.NPK`: `bridge.img` (frames 0..3), `brwall01.img` (frames 0..1)
- `sprite_map_shonan.NPK`: `woowagon.img` (frames 0..10, horse eating hay & blue-canopy carriage)
- `sprite_map_npc.NPK`: `npc_woo.img` (外交使节 诺羽, 8 normalized idle frames)

Usage:
    python3 assets/import_dnf_granfloris_entrance.py
"""

from __future__ import annotations

import argparse
import io
import json
import pathlib
import sys

from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from import_dnf_scene import shelf_pack  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "granfloris_entrance.png"
META = ROOT / "assets" / "dnf_src" / "granfloris_entrance.json"


def load_npk_entries(client: pathlib.Path, npk_name: str) -> dict[str, bytes]:
    for folder in ("ImagePacks2_70", "ImagePacks2"):
        npk_path = client / folder / npk_name
        if npk_path.exists():
            with open(npk_path, "rb") as f:
                npk = NPK.open(f)
                npk.load_all()
                return {e.name.replace("\\", "/").split("/")[-1]: e.data for e in npk.files}
    raise SystemExit(f"{npk_name} not found under {client}")


def decode_frame(entries: dict[str, bytes], filename: str, frame_index: int) -> tuple[Image.Image, int, int]:
    if filename not in entries:
        raise SystemExit(f"{filename} not found")
    img = IMGFactory.open(io.BytesIO(entries[filename]))
    fr = img.images[frame_index]
    pil = img.build(fr).convert("RGBA")
    return pil, int(getattr(fr, "x", 0)), int(getattr(fr, "y", 0))


def bake_granfloris_entrance(client: pathlib.Path) -> None:
    hm_entries = load_npk_entries(client, "sprite_map_hendonmyre.NPK")
    shonan_entries = load_npk_entries(client, "sprite_map_shonan.NPK")
    npc_entries = load_npk_entries(client, "sprite_map_npc.NPK")

    art: list[tuple[str, Image.Image]] = []

    for i in range(4):
        im, _, _ = decode_frame(hm_entries, "bridge.img", i)
        art.append((f"bridge_{i}", im))

    for i in range(2):
        im, _, _ = decode_frame(hm_entries, "brwall01.img", i)
        art.append((f"brwall_{i}", im))

    for i in range(11):
        im, _, _ = decode_frame(shonan_entries, "woowagon.img", i)
        art.append((f"woowagon_{i}", im))

    # Normalize npc_woo frames onto a common 48x127 canvas using native (x, y) offsets so feet never jitter.
    woo_indices = (0, 3, 6, 8, 12, 16, 22, 26)
    for out_idx, src_idx in enumerate(woo_indices):
        im, fx, fy = decode_frame(npc_entries, "npc_woo.img", src_idx)
        canvas = Image.new("RGBA", (48, 127), (0, 0, 0, 0))
        ox = max(0, min(48 - im.width, fx))
        oy = max(0, min(127 - im.height, fy - 2))
        canvas.alpha_composite(im, (ox, oy))
        art.append((f"woo_{out_idx}", canvas))

    width = 1024
    spots, height = shelf_pack([(im.width, im.height) for _, im in art], width)
    sheet = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    rects = {}
    for (name, im), (x, y, w, h) in zip(art, spots):
        sheet.alpha_composite(im, (x, y))
        rects[name] = {"x": x, "y": y, "w": w, "h": h}

    sheet.save(OUT)
    META.parent.mkdir(parents=True, exist_ok=True)
    META.write_text(
        json.dumps({"sheet": {"w": sheet.width, "h": sheet.height}, "rects": rects}, ensure_ascii=False, indent=2),
        encoding="utf-8",
    )
    print(f"granfloris_entrance: {len(art)} pieces -> {OUT} ({sheet.width}x{sheet.height})")
    for name, r in rects.items():
        print(f"  {name:14s}: [{r['x']:4d}, {r['y']:4d}, {r['w']:4d}, {r['h']:4d}]")


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--client", type=pathlib.Path, default=DEFAULT_CLIENT)
    args = ap.parse_args()
    bake_granfloris_entrance(args.client)


if __name__ == "__main__":
    main()
