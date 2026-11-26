#!/usr/bin/env python3
"""Bake native client .NPK sprites for Sunderland monsters into `assets/sunderland-monsters.png`.

All three monster rows are baked 100% from native DNF client `.NPK` assets
(`/mnt/c/dnf/地下城与勇士/ImagePacks2_70` / `ImagePacks2`, no video fallback required):

Layout: 32 columns x 3 rows of 360x420 cells (11520x1260), anchor (180, 260)
matching `assets/monsters.png`:
  - row 0 (`kinolBoss`, 17 frames, stand_h=86):
      `sprite_monster_goblin.NPK :: sprite/monster/goblin/whiteboss.img`
      + `sprite_monster_goblin_equipment.NPK :: sprite/monster/goblin/equipment/weapon3-2.img`
      (white-skinned Kinol with cyan curved blade)
  - row 1 (`tauVanguard`, 32 frames, stand_h=164):
      `sprite_monster_tau.NPK :: sprite/monster/tau/body04.img`
      + `sprite_monster_tau_equipment.NPK :: hair01.img`, `horn01.img`, `armlet01.img`, `weapon02.img`
      (grey armored Tau Vanguard with steel battleaxe)
  - row 2 (`frostGoblinChampion`, 17 frames, stand_h=76):
      `sprite_monster_goblin.NPK :: sprite/monster/goblin/body7.img`
      + `sprite_monster_goblin_equipment.NPK :: goblinbreastarmor.img`, `weapon1-2.img`
      (icy-blue frost-tinted champion goblin)
"""

from __future__ import annotations

import io
import pathlib
from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "sunderland-monsters.png"

CELL_W = 360
CELL_H = 420
ANCHOR_X = 180
ANCHOR_Y = 260
COLS = 32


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


def key_black(picture: Image.Image) -> Image.Image:
    pixels = picture.load()
    for y in range(picture.height):
        for x in range(picture.width):
            r, g, b, a = pixels[x, y]
            if a and r < 26 and g < 26 and b < 26:
                pixels[x, y] = (r, g, b, 0)
    return picture


def frost_tint(picture: Image.Image) -> Image.Image:
    """Apply a crisp icy-blue frost grade while preserving pixel shading and alpha."""
    out = picture.copy()
    pixels = out.load()
    for y in range(out.height):
        for x in range(out.width):
            r, g, b, a = pixels[x, y]
            if a == 0:
                continue
            nr = min(255, int(r * 0.68 + 10))
            ng = min(255, int(g * 1.06 + 18))
            nb = min(255, int(b * 1.28 + 32))
            pixels[x, y] = (nr, ng, nb, a)
    return out


def decode_img(pack: str, entry_suffix: str) -> list[tuple[Image.Image, int, int]]:
    npk_path = locate_npk(pack)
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
    sheet: Image.Image,
    row_idx: int,
    body_pack: str,
    body_entry: str,
    overlays: list[tuple[str, str]],
    *,
    apply_frost: bool = False,
) -> tuple[str, int]:
    body = decode_img(body_pack, body_entry)
    fx, fy = ground_of(body)
    layers = [body] + [decode_img(p, e) for p, e in overlays]
    count = min(COLS, max(len(layer) for layer in layers))
    for col in range(count):
        cell = Image.new("RGBA", (CELL_W, CELL_H), (0, 0, 0, 0))
        for layer in layers:
            if col >= len(layer):
                continue
            pic, x, y = layer[col]
            if apply_frost:
                pic = frost_tint(pic)
            ox = int(round(ANCHOR_X + x - fx))
            oy = int(round(ANCHOR_Y + y - fy))
            cell.alpha_composite(pic, (ox, oy))
        sheet.alpha_composite(cell, (col * CELL_W, row_idx * CELL_H))
    return body_entry, count


def main() -> int:
    sheet = Image.new("RGBA", (CELL_W * COLS, CELL_H * 3), (0, 0, 0, 0))

    specs = [
        (
            0,
            "kinolBoss",
            "sprite_monster_goblin.NPK",
            "goblin/whiteboss.img",
            [("sprite_monster_goblin_equipment.NPK", "goblin/equipment/weapon3-2.img")],
            False,
        ),
        (
            1,
            "tauVanguard",
            "sprite_monster_tau.NPK",
            "tau/body04.img",
            [
                ("sprite_monster_tau_equipment.NPK", "tau/equipment/hair01.img"),
                ("sprite_monster_tau_equipment.NPK", "tau/equipment/horn01.img"),
                ("sprite_monster_tau_equipment.NPK", "tau/equipment/armlet01.img"),
                ("sprite_monster_tau_equipment.NPK", "tau/equipment/weapon02.img"),
            ],
            False,
        ),
        (
            2,
            "frostGoblinChampion",
            "sprite_monster_goblin.NPK",
            "goblin/body7.img",
            [
                ("sprite_monster_goblin_equipment.NPK", "goblin/equipment/goblinbreastarmor.img"),
                ("sprite_monster_goblin_equipment.NPK", "goblin/equipment/weapon1-2.img"),
            ],
            True,
        ),
    ]

    for row_idx, label, bpack, bentry, overlays, frost in specs:
        entry, count = bake_row(sheet, row_idx, bpack, bentry, overlays, apply_frost=frost)
        print(f"row {row_idx} ({label:20s}): {entry} + {len(overlays)} overlay(s), {count}f")

    OUT.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(OUT)
    print(f"baked {OUT} ({sheet.width}x{sheet.height})")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
