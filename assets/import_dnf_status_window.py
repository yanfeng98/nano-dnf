#!/usr/bin/env python3
"""Bake native client .NPK character status window (`sprite/interface/statuswindow.img`).

Output: `assets/status-window.png` (291x380)
Preserves the authentic 60/70 olive-stone frame, dark inset slots, and all attribute/element
icons from `statuswindow.img` f0 while cleanly clearing the baked Korean label strips so the
Rust renderer can draw localized Simplified Chinese labels and live values on top.
"""

from __future__ import annotations

import io
import pathlib
from PIL import Image, ImageDraw
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "status-window.png"


def main() -> int:
    npk_path = CLIENT / "ImagePacks2_70" / "sprite_interface.NPK"
    if not npk_path.exists():
        npk_path = CLIENT / "ImagePacks2" / "sprite_interface.NPK"

    with open(npk_path, "rb") as f:
        npk = NPK.open(f)
        npk.load_all()
        target = next(
            (e for e in npk.files if e.name.lower() == "sprite/interface/statuswindow.img"),
            None,
        )
        if target is None:
            raise SystemExit(f"missing sprite/interface/statuswindow.img in {npk_path}")
        img = IMGFactory.open(io.BytesIO(target.data))
        base = img.build(img.images[0]).convert("RGBA")

    # Cleanly mask only the Korean text strips using the sampled native dark-inset fill color
    # while keeping every native icon (HP, MP, STR, VIT, INT, SPR, PATK, PDEF, MATK, MDEF,
    # Fire, Water, Light, Dark) and every bevel border untouched.
    draw = ImageDraw.Draw(base)
    dark_row = (18, 17, 15, 255)
    # Top 4 profile rows (right of portrait box: x=81..272)
    for y0, y1 in ((22, 37), (43, 58), (64, 79), (85, 102)):
        draw.rectangle([81, y0, 272, y1], fill=dark_row)
    # 3 primary stat rows (HP/MP, STR/VIT, INT/SPR): mask text right of 16x16 icon
    for y0, y1 in ((123, 140), (150, 167), (177, 194)):
        draw.rectangle([38, y0, 140, y1], fill=dark_row)
        draw.rectangle([168, y0, 272, y1], fill=dark_row)
    # 2 combat stat rows (PATK/PDEF, MATK/MDEF)
    for y0, y1 in ((211, 228), (237, 254)):
        draw.rectangle([38, y0, 140, y1], fill=dark_row)
        draw.rectangle([168, y0, 272, y1], fill=dark_row)
    # Resistance tab header text ("속성저항력")
    draw.rectangle([22, 269, 92, 285], fill=(66, 63, 52, 255))
    # 2 elemental resistance rows (Fire/Water, Light/Dark)
    for y0, y1 in ((293, 310), (320, 337)):
        draw.rectangle([38, y0, 140, y1], fill=dark_row)
        draw.rectangle([168, y0, 272, y1], fill=dark_row)

    OUT.parent.mkdir(parents=True, exist_ok=True)
    base.save(OUT)
    print(f"baked {OUT} ({base.width}x{base.height})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
