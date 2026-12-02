#!/usr/bin/env python3
"""Bake native DNF client `.NPK` assets for Slayer skill `裂波斩` (`waveWheelSlasher` / `vaneslash`).

Outputs (all extracted strictly from local client `/mnt/c/dnf/地下城与勇士`):
  - `assets/skills.png` (576x64): preserves slots 0..16 and writes slot 17 = `waveWheelSlasher`
    (`ImagePacks2_70/sprite_character_swordman_effect.NPK :: skillicon.img #128`)
  - `assets/skills-disabled.png` (576x32): preserves slots 0..16 and writes slot 17 = native grey twin
    (`ImagePacks2_70/sprite_character_swordman_effect.NPK :: skillicon.img #129`)
  - `assets/wave-wheel-body.png` (2288x176): 11 Slayer reference-avatar frames (208x176, anchor 88,156)
    matching `Script_70.pvf :: vaneslashtry.ani` (body 199..203) + `vaneslash.ani` (body 204..209)
  - `assets/wave-wheel-vfx.png` (2560x768): 10 cols x 3 rows of 256x256 native cells from
    `ImagePacks2_70/sprite_character_swordman_effect_vaneslash.NPK`:
      * row 0 cols 0..5:  `vaneslash/up.img` (5 frames, forward grab slash)
      * row 0 cols 5..10: `vaneslash/down.img` (5 frames, finisher downward slash)
      * row 1 cols 0..10: `vaneslash/lighting.img` frames 0..9 (rotating wave wheel)
      * row 2 cols 0..9:  `vaneslash/lighting.img` frames 10..18 (rotating wave wheel)
"""

from __future__ import annotations

import argparse
import io
import pathlib
import sys
from PIL import Image, ImageDraw
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "assets"))

import import_dnf_swordman as body  # noqa: E402
from import_dnf_reference_player import ReferenceDecoder, reference_avatar_profile  # noqa: E402

DEFAULT_CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
SKILL_SLOT = 17  # 0-based index of `waveWheelSlasher` in `SKILL_ORDER`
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


