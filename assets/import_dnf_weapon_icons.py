#!/usr/bin/env python3
"""Bake native client .NPK swordman weapon icons and extend `assets/skills.png` to 17 icons.

Outputs:
  - `assets/weapon-icons.png` (140x28): 5 native 28x28 icons from `sprite_item_weapon_*.NPK`
      * slot 0: `starterBlade`   (生锈的铁剑, katana.img #0)
      * slot 1: `rustyBlade`     (锈蚀短剑,   sswd.img #0)
      * slot 2: `ironGreatsword` (精炼的铁剑, lswd.img #0)
      * slot 3: `guiquanBell`    (归泉之铃,   priest/rosary.img #1)
      * slot 4: `steelKatana`    (精钢太刀,   swordman/katana.img #2)
  - `assets/skills.png` (544x64): preserves existing 14 icons (0..13) and appends native icons
      * slot 14: `backstep`    (sprite_character_common.NPK :: skillicon.img #0)
      * slot 15: `tripleSlash` (sprite_character_swordman_effect.NPK :: skillicon.img #18)
      * slot 16: `kazan`       (sprite_character_swordman_effect.NPK :: skillicon.img #52)
"""

from __future__ import annotations

import io
import pathlib
from PIL import Image, ImageDraw
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")


def locate_npk(filename: str) -> pathlib.Path:
    for subdir in ("ImagePacks2_70", "ImagePacks2"):
        p = CLIENT / subdir / filename
        if p.exists():
            return p
    raise SystemExit(f"missing {filename}")


def extract_frame(pack: str, entry_name: str, frame_idx: int) -> Image.Image:
    npk_path = locate_npk(pack)
    with open(npk_path, "rb") as f:
        npk = NPK.open(f)
        npk.load_all()
        target = next((e for e in npk.files if e.name == entry_name), None)
        if target is None:
            raise SystemExit(f"missing {entry_name} in {npk_path}")
        img = IMGFactory.open(io.BytesIO(target.data))
        return img.build(img.images[frame_idx]).convert("RGBA")


def bake_weapon_icons() -> None:
    specs = [
        ("sprite_item_weapon_swordman.NPK", "sprite/item/weapon/swordman/katana.img", 0),
        ("sprite_item_weapon_swordman.NPK", "sprite/item/weapon/swordman/sswd.img", 0),
        ("sprite_item_weapon_swordman.NPK", "sprite/item/weapon/swordman/lswd.img", 0),
        ("sprite_item_weapon_priest.NPK", "sprite/item/weapon/priest/rosary.img", 1),
        ("sprite_item_weapon_swordman.NPK", "sprite/item/weapon/swordman/katana.img", 2),
    ]
    sheet = Image.new("RGBA", (28 * len(specs), 28), (0, 0, 0, 0))
    for i, (pack, entry, fidx) in enumerate(specs):
        pic = extract_frame(pack, entry, fidx)
        if pic.size != (28, 28):
            pic = pic.resize((28, 28), Image.LANCZOS)
        sheet.alpha_composite(pic, (i * 28, 0))
    out = ROOT / "assets" / "weapon-icons.png"
    sheet.save(out)
    print(f"baked {out} ({sheet.width}x{sheet.height})")


def extend_skills_sheet() -> None:
    skills_path = ROOT / "assets" / "skills.png"
    existing = Image.open(skills_path).convert("RGBA")
    base_slots = min(14, existing.width // 32)
    extra = [
        ("sprite_character_common.NPK", "sprite/character/common/skillicon.img", 0),
        ("sprite_character_swordman_effect.NPK", "sprite/character/swordman/effect/skillicon.img", 18),
        ("sprite_character_swordman_effect.NPK", "sprite/character/swordman/effect/skillicon.img", 52),
    ]
    total_slots = base_slots + len(extra)
    out_sheet = Image.new("RGBA", (32 * total_slots, 64), (0, 0, 0, 0))
    out_sheet.alpha_composite(existing.crop((0, 0, base_slots * 32, min(64, existing.height))), (0, 0))

    for offset, (pack, entry, fidx) in enumerate(extra):
        slot = base_slots + offset
        icon = extract_frame(pack, entry, fidx)
        if icon.width > 28 or icon.height > 28:
            icon = icon.resize((28, 28), Image.LANCZOS)
        backdrop = Image.new("RGBA", (32, 32), (18, 22, 36, 255))
        draw = ImageDraw.Draw(backdrop)
        draw.rounded_rectangle([0, 0, 31, 31], radius=6, outline=(226, 191, 114, 255), width=1)
        backdrop.alpha_composite(icon, ((32 - icon.width) // 2, (32 - icon.height) // 2))
        out_sheet.alpha_composite(backdrop, (slot * 32, 0))

    out_sheet.save(skills_path)
    print(f"extended {skills_path} ({out_sheet.width}x{out_sheet.height})")


def main() -> int:
    bake_weapon_icons()
    extend_skills_sheet()
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
