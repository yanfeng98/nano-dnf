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

ATLAS_W = 2400
ATLAS_H = 2600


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

    raw_sign_west = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/signs.img", 5)
    sign_west = build_localized_signpost(
        raw_sign_west,
        CLIENT,
        planks=[
            ("魔导师公会", "left_up", (222, 238, 255, 255), None),
            ("天空之城", "right_right", (245, 232, 188, 255), None),
            ("赫顿玛尔", "left_left", (206, 240, 178, 255), None),
        ],
        start_y=28,
        plank_h=24,
        gap_y=4,
    )
    hm_cutscene = extract_frame("sprite_map_cutscene.NPK", "sprite/map/cutscene/hendonmyre.img", 0)
    hm_plaza = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/hmplaza.img", 0)
    hm_plaza_floor_l = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/hmplazawall01.img", 0)
    hm_plaza_floor_r = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/hmplazawall02.img", 0)
    hm_plaza_pedestal = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/hmplazatest.img", 0)
    hm_pub = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/pub1.img", 0)
    hm_pub_portals = [
        extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/pub.img", i)
        for i in range(4)
    ]
    wc_title = extract_frame("sprite_map_title(简体补丁).NPK", "sprite/map/title/westcoast.img", 0)
    hm_title = extract_frame("sprite_map_title(简体补丁).NPK", "sprite/map/title/hendonmyre.img", 0)
    hm_green_pillar = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/hmpoll.img", 1)
    hm_red_pillar_l = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/hmpoll.img", 2)
    wc_goldencart = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/goldencart.img", 0)
    wc_horsemane = [
        extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/horsemane.img", i)
        for i in range(4)
    ]
    wc_open_arch_banner = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/hendonpath.img", 2)
    wc_street_lamp = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/hmstreetlamp.img", 0)
    wc_tree01 = extract_frame("sprite_map_hendonmyre.NPK", "sprite/map/hendonmyre/hmtree01.img", 0)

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
        # New native Hendon Myre east-extension & West Coast fidelity assets
        ("HM_CUTSCENE", hm_cutscene, 0, 1520),
        ("HM_PLAZA", hm_plaza, 810, 1520),
        ("HM_PUB", hm_pub, 1450, 1520),
        ("HM_PUB_PORTAL_0", hm_pub_portals[0], 1790, 1520),
        ("HM_PUB_PORTAL_1", hm_pub_portals[1], 580, 2380),
        ("HM_PUB_PORTAL_2", hm_pub_portals[2], 670, 2380),
        ("HM_PUB_PORTAL_3", hm_pub_portals[3], 760, 2380),
        ("WC_TITLE", wc_title, 0, 2380),
        ("HM_TITLE", hm_title, 280, 2380),
        ("HM_PLAZA_PEDESTAL", hm_plaza_pedestal, 1790, 1580),
        ("HM_GREEN_PILLAR", hm_green_pillar, 1880, 1520),
        ("HM_RED_PILLAR_L", hm_red_pillar_l, 2060, 1520),
        ("HM_PLAZA_FLOOR_L", hm_plaza_floor_l, 810, 1950),
        ("HM_PLAZA_FLOOR_R", hm_plaza_floor_r, 1450, 1950),
        ("WC_GOLDENCART", wc_goldencart, 0, 2140),
        ("WC_HORSEMANE_0", wc_horsemane[0], 330, 2140),
        ("WC_HORSEMANE_1", wc_horsemane[1], 420, 2140),
        ("WC_HORSEMANE_2", wc_horsemane[2], 510, 2140),
        ("WC_HORSEMANE_3", wc_horsemane[3], 600, 2140),
        ("WC_OPEN_ARCH_BANNER", wc_open_arch_banner, 1950, 1820),
        ("WC_STREET_LAMP", wc_street_lamp, 2190, 1820),
        ("WC_TREE01", wc_tree01, 1950, 2080),
        ("WC_SIGN_WEST", sign_west, 2100, 2200),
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