def bake_skill_icons(client: pathlib.Path) -> None:
    icons = load_img(
        client,
        "sprite_character_swordman_effect.NPK",
        "sprite/character/swordman/effect/skillicon.img",
    )

    # Active icon (frame #128 from Script_70.pvf :: skill/swordman/vaneslash.skl)
    skills_path = ROOT / "assets" / "skills.png"
    existing = Image.open(skills_path).convert("RGBA")
    total_slots = max(SKILL_SLOT + 1, existing.width // 32)
    out = Image.new("RGBA", (total_slots * 32, max(64, existing.height)), (0, 0, 0, 0))
    out.alpha_composite(existing, (0, 0))

    icon = icons.build(icons.images[128]).convert("RGBA")
    if icon.width > 28 or icon.height > 28:
        icon = icon.resize((28, 28), Image.Resampling.LANCZOS)
    tile = Image.new("RGBA", (32, 32), (18, 22, 36, 255))
    ImageDraw.Draw(tile).rounded_rectangle(
        [0, 0, 31, 31], radius=6, outline=(226, 191, 114, 255), width=1
    )
    tile.alpha_composite(icon, ((32 - icon.width) // 2, (32 - icon.height) // 2))
    out.paste(tile, (SKILL_SLOT * 32, 0))
    out.save(skills_path)
    print(f"updated {skills_path} ({out.width}x{out.height}) slot {SKILL_SLOT} = skillicon#128")

    # Disabled / cooldown grey twin (frame #129 from vaneslash.skl)
    disabled_path = ROOT / "assets" / "skills-disabled.png"
    existing_dis = Image.open(disabled_path).convert("RGBA")
    out_dis = Image.new("RGBA", (total_slots * 32, max(32, existing_dis.height)), (0, 0, 0, 0))
    out_dis.alpha_composite(existing_dis, (0, 0))

    grey_icon = icons.build(icons.images[129]).convert("RGBA")
    if grey_icon.width > 28 or grey_icon.height > 28:
        grey_icon = grey_icon.resize((28, 28), Image.Resampling.LANCZOS)
    grey_tile = Image.new("RGBA", (32, 32), (24, 24, 28, 255))
    ImageDraw.Draw(grey_tile).rounded_rectangle(
        [0, 0, 31, 31], radius=6, outline=(120, 120, 128, 255), width=1
    )
    grey_tile.alpha_composite(
        grey_icon, ((32 - grey_icon.width) // 2, (32 - grey_icon.height) // 2)
    )
    out_dis.paste(grey_tile, (SKILL_SLOT * 32, 0))
    out_dis.save(disabled_path)
    print(f"updated {disabled_path} ({out_dis.width}x{out_dis.height}) slot {SKILL_SLOT} = skillicon#129")


def bake_body_strip(client: pathlib.Path, force: bool = False) -> None:
    """Bake 11 native Slayer frames (199..209) into `assets/wave-wheel-body.png`."""
    frame_indices = list(range(199, 210))
    with reference_avatar_profile("none"):
        decoder = ReferenceDecoder(client, force)
        layers = [(key, decoder.frames(key)) for key in body.LAYERS]
        overlays = []
        sheet = Image.new("RGBA", (len(frame_indices) * body.FRAME_W, body.FRAME_H), (0, 0, 0, 0))
        for col, idx in enumerate(frame_indices):
            pic, x, y, foot = body.composed_frame(layers, overlays, idx)
            cell = Image.new("RGBA", (body.FRAME_W, body.FRAME_H), (0, 0, 0, 0))
            body.place(cell, pic, x, y, foot)
            sheet.alpha_composite(cell, (col * body.FRAME_W, 0))
    out = ROOT / "assets" / "wave-wheel-body.png"
    sheet.save(out)
    print(f"baked {out} ({sheet.width}x{sheet.height}) frames {frame_indices[0]}..{frame_indices[-1]}")


def fit_to_cell(pic: Image.Image, cell_size: int = VFX_CELL) -> Image.Image:
    cell = Image.new("RGBA", (cell_size, cell_size), (0, 0, 0, 0))
    if pic.width == 0 or pic.height == 0:
        return cell
    scale = min((cell_size - 8) / pic.width, (cell_size - 8) / pic.height, 1.0)
    nw = max(1, int(round(pic.width * scale)))
    nh = max(1, int(round(pic.height * scale)))
    resized = pic if (nw == pic.width and nh == pic.height) else pic.resize((nw, nh), Image.Resampling.LANCZOS)
    cell.alpha_composite(resized, ((cell_size - nw) // 2, (cell_size - nh) // 2))
    return cell


def bake_vfx_sheet(client: pathlib.Path) -> None:
    pack = "sprite_character_swordman_effect_vaneslash.NPK"
    up_img = load_img(client, pack, "vaneslash/up.img")
    down_img = load_img(client, pack, "vaneslash/down.img")
    wheel_img = load_img(client, pack, "vaneslash/lighting.img")

    cols, rows = 10, 3
    sheet = Image.new("RGBA", (cols * VFX_CELL, rows * VFX_CELL), (0, 0, 0, 0))

    # Row 0 cols 0..5: forward grab slash (`up.img`)
    for i, fr in enumerate(up_img.images[:5]):
        pic = up_img.build(fr).convert("RGBA")
        sheet.alpha_composite(fit_to_cell(pic), (i * VFX_CELL, 0))

    # Row 0 cols 5..10: finisher downward slash (`down.img`)
    for i, fr in enumerate(down_img.images[:5]):
        pic = down_img.build(fr).convert("RGBA")
        sheet.alpha_composite(fit_to_cell(pic), ((5 + i) * VFX_CELL, 0))

    # Row 1 cols 0..10 & Row 2 cols 0..9: 19-frame rotating wave wheel (`lighting.img`)
    for i, fr in enumerate(wheel_img.images[:19]):
        pic = wheel_img.build(fr).convert("RGBA")
        r = 1 + (i // 10)
        c = i % 10
        sheet.alpha_composite(fit_to_cell(pic), (c * VFX_CELL, r * VFX_CELL))

    out = ROOT / "assets" / "wave-wheel-vfx.png"
    sheet.save(out)
    print(
        f"baked {out} ({sheet.width}x{sheet.height}): "
        f"up={len(up_img.images)}f, down={len(down_img.images)}f, wheel={len(wheel_img.images)}f"
    )


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--client", type=pathlib.Path, default=DEFAULT_CLIENT)
    ap.add_argument("--force", action="store_true")
    args = ap.parse_args()
    bake_skill_icons(args.client)
    bake_body_strip(args.client, args.force)
    bake_vfx_sheet(args.client)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
