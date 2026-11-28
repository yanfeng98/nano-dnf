#!/usr/bin/env python3
"""Bake native client .NPK NPC sprites for Delilah (德利拉) and Sharan (莎兰).

Output: `assets/sunderland-npcs.png`
Layout: 4 columns x 2 rows of 96x128 cells (bottom-center anchored):
  - row 0: Delilah (`sprite/map/npc/delilah.img`, 4 frames)
  - row 1: Sharan  (`sprite/map/npc/npc_sr.img`, 4 frames, canonical blue/purple mage robe)
"""

from __future__ import annotations

import io
import pathlib
from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK
from pydnfex.util import image as image_util

ROOT = pathlib.Path(__file__).resolve().parent.parent
CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "sunderland-npcs.png"

CELL_W = 96
CELL_H = 128
COLS = 4


def extract_frames(npk_path: pathlib.Path, entry_name: str, count: int) -> list[Image.Image]:
    with open(npk_path, "rb") as f:
        npk = NPK.open(f)
        npk.load_all()
        target = next((e for e in npk.files if e.name == entry_name), None)
        if target is None:
            raise SystemExit(f"missing {entry_name} in {npk_path}")
        img = IMGFactory.open(io.BytesIO(target.data))
        frames: list[Image.Image] = []
        n = min(count, len(img.images))
        for i in range(n):
            pil = img.build(img.images[i]).convert("RGBA")
            frames.append(pil)
        while len(frames) < count and frames:
            frames.append(frames[-1])
        return frames


def main() -> int:
    npk_path = CLIENT / "ImagePacks2_70" / "sprite_map_npc.NPK"
    if not npk_path.exists():
        npk_path = CLIENT / "ImagePacks2" / "sprite_map_npc.NPK"

    rows = [
        extract_frames(npk_path, "sprite/map/npc/delilah.img", COLS),
        extract_frames(npk_path, "sprite/map/npc/npc_sr.img", COLS),
    ]
    sheet = Image.new("RGBA", (CELL_W * COLS, CELL_H * len(rows)), (0, 0, 0, 0))
    for r, frames in enumerate(rows):
        for c, im in enumerate(frames):
            bbox = im.getbbox()
            if bbox:
                im = im.crop(bbox)
            scale = min((CELL_W - 8) / max(1, im.width), (CELL_H - 8) / max(1, im.height), 1.0)
            nw = max(1, round(im.width * scale))
            nh = max(1, round(im.height * scale))
            if (nw, nh) != im.size:
                im = im.resize((nw, nh), Image.LANCZOS)
            ox = c * CELL_W + (CELL_W - nw) // 2
            oy = r * CELL_H + CELL_H - nh - 2
            sheet.alpha_composite(im, (ox, oy))
    OUT.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(OUT)
    print(f"baked {OUT} ({sheet.width}x{sheet.height})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
