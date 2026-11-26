#!/usr/bin/env python3
"""Bake native client .NPK Kazan red magic circle & ghost apparition into `assets/sunderland-kazan.png`.

All frames are extracted 100% natively from `sprite_character_swordman_effect.NPK`
(`/mnt/c/dnf/地下城与勇士/ImagePacks2_70` / `ImagePacks2`, no video fallback required):

Output: `assets/sunderland-kazan.png` (2048x256)
Layout:
  - Row 0 (y=0..128, 4 cells of 512x128):
      Crimson-red Kazan ground magic circle baked from
      `sprite/character/swordman/effect/summonarea.img` frames [9, 11, 13, 15]
      (monochrome DNF Soul Bender magic circle tinted fiery crimson-red).
  - Row 1 (y=128..256, 8 cells of 128x128 at x=0..1024):
      Kazan ghost apparition composited from
      `sprite/character/swordman/effect/ghostkhazan2.img` (fiery orange-red aura, black-to-alpha)
      + `sprite/character/swordman/effect/ghostkhazan1.img` (golden-orange Kazan spirit body)
      across all 8 native animation frames [0..7] aligned by their native (x, y) offsets.
"""

from __future__ import annotations

import io
import pathlib
from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "sunderland-kazan.png"

SHEET_W = 2048
SHEET_H = 256
CIRCLE_CELL_W = 512
CIRCLE_CELL_H = 128
GHOST_CELL_W = 128
GHOST_CELL_H = 128


def locate_npk(filename: str) -> pathlib.Path:
    for subdir in ("ImagePacks2_70", "ImagePacks2"):
        candidate = CLIENT / subdir / filename
        if candidate.exists():
            return candidate
    raise SystemExit(f"missing {filename} in {CLIENT}/ImagePacks2_70 or ImagePacks2")


def offset_of(frame) -> tuple[int, int]:
    if hasattr(frame, "x"):
        return frame.x, frame.y
    final = getattr(frame, "final_image", None)
    if final is not None and hasattr(final, "x"):
        return final.x, final.y
    return 0, 0


def black_bg_to_alpha(im: Image.Image) -> Image.Image:
    """Convert opaque black-background additive DNF VFX frames to straight RGBA."""
    rgba = im.convert("RGBA")
    corners = [
        rgba.getpixel((0, 0)),
        rgba.getpixel((rgba.width - 1, 0)),
        rgba.getpixel((0, rgba.height - 1)),
        rgba.getpixel((rgba.width - 1, rgba.height - 1)),
    ]
    if not all(c[3] == 255 and max(c[0], c[1], c[2]) <= 8 for c in corners):
        return rgba
    out_data = []
    for r, g, b, _ in rgba.getdata():
        a = max(r, g, b)
        if a <= 4:
            out_data.append((0, 0, 0, 0))
        else:
            out_data.append(
                (
                    min(255, (r * 255) // a),
                    min(255, (g * 255) // a),
                    min(255, (b * 255) // a),
                    min(255, int(a * 1.15)),
                )
            )
    out = Image.new("RGBA", rgba.size)
    out.putdata(out_data)
    return out


def tint_crimson_circle(im: Image.Image) -> Image.Image:
    """Tint monochrome `summonarea.img` frames into Kazan's fiery crimson-red magic circle."""
    rgba = im.convert("RGBA")
    out_data = []
    for r, g, b, a in rgba.getdata():
        if a <= 2:
            out_data.append((0, 0, 0, 0))
            continue
        lum = max(r, g, b)
        nr = min(255, int(lum * 1.18) + 28)
        ng = min(255, int(lum * 0.26) + (24 if lum > 200 else 0))
        nb = min(255, int(lum * 0.14))
        na = min(255, int(a * 0.92))
        out_data.append((nr, ng, nb, na))
    out = Image.new("RGBA", rgba.size)
    out.putdata(out_data)
    return out


def load_entry(npk: NPK, entry_name: str) -> list[tuple[Image.Image, int, int]]:
    target = next((e for e in npk.files if e.name == entry_name), None)
    if target is None:
        raise SystemExit(f"missing {entry_name}")
    img = IMGFactory.open(io.BytesIO(target.data))
    frames: list[tuple[Image.Image, int, int]] = []
    for i in range(len(img.images)):
        fr = img.images[i]
        pil = img.build(fr).convert("RGBA")
        x, y = offset_of(fr)
        frames.append((pil, x, y))
    return frames


def main() -> int:
    npk_path = locate_npk("sprite_character_swordman_effect.NPK")
    with open(npk_path, "rb") as f:
        npk = NPK.open(f)
        npk.load_all()
        circles = load_entry(npk, "sprite/character/swordman/effect/summonarea.img")
        ghost1 = load_entry(npk, "sprite/character/swordman/effect/ghostkhazan1.img")
        ghost2 = load_entry(npk, "sprite/character/swordman/effect/ghostkhazan2.img")

    sheet = Image.new("RGBA", (SHEET_W, SHEET_H), (0, 0, 0, 0))

    # Row 0: 4 crimson magic circle frames in 512x128 cells
    circle_indices = [9, 11, 13, 15]
    for col, idx in enumerate(circle_indices):
        pic, _, _ = circles[min(idx, len(circles) - 1)]
        tinted = tint_crimson_circle(pic)
        ox = col * CIRCLE_CELL_W + (CIRCLE_CELL_W - tinted.width) // 2
        oy = (CIRCLE_CELL_H - tinted.height) // 2
        sheet.alpha_composite(tinted, (ox, oy))

    # Row 1: 8 Kazan ghost apparition frames in 128x128 cells
    # Compute shared bounding box center across ghost2 + ghost1 so the spirit stays steady
    for col in range(min(8, len(ghost1), len(ghost2))):
        g1_pic, g1_x, g1_y = ghost1[col]
        g2_pic, g2_x, g2_y = ghost2[col]
        g2_alpha = black_bg_to_alpha(g2_pic)

        min_x = min(g1_x, g2_x)
        min_y = min(g1_y, g2_y)
        max_x = max(g1_x + g1_pic.width, g2_x + g2_alpha.width)
        max_y = max(g1_y + g1_pic.height, g2_y + g2_alpha.height)
        comp = Image.new("RGBA", (max_x - min_x, max_y - min_y), (0, 0, 0, 0))
        comp.alpha_composite(g2_alpha, (g2_x - min_x, g2_y - min_y))
        comp.alpha_composite(g1_pic, (g1_x - min_x, g1_y - min_y))

        scale = min((GHOST_CELL_W - 6) / max(1, comp.width), (GHOST_CELL_H - 6) / max(1, comp.height), 1.0)
        if scale < 1.0:
            comp = comp.resize((round(comp.width * scale), round(comp.height * scale)), Image.LANCZOS)
        ox = col * GHOST_CELL_W + (GHOST_CELL_W - comp.width) // 2
        oy = CIRCLE_CELL_H + (GHOST_CELL_H - comp.height) // 2
        sheet.alpha_composite(comp, (ox, oy))

    OUT.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(OUT)
    print(f"baked {OUT} ({sheet.width}x{sheet.height}) from {npk_path.name}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
