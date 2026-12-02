#!/usr/bin/env python3
"""Bake native DNF client `.NPK` assets for Slayer skills `十字斩` (`crossSlash`) & `银光落刃` (`silverFall`).

Outputs (all extracted strictly from local client `/mnt/c/dnf/地下城与勇士`):
  - `assets/skills.png` (608x64): preserves slots 0..17 and writes slot 18 = `silverFall`
    (`ImagePacks2_70/sprite_character_swordman_effect.NPK :: skillicon.img #12`)
  - `assets/skills-disabled.png` (608x32): preserves slots 0..17 and writes slot 18 = native grey twin
    (`ImagePacks2_70/sprite_character_swordman_effect.NPK :: skillicon.img #13`)
  - `assets/cross-slash-vfx.png` (2816x768): 11 cols x 3 rows of 256x256 native cells from
    `ImagePacks2_70/sprite_character_swordman_effect_gorecross.NPK`:
      * row 0 cols 0..8:  `gorecross/gorecross_slash.img` frames 1..8 (horizontal + vertical slash arcs)
      * row 1 cols 0..11: `gorecross/gorecross_cross.img` frames 0..10 (crisp bright red blood cross)
      * row 2 cols 0..3:  `gorecross/gorecross_obj_cross_none.img` frames 0..2 (launched blood cross wave)
  - `assets/silver-fall-vfx.png` (2560x512): native `银光落刃` aerial plunge + landing shockwave:
      * row 0 col 0 (256x256):    `sprite_character_swordman_effect.NPK :: effect/jumpattackhold.img` #0
      * row 0 cols 1..3 (256x256): `sprite_character_swordman_effect_shockwavearea.NPK :: shockwavearea/wave-u.img` #0..1
      * row 1 cols 0..5 (512x256): `sprite_character_swordman_effect_shockwavearea.NPK :: shockwavearea/wave-d.img` #0..4
"""

from __future__ import annotations

import argparse
import io
import pathlib
import numpy as np
from PIL import Image, ImageDraw
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
SILVER_FALL_SLOT = 18  # 0-based index of `silverFall` in `SKILL_ORDER`
VFX_CELL = 256


def locate_npk(client: pathlib.Path, filename: str) -> pathlib.Path:
    for subdir in ("ImagePacks2_70", "ImagePacks2"):
        p = client / subdir / filename
        if p.exists():
            return p
    raise SystemExit(f"missing {filename} in {client}")


def load_img(client: pathlib.Path, pack: str, entry_suffix: str):
    npk_path = locate_npk(client, pack)
    with npk_path.open("rb") as f:
        npk = NPK.open(f)
        npk.load_all()
        target = next(
            (e for e in npk.files if e.name.lower().endswith(entry_suffix.lower())),
            None,
        )
        if target is None:
            raise SystemExit(f"missing {entry_suffix} in {npk_path}")
        return IMGFactory.open(io.BytesIO(target.data))


