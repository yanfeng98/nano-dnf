#!/usr/bin/env python3
"""Bake authentic DNF 60/70 combat & boss VFX sprites (`assets/combat-vfx.png`).

All sprites are extracted 100% from native `.NPK` archives:
  - `sprite_common_commoneffect.NPK`:
      * `exclamation.img` (3 frames)  -> bomber goblin `!` warning
      * `blast1.img` (8 sampled)      -> bomber goblin self-destruct explosion
  - `sprite_character_mage_effect_thunderstrike.NPK`:
      * `magic.img` (1 frame)         -> Kinol lightning ground telegraph circle
      * `wave.img` (3 frames)         -> Kinol lightning impact shockwave
  - `sprite_common_activestatus.NPK`:
      * `stun1.img` (up to 6 frames)  -> Tau Beast roar stun stars
      * `curse.img` (up to 6 frames)  -> Kurogaru curse aura
"""

from __future__ import annotations

import io
import json
import pathlib
from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT_PNG = ROOT / "assets" / "combat-vfx.png"
OUT_JSON = ROOT / "assets" / "dnf_src" / "combat-vfx.json"
RENDER_TABLES = ROOT / "rust" / "render-rs" / "src" / "tables.json"


def locate_npk(name: str) -> pathlib.Path:
    for sub in ("ImagePacks2_70", "ImagePacks2"):
        p = CLIENT / sub / name
        if p.exists():
            return p
    raise SystemExit(f"missing {name}")


def black_bg_to_alpha(im: Image.Image) -> Image.Image:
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
                (min(255, (r * 255) // a), min(255, (g * 255) // a), min(255, (b * 255) // a), a)
            )
    out = Image.new("RGBA", rgba.size)
    out.putdata(out_data)
    return out


def extract_frames(npk_name: str, entry_suffix: str, max_frames: int, convert_black: bool = True) -> list[Image.Image]:
    p = locate_npk(npk_name)
    with open(p, "rb") as f:
        npk = NPK.open(f)
        npk.load_all()
        target = next((e for e in npk.files if e.name.lower().endswith(entry_suffix.lower())), None)
        if target is None:
            raise SystemExit(f"missing {entry_suffix} in {npk_name}")
        img = IMGFactory.open(io.BytesIO(target.data))
        n = len(img.images)
        if n <= max_frames:
            indices = list(range(n))
        else:
            indices = [int(i * (n - 1) / (max_frames - 1)) for i in range(max_frames)]
        out = []
        for idx in indices:
            pil = img.build(img.images[idx]).convert("RGBA")
            if convert_black:
                pil = black_bg_to_alpha(pil)
            bb = pil.getbbox()
            if bb:
                pil = pil.crop(bb)
            if pil.width > 0 and pil.height > 0:
                out.append(pil)
        return out


def main() -> int:
    groups: list[tuple[str, list[Image.Image]]] = [
        ("exclamation", extract_frames("sprite_common_commoneffect.NPK", "exclamation.img", 3, False)),
        ("blast", extract_frames("sprite_common_commoneffect.NPK", "blast1.img", 8, True)),
        ("thunderMagic", extract_frames("sprite_character_mage_effect_thunderstrike.NPK", "magic.img", 1, True)),
        ("thunderWave", extract_frames("sprite_character_mage_effect_thunderstrike.NPK", "wave.img", 3, True)),
        ("stun", extract_frames("sprite_common_activestatus.NPK", "stun1.img", 6, False)),
        ("curse", extract_frames("sprite_common_activestatus.NPK", "curse.img", 6, True)),
    ]

    pieces: list[tuple[str, int, Image.Image]] = []
    for gname, frames in groups:
        for i, im in enumerate(frames):
            pieces.append((gname, i, im))

    pad = 2
    max_w = 1024
    ordered = sorted(pieces, key=lambda kv: (-kv[2].height, -kv[2].width, kv[0], kv[1]))
    x, y, row_h, used_w = pad, pad, 0, 0
    placed: list[tuple[str, int, Image.Image, int, int]] = []
    for gname, idx, im in ordered:
        if x + im.width + pad > max_w:
            y += row_h + pad
            x = pad
            row_h = 0
        placed.append((gname, idx, im, x, y))
        used_w = max(used_w, x + im.width + pad)
        row_h = max(row_h, im.height)
        x += im.width + pad
    total_h = y + row_h + pad
    atlas = Image.new("RGBA", (used_w, total_h), (0, 0, 0, 0))
    meta: dict[str, list[list[int]]] = {g: [] for g, _ in groups}
    temp: dict[tuple[str, int], list[int]] = {}
    for gname, idx, im, px, py in placed:
        atlas.alpha_composite(im, (px, py))
        temp[(gname, idx)] = [px, py, im.width, im.height]
    for gname, frames in groups:
        for i in range(len(frames)):
            meta[gname].append(temp[(gname, i)])

    OUT_PNG.parent.mkdir(parents=True, exist_ok=True)
    OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
    atlas.save(OUT_PNG, optimize=True)
    OUT_JSON.write_text(json.dumps(meta, indent=2, sort_keys=True) + "\n")

    tables = json.loads(RENDER_TABLES.read_text())
    tables["COMBAT_VFX"] = meta
    RENDER_TABLES.write_text(json.dumps(tables, ensure_ascii=False, indent=2) + "\n")

    print(f"baked {OUT_PNG} ({atlas.width}x{atlas.height}) -> { {k: len(v) for k, v in meta.items()} }")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
