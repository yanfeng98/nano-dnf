#!/usr/bin/env python3
"""Bake native client .NPK West Coast scene & flying-eagle transition cutscene into `assets/westcoast.png`.

All pieces are extracted 100% natively from local DNF client `.NPK` archives
(`/mnt/c/dnf/地下城与勇士/ImagePacks2_70` / `ImagePacks2`, no video fallback required):

Sources:
  - `sprite_map_cutscene.NPK :: sprite/map/cutscene/westcoast.img` (800x600 flying-eagle cutscene)
  - `sprite_map_hendonmyre.NPK`:
      * `sprite/map/hendonmyre/westfar00.img`  (891x350 far sky/sea panorama)
      * `sprite/map/hendonmyre/westmid00.img`  (564x192 midground coastal skyline)
      * `sprite/map/hendonmyre/basilica.img`   (673x407 white Mage Guild temple / Sharan's basilica)
      * `sprite/map/hendonmyre/westmobj00.img` (443x230 West Coast harbor building/arch)
      * `sprite/map/hendonmyre/westtile00.img` (224x386 West Coast stone plaza tile 0)
      * `sprite/map/hendonmyre/westtile01.img` (224x403 West Coast stone plaza tile 1)
      * `sprite/map/hendonmyre/signs.img` f2   (141x206 West Coast directional signpost)

Output: `assets/westcoast.png` (1691x1007), fixed deterministic rects:
  - WC_CUTSCENE: [0, 0, 800, 600]
  - WC_FAR:      [800, 0, 891, 350]
  - WC_MID:      [800, 350, 564, 192]
  - WC_SIGN:     [1364, 350, 141, 206]
  - WC_BASILICA: [0, 600, 673, 407]
  - WC_MOBJ:     [673, 600, 443, 230]
  - WC_TILE0:    [1116, 600, 224, 386]
  - WC_TILE1:    [1340, 600, 224, 403]
"""

from __future__ import annotations

import io
import pathlib
from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "westcoast.png"

ATLAS_W = 1691
ATLAS_H = 1007


def locate_npk(filename: str) -> pathlib.Path:
    for subdir in ("ImagePacks2_70", "ImagePacks2"):
        candidate = CLIENT / subdir / filename
        if candidate.exists():
            return candidate
    raise SystemExit(f"missing {filename} in {CLIENT}/ImagePacks2_70 or ImagePacks2")


def extract_frame(pack: str, entry_name: str, frame_idx: int = 0) -> Image.Image:
    npk_path = locate_npk(pack)
    with open(npk_path, "rb") as f:
        npk = NPK.open(f)
        npk.load_all()
        target = next((e for e in npk.files if e.name == entry_name), None)
        if target is None:
            raise SystemExit(f"missing {entry_name} in {npk_path}")
        img = IMGFactory.open(io.BytesIO(target.data))
        clamped = min(frame_idx, len(img.images) - 1)
        return img.build(img.images[clamped]).convert("RGBA")


def main() -> int:
    placements: list[tuple[str, str, str, int, int, int]] = [
        ("WC_CUTSCENE", "sprite_map_cutscene.NPK", "sprite/map/cutscene/westcoast.img", 0, 0, 0),
        ("WC_FAR", "sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/westfar00.img", 0, 800, 0),
        ("WC_MID", "sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/westmid00.img", 0, 800, 350),
        ("WC_SIGN", "sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/signs.img", 2, 1364, 350),
        ("WC_BASILICA", "sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/basilica.img", 0, 0, 600),
        ("WC_MOBJ", "sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/westmobj00.img", 0, 673, 600),
        ("WC_TILE0", "sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/westtile00.img", 0, 1116, 600),
        ("WC_TILE1", "sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/westtile01.img", 0, 1340, 600),
    ]

    sheet = Image.new("RGBA", (ATLAS_W, ATLAS_H), (0, 0, 0, 0))
    for label, pack, entry, fidx, x, y in placements:
        pic = extract_frame(pack, entry, fidx)
        sheet.alpha_composite(pic, (x, y))
        print(f"const {label}: [u32; 4] = [{x}, {y}, {pic.width}, {pic.height}];")

    OUT.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(OUT)
    print(f"baked {OUT} ({sheet.width}x{sheet.height})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