def fit_to_box(pic: Image.Image, box_w: int, box_h: int) -> Image.Image:
    cell = Image.new("RGBA", (box_w, box_h), (0, 0, 0, 0))
    if pic.width == 0 or pic.height == 0:
        return cell
    scale = min((box_w - 8) / pic.width, (box_h - 8) / pic.height, 1.0)
    nw = max(1, int(round(pic.width * scale)))
    nh = max(1, int(round(pic.height * scale)))
    resized = (
        pic
        if (nw == pic.width and nh == pic.height)
        else pic.resize((nw, nh), Image.Resampling.LANCZOS)
    )
    cell.alpha_composite(resized, ((box_w - nw) // 2, (box_h - nh) // 2))
    return cell


def bake_silver_fall_icon(client: pathlib.Path) -> None:
    icons = load_img(
        client,
        "sprite_character_swordman_effect.NPK",
        "sprite/character/swordman/effect/skillicon.img",
    )

    skills_path = ROOT / "assets" / "skills.png"
    existing = Image.open(skills_path).convert("RGBA")
    total_slots = max(SILVER_FALL_SLOT + 1, existing.width // 32)
    out = Image.new("RGBA", (total_slots * 32, max(64, existing.height)), (0, 0, 0, 0))
    out.alpha_composite(existing, (0, 0))

    icon = icons.build(icons.images[12]).convert("RGBA")
    if icon.width > 28 or icon.height > 28:
        icon = icon.resize((28, 28), Image.Resampling.LANCZOS)
    tile = Image.new("RGBA", (32, 32), (18, 22, 36, 255))
    ImageDraw.Draw(tile).rounded_rectangle(
        [0, 0, 31, 31], radius=6, outline=(226, 191, 114, 255), width=1
    )
    tile.alpha_composite(icon, ((32 - icon.width) // 2, (32 - icon.height) // 2))
    out.paste(tile, (SILVER_FALL_SLOT * 32, 0))
    out.save(skills_path)
    print(f"updated {skills_path} ({out.width}x{out.height}) slot {SILVER_FALL_SLOT} = skillicon#12")

    disabled_path = ROOT / "assets" / "skills-disabled.png"
    existing_dis = Image.open(disabled_path).convert("RGBA")
    out_dis = Image.new("RGBA", (total_slots * 32, max(32, existing_dis.height)), (0, 0, 0, 0))
    out_dis.alpha_composite(existing_dis, (0, 0))

    grey_icon = icons.build(icons.images[13]).convert("RGBA")
    if grey_icon.width > 28 or grey_icon.height > 28:
        grey_icon = grey_icon.resize((28, 28), Image.Resampling.LANCZOS)
    grey_tile = Image.new("RGBA", (32, 32), (24, 24, 28, 255))
    ImageDraw.Draw(grey_tile).rounded_rectangle(
        [0, 0, 31, 31], radius=6, outline=(120, 120, 128, 255), width=1
    )
    grey_tile.alpha_composite(
        grey_icon, ((32 - grey_icon.width) // 2, (32 - grey_icon.height) // 2)
    )
    out_dis.paste(grey_tile, (SILVER_FALL_SLOT * 32, 0))
    out_dis.save(disabled_path)
    print(
        f"updated {disabled_path} ({out_dis.width}x{out_dis.height}) "
        f"slot {SILVER_FALL_SLOT} = skillicon#13"
    )


def bake_cross_slash_vfx(client: pathlib.Path) -> None:
    pack = "sprite_character_swordman_effect_gorecross.NPK"
    slash_img = load_img(client, pack, "gorecross/gorecross_slash.img")
    cross_img = load_img(client, pack, "gorecross/gorecross_cross.img")
    wave_img = load_img(client, pack, "gorecross/gorecross_obj_cross_none.img")

    cols, rows = 11, 3
    sheet = Image.new("RGBA", (cols * VFX_CELL, rows * VFX_CELL), (0, 0, 0, 0))

    # Row 0 cols 0..8: gorecross_slash.img frames 1..8 (frame 0 is 1x1 blank)
    for i, fr in enumerate(slash_img.images[1:9]):
        pic = slash_img.build(fr).convert("RGBA")
        sheet.alpha_composite(fit_to_box(pic, VFX_CELL, VFX_CELL), (i * VFX_CELL, 0))

    # Row 1 cols 0..11: gorecross_cross.img frames 0..10 (crisp bright red blood cross)
    for i, fr in enumerate(cross_img.images[:11]):
        pic = cross_img.build(fr).convert("RGBA")
        sheet.alpha_composite(fit_to_box(pic, VFX_CELL, VFX_CELL), (i * VFX_CELL, VFX_CELL))

    # Row 2 cols 0..3: gorecross_obj_cross_none.img frames 0..2 (launched blood cross wave)
    for i, fr in enumerate(wave_img.images[:3]):
        pic = wave_img.build(fr).convert("RGBA")
        sheet.alpha_composite(fit_to_box(pic, VFX_CELL, VFX_CELL), (i * VFX_CELL, 2 * VFX_CELL))

    out = ROOT / "assets" / "cross-slash-vfx.png"
    sheet.save(out)
    print(
        f"baked {out} ({sheet.width}x{sheet.height}): "
        f"slash=8f, cross={len(cross_img.images)}f, wave={len(wave_img.images)}f"
    )


def grade_silver_white(pic: Image.Image) -> Image.Image:
    """Grade native `.NPK` shockwave/plunge art to crisp silver-white (strip rainbow purple/orange)."""
    arr = np.array(pic.convert("RGBA"), dtype=np.float32)
    r, g, b, a = arr[:, :, 0], arr[:, :, 1], arr[:, :, 2], arr[:, :, 3]
    # Perceptual luminance blended with peak channel so bright ring edges stay crisp
    luma = 0.299 * r + 0.587 * g + 0.114 * b
    peak = np.maximum(np.maximum(r, g), b)
    silver = np.clip(luma * 0.65 + peak * 0.42, 0.0, 255.0)
    # Subtle cool silver-white sheen (saturation < 18 even at full brightness)
    out = np.empty_like(arr)
    out[:, :, 0] = np.clip(silver * 0.93, 0.0, 255.0)
    out[:, :, 1] = np.clip(silver * 0.96, 0.0, 255.0)
    out[:, :, 2] = np.clip(silver * 1.00, 0.0, 255.0)
    out[:, :, 3] = a
    return Image.fromarray(out.astype(np.uint8), mode="RGBA")


def bake_silver_fall_vfx(client: pathlib.Path) -> None:
    hold_img = load_img(
        client,
        "sprite_character_swordman_effect.NPK",
        "sprite/character/swordman/effect/jumpattackhold.img",
    )
    wave_u = load_img(
        client,
        "sprite_character_swordman_effect_shockwavearea.NPK",
        "shockwavearea/wave-u.img",
    )
    wave_d = load_img(
        client,
        "sprite_character_swordman_effect_shockwavearea.NPK",
        "shockwavearea/wave-d.img",
    )

    sheet = Image.new("RGBA", (5 * 512, 2 * 256), (0, 0, 0, 0))

    # Row 0 col 0 (256x256): aerial downward-angled silver blade plunge streak
    pic_hold = grade_silver_white(hold_img.build(hold_img.images[0]))
    sheet.alpha_composite(fit_to_box(pic_hold, 256, 256), (0, 0))

    # Row 0 cols 1..3 (256x256): landing vertical silver impact flash & dome
    for i, fr in enumerate(wave_u.images[:2]):
        pic = grade_silver_white(wave_u.build(fr))
        sheet.alpha_composite(fit_to_box(pic, 256, 256), ((1 + i) * 256, 0))

    # Row 1 cols 0..5 (512x256): crisp silver-white circular ground shockwave ring
    for i, fr in enumerate(wave_d.images[:5]):
        pic = grade_silver_white(wave_d.build(fr))
        sheet.alpha_composite(fit_to_box(pic, 512, 256), (i * 512, 256))

    out = ROOT / "assets" / "silver-fall-vfx.png"
    sheet.save(out)
    print(
        f"baked {out} ({sheet.width}x{sheet.height}): "
        f"hold=1f, wave_u=2f, wave_d={len(wave_d.images)}f"
    )


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--client", type=pathlib.Path, default=DEFAULT_CLIENT)
    args = ap.parse_args()
    bake_silver_fall_icon(args.client)
    bake_cross_slash_vfx(args.client)
    bake_silver_fall_vfx(args.client)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
