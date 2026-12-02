#!/usr/bin/env python3
"""Bake native client .NPK character profile window (`sprite_interface2_profile.NPK`).

Output: `assets/profile-window.png` (1064x356)
Atlas layout:
  - (0,   0, 266, 337): `profile_cn.img` f0  — 角色 tab interior (temple stage + stat/info frames)
  - (266, 0, 266, 297): `profile.img`    f5  — 装扮/宠物 tab interior
  - (532, 0, 266, 297): `profile.img`    f16 — 好感度 tab interior
  - (798, 0, 266, 297): `profile.img`    f19 — 竞技大赛 tab interior
  - (i*15, 340, 15, 15) for i in 0..16: `profile_icon.img` f0..f15 — 16 native stat icons
"""

from __future__ import annotations

import argparse
import io
import pathlib
from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "profile-window.png"


def composite_dark_panel(im: Image.Image) -> Image.Image:
    """Composite semi-transparent client UI interior over DNF's native dark slate backing."""
    bg = Image.new("RGBA", im.size, (18, 20, 25, 255))
    return Image.alpha_composite(bg, im.convert("RGBA"))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--client",
        type=pathlib.Path,
        default=DEFAULT_CLIENT,
        help="Path to local DNF client root directory",
    )
    args = parser.parse_args()

    npk_path = args.client / "ImagePacks2_70" / "sprite_interface2_profile.NPK"
    if not npk_path.exists():
        npk_path = args.client / "ImagePacks2" / "sprite_interface2_profile.NPK"

    with open(npk_path, "rb") as f:
        npk = NPK.open(f)
        npk.load_all()
        by_name = {e.name.lower(): e.data for e in npk.files}

    cn_data = by_name.get("sprite/interface2/profile/profile_cn.img")
    main_data = by_name.get("sprite/interface2/profile/profile.img")
    icon_data = by_name.get("sprite/interface2/profile/profile_icon.img")
    if not (cn_data and main_data and icon_data):
        raise SystemExit(f"missing expected profile imgs in {npk_path}")

    cn_img = IMGFactory.open(io.BytesIO(cn_data))
    main_img = IMGFactory.open(io.BytesIO(main_data))
    icon_img = IMGFactory.open(io.BytesIO(icon_data))

    atlas = Image.new("RGBA", (266 * 4, 356), (0, 0, 0, 0))

    # Tab 0: 角色 (266x337)
    tab0 = composite_dark_panel(cn_img.build(cn_img.images[0]))
    atlas.paste(tab0, (0, 0))

    # Tabs 1..3: 装扮/宠物 (f5), 好感度 (f16), 竞技大赛 (f19)
    for col, frame_idx in enumerate((5, 16, 19), start=1):
        tab = composite_dark_panel(main_img.build(main_img.images[frame_idx]))
        atlas.paste(tab, (col * 266, 0))

    # 16 native 15x15 stat icons (HP, MP, STR, INT, VIT, SPR, PATK, MATK, PDEF, MDEF,
    # PCRIT, MCRIT, ASPD, CSPD, MSPD, EXORCISM)
    for idx in range(16):
        icon = icon_img.build(icon_img.images[idx]).convert("RGBA")
        atlas.paste(icon, (idx * 15, 340), icon)

    OUT.parent.mkdir(parents=True, exist_ok=True)
    atlas.save(OUT)
    print(f"baked {OUT} ({atlas.width}x{atlas.height})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
