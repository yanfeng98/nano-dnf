#!/usr/bin/env python3
"""Bake native client .NPK Town Map (`assets/townmap.png`, 800x600).

Composites:
1. Classic 60/70 Arad parchment continent map (`assets/worldmap-arad.png`, top 800x600),
   with the residual right-edge character fragment cleanly patched from neighboring parchment.
2. Native client Town Map chrome (`sprite_interface2_minimap_town(简体补丁).NPK` or
   `sprite_interface2_minimap_town.NPK` :: `sprite/interface2/minimap/town/minimap_minimap_town.img`
   frame 0, 800x600 top bar + legend icons + bottom dark wood border).
"""

from __future__ import annotations

import io
import pathlib
import numpy as np
from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
WORLDMAP = ROOT / "assets" / "worldmap-arad.png"
OUT = ROOT / "assets" / "townmap.png"


def locate_townmap_npk() -> pathlib.Path:
    for subdir in ("ImagePacks2_70", "ImagePacks2"):
        for name in (
            "sprite_interface2_minimap_town(简体补丁).NPK",
            "sprite_interface2_minimap_town.NPK",
        ):
            candidate = CLIENT / subdir / name
            if candidate.exists():
                return candidate
    raise SystemExit("missing sprite_interface2_minimap_town.NPK in client")


def clean_parchment_bg() -> Image.Image:
    wm = Image.open(WORLDMAP).crop((0, 0, 800, 600)).convert("RGBA")
    arr = np.array(wm, dtype=np.float32)

    # Patch the small residual right-edge text fragment (x=720..768, y=420..465)
    # by smoothly interpolating vertically between clean parchment above & below.
    x0, x1, y0, y1 = 720, 768, 420, 466
    top_ref = arr[y0 - 6 : y0, x0:x1, :3].mean(axis=0)
    bot_ref = arr[y1 : y1 + 6, x0:x1, :3].mean(axis=0)
    for y in range(y0, y1):
        t = (y - y0) / float(y1 - y0)
        arr[y, x0:x1, :3] = (1.0 - t) * top_ref + t * bot_ref

    # Slightly darken parchment (0.84x) so Town Map zone badges & golden road connectors pop
    arr[:, :, :3] *= 0.84
    return Image.fromarray(np.clip(arr, 0, 255).astype(np.uint8), mode="RGBA")


def main() -> int:
    npk_path = locate_townmap_npk()
    with open(npk_path, "rb") as f:
        npk = NPK.open(f)
        npk.load_all()
        target = next(
            (e for e in npk.files if e.name == "sprite/interface2/minimap/town/minimap_minimap_town.img"),
            None,
        )
        if target is None:
            raise SystemExit(f"missing minimap_minimap_town.img in {npk_path}")
        img = IMGFactory.open(io.BytesIO(target.data))
        chrome = img.build(img.images[0]).convert("RGBA")

    bg = clean_parchment_bg()
    bg.alpha_composite(chrome, (0, 0))
    OUT.parent.mkdir(parents=True, exist_ok=True)
    bg.save(OUT)
    print(f"baked {OUT} ({bg.width}x{bg.height}) using {npk_path.name}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
