#!/usr/bin/env python3
"""Bake native client .NPK sprites for Lugaru-family monsters into `assets/lugaru-monsters.png`.

All four monster rows are baked 100% from native DNF client `.NPK` assets
(`/mnt/c/dnf/地下城与勇士/ImagePacks2_70/sprite_monster_lugaru.NPK`):

Layout: 32 columns x 4 rows of 360x420 cells (11520x1680), anchor (180, 260)
matching `assets/monsters.png` and `assets/sunderland-monsters.png`:
  - row 0 (`sirogaru`, 32 frames, stand_h=74):
      `sprite_monster_lugaru.NPK :: sprite/monster/lugaru/whitelugaru.img` (萤光猫妖)
  - row 1 (`kurogaru` / `kurogaruChampion`, 32 frames, stand_h=74):
      `sprite_monster_lugaru.NPK :: sprite/monster/lugaru/blacklugaru.img` (暗咒猫妖 / 诅咒之暗咒猫妖)
  - row 2 (`lugaru`, 32 frames, stand_h=74):
      `sprite_monster_lugaru.NPK :: sprite/monster/lugaru/lugaru.img` (猫妖)
  - row 3 (`penrilBoss`, 32 frames, stand_h=74):
      `sprite_monster_lugaru.NPK :: sprite/monster/lugaru/penril.img` (领主 - 毒猫王, ready for Ticket #12)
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
OUT = ROOT / "assets" / "lugaru-monsters.png"

CELL_W = 360
CELL_H = 420
ANCHOR_X = 180
ANCHOR_Y = 260
COLS = 32


def locate_npk(client: pathlib.Path, filename: str) -> pathlib.Path:
    for subdir in ("ImagePacks2_70", "ImagePacks2"):
        candidate = client / subdir / filename
        if candidate.exists():
            return candidate
    raise SystemExit(f"missing {filename} in {client}/ImagePacks2_70 or ImagePacks2")


def offset_of(frame) -> tuple[int, int]:
    if hasattr(frame, "x"):
        return frame.x, frame.y
    final = getattr(frame, "final_image", None)
    if final is not None and hasattr(final, "x"):
        return final.x, final.y
    return 0, 0


def key_black(picture: Image.Image) -> Image.Image:
    pixels = picture.load()
    for y in range(picture.height):
        for x in range(picture.width):
            r, g, b, a = pixels[x, y]
            if a and r < 26 and g < 26 and b < 26:
                pixels[x, y] = (r, g, b, 0)
    return picture


def decode_img(
    client: pathlib.Path, pack: str, entry_suffix: str
) -> list[tuple[Image.Image, int, int]]:
    npk_path = locate_npk(client, pack)
    with open(npk_path, "rb") as f:
        npk = NPK.open(f)
        npk.load_all()
        for item in npk.files:
            if not item.name.replace("\\", "/").endswith(entry_suffix):
                continue
            img = IMGFactory.open(io.BytesIO(item.data))
            out: list[tuple[Image.Image, int, int]] = []
            for idx in range(len(img.images)):
                frame = img.images[idx]
                pil = img.build(frame).convert("RGBA")
                x, y = offset_of(frame)
                out.append((key_black(pil), x, y))
            return out
    raise SystemExit(f"{entry_suffix} not found in {pack}")


def ground_of(frames: list[tuple[Image.Image, int, int]]) -> tuple[float, float]:
    picture, x, y = frames[0]
    spot = picture.getbbox()
    if spot is None:
        return x + picture.width / 2.0, float(y + picture.height)
    return x + (spot[0] + spot[2]) / 2.0, float(y + spot[3])


def bake_row(
    client: pathlib.Path,
    sheet: Image.Image,
    row_idx: int,
    pack: str,
    entry_suffix: str,
) -> tuple[str, int]:
    frames = decode_img(client, pack, entry_suffix)
    fx, fy = ground_of(frames)
    count = min(COLS, len(frames))
    for col in range(count):
        cell = Image.new("RGBA", (CELL_W, CELL_H), (0, 0, 0, 0))
        pic, x, y = frames[col]
        ox = int(round(ANCHOR_X + x - fx))
        oy = int(round(ANCHOR_Y + y - fy))
        cell.alpha_composite(pic, (ox, oy))
        sheet.alpha_composite(cell, (col * CELL_W, row_idx * CELL_H))
    return entry_suffix, count


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--client",
        type=pathlib.Path,
        default=DEFAULT_CLIENT,
        help="Path to local DNF client root directory",
    )
    args = parser.parse_args()

    specs = [
        (0, "sirogaru", "sprite_monster_lugaru.NPK", "lugaru/whitelugaru.img"),
        (1, "kurogaru", "sprite_monster_lugaru.NPK", "lugaru/blacklugaru.img"),
        (2, "lugaru", "sprite_monster_lugaru.NPK", "lugaru/lugaru.img"),
        (3, "penrilBoss", "sprite_monster_lugaru.NPK", "lugaru/penril.img"),
    ]
    sheet = Image.new("RGBA", (CELL_W * COLS, CELL_H * len(specs)), (0, 0, 0, 0))

    for row_idx, label, pack, entry in specs:
        baked_entry, count = bake_row(args.client, sheet, row_idx, pack, entry)
        print(f"row {row_idx} ({label:16s}): {baked_entry}, {count}f")

    OUT.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(OUT, optimize=True)
    print(f"baked {OUT} ({sheet.width}x{sheet.height})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
