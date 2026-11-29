#!/usr/bin/env python3
"""Bake native client .NPK post-clear campfire sprite sheet (`sprite/map/campfire.img`).

Output: `assets/campfire.png`
Layout: 17 columns x 1 row of 128x208 cells:
  - cols 0..15: animated flame frames (`campfire.img` f0..f15), aligned by native (x, y)
  - col 16:     firewood pile base (`campfire.img` f16), aligned by native (x, y)
"""

from __future__ import annotations

import io
import pathlib
from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "campfire.png"

CELL_W = 128
CELL_H = 208
FRAMES = 17


def main() -> int:
    npk_path = CLIENT / "ImagePacks2_70" / "sprite_map.NPK"
    if not npk_path.exists():
        npk_path = CLIENT / "ImagePacks2" / "sprite_map.NPK"

    with open(npk_path, "rb") as f:
        npk = NPK.open(f)
        npk.load_all()
        target = next((e for e in npk.files if e.name.lower() == "sprite/map/campfire.img"), None)
        if target is None:
            raise SystemExit(f"missing sprite/map/campfire.img in {npk_path}")
        img = IMGFactory.open(io.BytesIO(target.data))

        sheet = Image.new("RGBA", (CELL_W * FRAMES, CELL_H), (0, 0, 0, 0))
        # Center the 118x200 native coordinate space horizontally inside 128x208
        ox_pad = 5
        oy_pad = 4
        for idx in range(min(FRAMES, len(img.images))):
            sp = img.images[idx]
            pil = img.build(sp).convert("RGBA")
            x = idx * CELL_W + ox_pad + int(getattr(sp, "x", 0))
            y = oy_pad + int(getattr(sp, "y", 0))
            sheet.alpha_composite(pil, (x, y))

    OUT.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(OUT)
    print(f"baked {OUT} ({sheet.width}x{sheet.height})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
