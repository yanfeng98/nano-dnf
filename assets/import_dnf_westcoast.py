#!/usr/bin/env python3
"""Bake native client .NPK West Coast scene & localized Chinese signpost into `assets/westcoast.png`.

Matches `Script_70.pvf :: map/hendonmyre/(r)westcoast.map` & `(r)westcoast_magic.map`
using seamless Hendon Myre / West Coast tiles (`far00`, `mid00`, `hmtile`, `basilica`)
and localizes `signs.img` frame 2 planks from Korean to Chinese.
"""

from __future__ import annotations

import io
import pathlib
import sys
from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "assets"))
from import_dnf_hendonmyre import build_localized_signpost  # noqa: E402

CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "westcoast.png"

ATLAS_W = 1900
ATLAS_H = 1600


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
        pil = img.build(img.images[clamped]).convert("RGBA")
        bbox = pil.getbbox()
        return pil.crop(bbox) if bbox else pil


def main() -> int:
    sheet = Image.new("RGBA", (ATLAS_W, ATLAS_H), (0, 0, 0, 0))

    cutscene = extract_frame("sprite_map_cutscene.NPK", "sprite/map/cutscene/westcoast.img", 0)
    far = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/hmfar01.img", 0)
    mid = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/hmmid01.img", 0)
    basilica = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/basilica.img", 0)
    mage_guild = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/hmobj01.img", 22)
    harbor_far = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/westfar00.img", 0)
    harbor_mid = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/westmid00.img", 0)
    harbor_ship = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/westnearship.img", 0)
    tile_coast = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/westtile00.img", 0)
    wall = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/hmwall.img", 0)
    raw_sign = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/signs.img", 2)
    sign = build_localized_signpost(
        raw_sign,
        CLIENT,
        planks=[
            ("赫顿玛尔市区", "left_left", (245, 232, 188, 255), None),
            ("魔导师公会", "left_up", (222, 238, 255, 255), None),
            ("亡者峡谷", "right_green", (206, 240, 178, 255), None),
        ],
        start_y=28,
        plank_h=24,
        gap_y=4,
    )

    items = [
        ("WC_CUTSCENE", cutscene, 0, 0),
        ("WC_FAR", far, 800, 0),
        ("WC_SIGN", sign, 1450, 0),
        ("WC_MID", mid, 800, 340),
        ("WC_BASILICA", basilica, 0, 600),
        ("WC_WALL", wall, 680, 600),
        ("WC_TILE_COAST", tile_coast, 920, 600),
        ("WC_MAGE_GUILD", mage_guild, 1450, 600),
        ("WC_HARBOR_FAR", harbor_far, 0, 1020),
        ("WC_HARBOR_MID", harbor_mid, 900, 1020),
        ("WC_HARBOR_SHIP", harbor_ship, 900, 1220),
    ]
    for label, pic, x, y in items:
        sheet.alpha_composite(pic, (x, y))
        print(f"const {label}: [u32; 4] = [{x}, {y}, {pic.width}, {pic.height}];")

    OUT.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(OUT)
    print(f"baked {OUT} ({sheet.width}x{sheet.height})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
