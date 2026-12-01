#!/usr/bin/env python3
"""Bake unified native 5-layer Gran-Floris pathgate atlas (`assets/granfloris-gates.png`).

Covers:
  - `set02_normal` (Mirkwood / Mirkwood Deep normal gates: mat 02, light 01, bush 02)
  - `set02_boss`   (Mirkwood / Mirkwood Deep boss gates:   mat 06, light 02, bush 02)
  - `set03_normal` (Sunderland normal gates:               mat 03, light 01, bush 03)
  - `set03_boss`   (Sunderland boss gates:                 mat 07, light 02, bush 03)

Each set contains W / E / N / S directions with native `.ani` offsets + `.img` frame
origins directly from `Script.pvf` + `sprite_map_pathgate.NPK`.
"""

from __future__ import annotations

import io
import json
import pathlib
import sys
from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

ROOT = pathlib.Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "scripts"))
from client_animation import parse_animation
from client_pvf import PvfArchive

CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT_PNG = ROOT / "assets" / "granfloris-gates.png"
OUT_JSON = ROOT / "assets" / "dnf_src" / "granfloris-gates.json"
RENDER_TABLES = ROOT / "rust" / "render-rs" / "src" / "tables.json"

DIR_ANIS: dict[str, dict[str, str]] = {
    "W": {
        "under": "granflorisleftu1.ani",
        "frame": "granflorisleftgate.ani",
        "door": "granflorisleftclosedoor.ani",
        "light": "granflorisleftlight.ani",
        "over": "granflorislefto1.ani",
    },
    "E": {
        "under": "granflorisrightwallu1.ani",
        "frame": "granflorisrightgate.ani",
        "door": "granflorisrightclosedoor.ani",
        "light": "granflorisrightlight.ani",
        "over": "granflorisrighto1.ani",
    },
    "N": {
        "under": "granflorisupu1.ani",
        "frame": "granflorisupgate.ani",
        "door": "granflorisupclosedoor.ani",
        "light": "granflorisuplight.ani",
    },
    "S": {
        "frame": "granflorisdowngate.ani",
        "door": "granflorisdownclosedoor.ani",
        "light": "granflorisdownlight.ani",
    },
}

VARIANTS: list[tuple[str, str, str, str]] = [
    # (variant_key, frame_door_mat, light_mat, bush_mat)
    ("set02_normal", "02", "01", "02"),
    ("set02_boss", "06", "02", "02"),
    ("set03_normal", "03", "01", "03"),
    ("set03_boss", "07", "02", "03"),
]


def locate_npk(name: str) -> pathlib.Path:
    for sub in ("ImagePacks2_70", "ImagePacks2"):
        p = CLIENT / sub / name
        if p.exists():
            return p
    raise SystemExit(f"missing {name}")


def main() -> int:
    npk_path = locate_npk("sprite_map_pathgate.NPK")
    with open(npk_path, "rb") as nf:
        npk = NPK.open(nf)
        npk.load_all()
        npk_map = {e.name.lower(): e.data for e in npk.files}

    # Cache unique decoded (image_path, frame_idx, flip_x) -> (Image, (ox, oy))
    unique_imgs: dict[tuple[str, int, bool], tuple[Image.Image, tuple[int, int]]] = {}
    meta: dict[str, dict[str, dict[str, dict[str, list[float]]]]] = {}

    with PvfArchive(CLIENT / "Script.pvf") as pvf:
        ani_cache: dict[str, dict] = {}
        for d, parts in DIR_ANIS.items():
            for part_name, ani_file in parts.items():
                entry = f"passiveobject/mapobject/pathgate/act1/animation/{ani_file}"
                ani_cache[ani_file] = parse_animation(pvf.read(entry), include_image=True)

    # First pass: decode all unique pieces
    raw_refs: list[tuple[str, str, str, tuple[str, int, bool], list[float]]] = []
    for variant, mat, light_mat, bush_mat in VARIANTS:
        meta[variant] = {}
        for d, parts in DIR_ANIS.items():
            meta[variant][d] = {}
            for part_name, ani_file in parts.items():
                ani = ani_cache[ani_file]
                f = ani["frames"][0]
                sx, sy = dict(f["props"]).get(7, [1, 1])
                flip_x = sx < 0
                if part_name == "light":
                    m = light_mat
                elif part_name in ("under", "over"):
                    m = bush_mat
                else:
                    m = mat
                img_path = "sprite/" + ani["paths"][f["image"]].replace("%d%d", m).lower()
                frame_idx = int(f["frame"])
                key = (img_path, frame_idx, flip_x)
                if key not in unique_imgs:
                    data = npk_map.get(img_path)
                    if data is None:
                        raise SystemExit(f"missing {img_path} in {npk_path}")
                    img_obj = IMGFactory.open(io.BytesIO(data))
                    fr = img_obj.images[min(frame_idx, len(img_obj.images) - 1)]
                    pic = img_obj.build(fr).convert("RGBA")
                    ox, oy = int(fr.x), int(fr.y)
                    if flip_x:
                        pic = pic.transpose(Image.Transpose.FLIP_LEFT_RIGHT)
                    unique_imgs[key] = (pic, (ox, oy))
                pic, (ox, oy) = unique_imgs[key]
                dx = (f["xy"][0] + ox) * sx + (-pic.width if flip_x else 0)
                dy = f["xy"][1] + oy
                raw_refs.append((variant, d, part_name, key, [float(dx), float(dy)]))

    # Shelf-pack all unique images
    pad = 2
    max_w = 2048
    ordered = sorted(
        unique_imgs.items(),
        key=lambda kv: (-kv[1][0].height, -kv[1][0].width, kv[0]),
    )
    x, y, row_h, used_w = pad, pad, 0, 0
    placements: dict[tuple[str, int, bool], tuple[int, int, int, int]] = {}
    for key, (pic, _) in ordered:
        if x + pic.width + pad > max_w:
            y += row_h + pad
            x = pad
            row_h = 0
        placements[key] = (x, y, pic.width, pic.height)
        used_w = max(used_w, x + pic.width + pad)
        row_h = max(row_h, pic.height)
        x += pic.width + pad
    total_h = y + row_h + pad
    atlas = Image.new("RGBA", (used_w, total_h), (0, 0, 0, 0))
    for key, (px, py, pw, ph) in placements.items():
        atlas.alpha_composite(unique_imgs[key][0], (px, py))

    OUT_PNG.parent.mkdir(parents=True, exist_ok=True)
    OUT_JSON.parent.mkdir(parents=True, exist_ok=True)
    atlas.save(OUT_PNG, optimize=True)

    for variant, d, part_name, key, offset in raw_refs:
        px, py, pw, ph = placements[key]
        meta[variant][d][part_name] = {
            "rect": [px, py, pw, ph],
            "offset": offset,
        }

    OUT_JSON.write_text(json.dumps(meta, indent=2, sort_keys=True) + "\n")

    # Sync GRANFLORIS_GATES into rust/render-rs/src/tables.json
    tables = json.loads(RENDER_TABLES.read_text())
    tables["GRANFLORIS_GATES"] = meta
    RENDER_TABLES.write_text(json.dumps(tables, ensure_ascii=False, indent=2) + "\n")

    print(
        f"baked {OUT_PNG} ({atlas.width}x{atlas.height}), "
        f"{len(unique_imgs)} unique pieces across {len(VARIANTS)} sets -> {OUT_JSON}"
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
