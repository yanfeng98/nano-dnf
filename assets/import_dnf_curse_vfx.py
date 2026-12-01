#!/usr/bin/env python3
"""Bake native client .NPK curse status sigil into `assets/curse-vfx.png`.

Extracts `sprite_common_activestatus.NPK :: sprite/common/activestatus/curse.img`
preserving its exact native RGBA pixels and alpha channel (dark purple-black sigil;
do NOT run black-keying because the sigil ink itself is dark purple-black).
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
OUT = ROOT / "assets" / "curse-vfx.png"


def locate_npk(client: pathlib.Path, filename: str) -> pathlib.Path:
    for subdir in ("ImagePacks2_70", "ImagePacks2"):
        candidate = client / subdir / filename
        if candidate.exists():
            return candidate
    raise SystemExit(f"missing {filename} in {client}/ImagePacks2_70 or ImagePacks2")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--client",
        type=pathlib.Path,
        default=DEFAULT_CLIENT,
        help="Path to local DNF client root directory",
    )
    args = parser.parse_args()

    npk_path = locate_npk(args.client, "sprite_common_activestatus.NPK")
    with open(npk_path, "rb") as f:
        npk = NPK.open(f)
        npk.load_all()
        item = next(
            (
                e
                for e in npk.files
                if e.name.replace("\\", "/").lower().endswith("activestatus/curse.img")
            ),
            None,
        )
    if item is None:
        raise SystemExit("activestatus/curse.img not found in sprite_common_activestatus.NPK")

    img = IMGFactory.open(io.BytesIO(item.data))
    frame = img.build(img.images[0]).convert("RGBA")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    frame.save(OUT, optimize=True)
    print(f"baked {OUT} ({frame.width}x{frame.height}) from {npk_path.name}::{item.name}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
