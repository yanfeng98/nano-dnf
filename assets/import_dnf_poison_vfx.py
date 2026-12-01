#!/usr/bin/env python3
"""Bake authentic DNF 60/70 player poison status bubble VFX.

Extracts from `sprite_common_activestatus.NPK`:
- `poison1.img` (6 frames: poison bubbles & puffs)
- `poison2.img` (4 frames: secondary poison bubbles)

Outputs `assets/poison-vfx.png` and `assets/dnf_src/poison-vfx.json`.
"""

from __future__ import annotations

import argparse
import io
import json
import pathlib
import sys

from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from import_dnf_scene import shelf_pack  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "poison-vfx.png"
META = ROOT / "assets" / "dnf_src" / "poison-vfx.json"


def load_npk(client: pathlib.Path, name: str) -> dict[str, bytes]:
    client_dirs = [client / "ImagePacks2_70", client / "ImagePacks2"]
    for client_dir in client_dirs:
        p = client_dir / name
        if p.exists():
            with open(p, "rb") as f:
                npk = NPK.open(f)
                npk.load_all()
                return {e.name.replace("\\", "/").split("/")[-1].lower(): e.data for e in npk.files}
    raise FileNotFoundError(f"Could not locate {name} in {client_dirs}")


def extract_frames(npk_files: dict[str, bytes], img_name: str, prefix: str) -> list[tuple[str, Image.Image]]:
    img = IMGFactory.open(io.BytesIO(npk_files[img_name]))
    out: list[tuple[str, Image.Image]] = []
    for idx, entry in enumerate(img.images):
        im = img.build(entry).convert("RGBA")
        bb = im.getbbox()
        if bb:
            im = im.crop(bb)
        out.append((f"{prefix}_{idx}", im))
    return out


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--client",
        type=pathlib.Path,
        default=DEFAULT_CLIENT,
        help="Path to local DNF client root directory",
    )
    args = parser.parse_args()

    act = load_npk(args.client, "sprite_common_activestatus.NPK")

    art: list[tuple[str, Image.Image]] = []
    art.extend(extract_frames(act, "poison1.img", "poison1"))
    art.extend(extract_frames(act, "poison2.img", "poison2"))

    width = 256
    spots, height = shelf_pack([(im.width, im.height) for _, im in art], width)
    sheet = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    rects: dict[str, list[int]] = {}
    for (name, im), (x, y, w, h) in zip(art, spots):
        sheet.alpha_composite(im, (x, y))
        rects[name] = [x, y, w, h]

    sheet.save(OUT)
    META.parent.mkdir(parents=True, exist_ok=True)
    META.write_text(json.dumps({"sheet": [sheet.width, sheet.height], "rects": rects}, indent=2) + "\n")
    print(f"poison-vfx: {len(art)} frames -> {OUT} ({sheet.width}x{sheet.height})")
    for k, r in rects.items():
        print(f"  {k:16s}: {r}")


if __name__ == "__main__":
    main()
