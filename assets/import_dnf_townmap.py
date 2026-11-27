#!/usr/bin/env python3
"""Bake native client .NPK town map (`sprite_interface2_minimap_town.NPK`) into `assets/townmap.png`."""

from __future__ import annotations

import io
import pathlib
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "townmap.png"


def main() -> int:
    npk_path = CLIENT / "ImagePacks2_70" / "sprite_interface2_minimap_town.NPK"
    if not npk_path.exists():
        npk_path = CLIENT / "ImagePacks2" / "sprite_interface2_minimap_town.NPK"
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
        pic = img.build(img.images[0]).convert("RGBA")
        OUT.parent.mkdir(parents=True, exist_ok=True)
        pic.save(OUT)
        print(f"baked {OUT} ({pic.width}x{pic.height})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
