#!/usr/bin/env python3
"""Bake the brown throwing captain (`投掷十夫长`) with its native stone basket.

Script_70.pvf + `00006-猛毒雷鸣废墟.mp4`:
  - body: `sprite_monster_goblin.NPK :: sprite/monster/goblin/body6.img`
  - back layer: `sprite_monster_goblin_equipment.NPK :: sprite/monster/goblin/equipment/acc2.img` (stone basket)
  - front layers: `sprite_monster_goblin_equipment.NPK :: bcc1-2.img` (waist beads / ankle wraps)
                  and `tcc1.img` (gold wrist bracers / chest strap)
  - MonsterFace #6 (`PORTRAITS.throwerElite`).
"""

from __future__ import annotations

import argparse
import hashlib
import io
import json
from pathlib import Path
from PIL import Image
from pydnfex.img.version import IMGFactory
from pydnfex.npk import NPK

from import_dnf_monsters import ground_of, key_black, offset_of

ROOT = Path(__file__).resolve().parents[1]

BACK_LAYERS = [
    ("sprite_monster_goblin_equipment.NPK", "sprite/monster/goblin/equipment/acc2.img"),
]
FRONT_LAYERS = [
    ("sprite_monster_goblin_equipment.NPK", "sprite/monster/goblin/equipment/bcc1-2.img"),
    ("sprite_monster_goblin_equipment.NPK", "sprite/monster/goblin/equipment/tcc1.img"),
]


def load_img_frames(client: Path, pack: str, entry: str) -> list[tuple[Image.Image, int, int]]:
    for folder in ("ImagePacks2_70", "ImagePacks2"):
        candidate = client / folder / pack
        if not candidate.exists():
            continue
        with candidate.open("rb") as f:
            npk = NPK.open(f)
            for item in npk.files:
                if item.name.replace("\\", "/").lower() == entry.lower():
                    obj = IMGFactory.open(io.BytesIO(item.data))
                    frames: list[tuple[Image.Image, int, int]] = []
                    for im in obj.images:
                        while type(im).__name__ == "ImageLink":
                            im = obj.images[im.index]
                        x, y = offset_of(im)
                        frames.append((key_black(obj.build(im).convert("RGBA")), x, y))
                    return frames
    raise SystemExit(f"{entry} not found in {pack}")


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--client", type=Path, default=Path("/mnt/c/dnf/地下城与勇士"))
    p.add_argument("--out", type=Path, default=ROOT / "assets/thrower-reference.png")
    a = p.parse_args()

    pack = "sprite_monster_goblin.NPK"
    entry = "sprite/monster/goblin/body6.img"
    body = load_img_frames(a.client, pack, entry)
    back = [load_img_frames(a.client, bp, be) for bp, be in BACK_LAYERS]
    front = [load_img_frames(a.client, fp, fe) for fp, fe in FRONT_LAYERS]
    layers = back + [body] + front

    foot = ground_of(body)
    cw, ch = 360, 420
    ax, ay = 180, 260
    sheet = Image.new("RGBA", (cw * len(body), ch))
    proof = []
    for i, (body_im, bx, by) in enumerate(body):
        cell = Image.new("RGBA", (cw, ch), (0, 0, 0, 0))
        for layer in layers:
            if i >= len(layer):
                continue
            im, x, y = layer[i]
            paste = (round(ax + x - foot[0]), round(ay + y - foot[1]))
            cell.alpha_composite(im, paste)
        sheet.paste(cell, (i * cw, 0))
        proof.append(
            {
                "frame": i,
                "rect": [i * cw, 0, cw, ch],
                "source_size": list(body_im.size),
                "native_xy": [bx, by],
                "cell_rgba_sha256": hashlib.sha256(cell.tobytes()).hexdigest(),
            }
        )
    a.out.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(a.out)
    bbox = body[0][0].getbbox()
    stand_h = (bbox[3] - bbox[1]) if bbox else body[0][0].height
    print(
        json.dumps(
            {
                "pack": pack,
                "entry": entry,
                "back_layers": [e for _, e in BACK_LAYERS],
                "front_layers": [e for _, e in FRONT_LAYERS],
                "sheet": list(sheet.size),
                "cell": [cw, ch],
                "anchor": [ax, ay],
                "native_ground": list(foot),
                "stand": stand_h,
                "frames": len(proof),
            },
            indent=2,
        )
    )


if __name__ == "__main__":
    main()
