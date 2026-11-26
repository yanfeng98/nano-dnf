#!/usr/bin/env python3
"""Bake native client .NPK VFX sprites for Sunderland (TripleSlash & Lightning).

Output: `assets/sunderland-vfx.png`
Layout: 4 columns x 4 rows of 256x256 cells (1024x1024):
  - row 0: TripleSlash stage 1 (`sprite/character/swordman/effect/tripleslash/01.img`, 4 frames)
  - row 1: TripleSlash stage 2 (`sprite/character/swordman/effect/tripleslash/02.img`, 4 frames)
  - row 2: TripleSlash stage 3 (`sprite/character/swordman/effect/tripleslash/03.img`, 4 frames)
  - row 3: Lightning bolt      (`sprite/character/mage/effect/thunderstrike/lightning.img`, 4 frames)
"""

from __future__ import annotations

import io
import pathlib
from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "sunderland-vfx.png"

CELL_W = 256
CELL_H = 256
COLS = 4


def locate_npk(filename: str) -> pathlib.Path:
    for subdir in ("ImagePacks2_70", "ImagePacks2"):
        candidate = CLIENT / subdir / filename
        if candidate.exists():
            return candidate
    raise SystemExit(f"missing {filename} in {CLIENT}/ImagePacks2_70 or ImagePacks2")


def black_bg_to_alpha(im: Image.Image) -> Image.Image:
    """Convert opaque black-background additive DNF VFX frames to straight RGBA."""
    rgba = im.convert("RGBA")
    px = rgba.getdata()
    # Only apply if corners are opaque black (additive sprite without alpha mask).
    corners = [
        rgba.getpixel((0, 0)),
        rgba.getpixel((rgba.width - 1, 0)),
        rgba.getpixel((0, rgba.height - 1)),
        rgba.getpixel((rgba.width - 1, rgba.height - 1)),
    ]
    if not all(c[3] == 255 and max(c[0], c[1], c[2]) <= 8 for c in corners):
        return rgba

    out_data = []
    for r, g, b, _ in px:
        a = max(r, g, b)
        if a <= 4:
            out_data.append((0, 0, 0, 0))
        else:
            out_data.append(
                (
                    min(255, (r * 255) // a),
                    min(255, (g * 255) // a),
                    min(255, (b * 255) // a),
                    a,
                )
            )
    out = Image.new("RGBA", rgba.size)
    out.putdata(out_data)
    return out


def extract_frames(
    npk_path: pathlib.Path,
    entry_name: str,
    indices: list[int],
    *,
    convert_black_bg: bool = False,
) -> list[Image.Image]:
    with open(npk_path, "rb") as f:
        npk = NPK.open(f)
        npk.load_all()
        target = next((e for e in npk.files if e.name == entry_name), None)
        if target is None:
            raise SystemExit(f"missing {entry_name} in {npk_path}")
        img = IMGFactory.open(io.BytesIO(target.data))
        frames: list[Image.Image] = []
        for idx in indices:
            clamped = min(idx, len(img.images) - 1)
            pil = img.build(img.images[clamped]).convert("RGBA")
            if convert_black_bg:
                pil = black_bg_to_alpha(pil)
            frames.append(pil)
        return frames


def paste_cell(
    sheet: Image.Image,
    im: Image.Image,
    row: int,
    col: int,
    *,
    bottom_anchor: bool = False,
) -> None:
    bbox = im.getbbox()
    if bbox:
        im = im.crop(bbox)
    pad = 8
    scale = min((CELL_W - pad) / max(1, im.width), (CELL_H - pad) / max(1, im.height), 1.0)
    nw = max(1, round(im.width * scale))
    nh = max(1, round(im.height * scale))
    if (nw, nh) != im.size:
        im = im.resize((nw, nh), Image.LANCZOS)
    ox = col * CELL_W + (CELL_W - nw) // 2
    if bottom_anchor:
        oy = row * CELL_H + CELL_H - nh - 2
    else:
        oy = row * CELL_H + (CELL_H - nh) // 2
    sheet.alpha_composite(im, (ox, oy))


def main() -> int:
    ts_npk = locate_npk("sprite_character_swordman_effect_tripleslash.NPK")
    bolt_npk = locate_npk("sprite_character_mage_effect_thunderstrike.NPK")

    rows: list[tuple[list[Image.Image], bool]] = [
        (
            extract_frames(
                ts_npk,
                "sprite/character/swordman/effect/tripleslash/01.img",
                [0, 1, 2, 3],
                convert_black_bg=True,
            ),
            False,
        ),
        (
            extract_frames(
                ts_npk,
                "sprite/character/swordman/effect/tripleslash/02.img",
                [0, 1, 2, 3],
                convert_black_bg=True,
            ),
            False,
        ),
        (
            extract_frames(
                ts_npk,
                "sprite/character/swordman/effect/tripleslash/03.img",
                [0, 1, 2, 3],
                convert_black_bg=True,
            ),
            False,
        ),
        (
            extract_frames(
                bolt_npk,
                "sprite/character/mage/effect/thunderstrike/lightning.img",
                [1, 2, 4, 6],
                convert_black_bg=False,
            ),
            True,
        ),
    ]

    sheet = Image.new("RGBA", (CELL_W * COLS, CELL_H * len(rows)), (0, 0, 0, 0))
    for r, (frames, bottom_anchor) in enumerate(rows):
        for c, im in enumerate(frames[:COLS]):
            paste_cell(sheet, im, r, c, bottom_anchor=bottom_anchor)

    OUT.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(OUT)
    print(f"baked {OUT} ({sheet.width}x{sheet.height})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
