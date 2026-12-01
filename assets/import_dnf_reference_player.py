#!/usr/bin/env python3
"""Bake the 1:1 reference-video Male Slayer sprite sheets for all 4 weapon states.

Outputs (all 13312x2640, 64x15 cells of 208x176, sharing the unified 60/70 reference avatar):
  - assets/slayer-reference.png  (unequipped default basic short sword: sswd0000b/c.img)
  - assets/slayer-katana.png     (katana `starterBlade` 生锈的铁剑: katana0000b/c.img)
  - assets/slayer-shortsword.png (shortsword `rustyBlade` 锈蚀短剑: sswd0006b/c.img)
  - assets/slayer-greatsword.png (greatsword `ironGreatsword` 精炼的铁剑: lswd0001b/c.img, matches lswd.img #0)
  - assets/normal-wave-body.png  (3456x320, 9 cells of 384x320)

Per ADR 0074 and Spec 0007, this matches the protagonist in both reference videos
(00001-幽暗密林.mp4 and 00002-幽暗密林深处.mp4):
  - Clean un-subclassed Male Slayer body (sm_body0000.img, no face mask,
    no Berserker red-eye/blood overlays)
  - Classic 60/70 DNF Male Slayer dramatic long spiky ivory-white hair fanning
    diagonally upward and back without headband (sm_hair12800a.img + back layer
    sm_hair12800d.img, matching the pre-2012 60/70 Slayer silhouette in both
    reference videos 1:1 across all 242 frames)
  - Sleeveless cream-white open vest with slate-teal trim and no blue
    shoulder spikes (sm_coat0000a.img with protruding spikes masked against
    the body silhouette and blue trim shifted to slate-teal)
  - Baggy medium slate-grey pants with warm gold-yellow side stripes and
    silver-grey waist belt/sash (sm_pants0000a/b.img recolored)
  - Heavy warm grey-brown/taupe boots with light grey cuffs
    (sm_shoes0000a/b.img recolored)
  - Per-weapon native .NPK weapon layers aligned to the unified reference body
"""
from __future__ import annotations

import argparse
from contextlib import contextmanager
from pathlib import Path

import numpy as np
from PIL import Image
from scipy import ndimage

import import_dnf_swordman as body

ROOT = Path(__file__).resolve().parents[1]

REFERENCE_LAYERS = [
    "hair_d",
    "weapon_b",
    "body",
    "shoes_b",
    "shoes",
    "pants_b",
    "pants",
    "coat",
    "hair",
    "weapon_c",
]


WEAPON_PRESETS: dict[str, tuple[str, str, str, str]] = {
    # weapon_kind -> (output filename, npk filename, weapon subdir/prefix, weapon id)
    # "none": unequipped weapon slot (0 stats), renders default basic .NPK short sword sswd0000
    "none": (
        "assets/slayer-reference.png",
        "sprite_character_swordman_equipment_weapon_sswd.NPK",
        "sswd",
        "0000",
    ),
    # "katana": silver curved katana with purple hilt (icon katana.img #0)
    "katana": (
        "assets/slayer-katana.png",
        "sprite_character_swordman_equipment_weapon_katana.NPK",
        "katana",
        "0000",
    ),
    # "shortsword": starterBlade 生锈的铁剑 / rustyBlade 锈蚀短剑 (icon sswd.img #0: rusty brown short sword)
    "shortsword": (
        "assets/slayer-shortsword.png",
        "sprite_character_swordman_equipment_weapon_sswd.NPK",
        "sswd",
        "0006",
    ),
    # "greatsword": ironGreatsword 精炼的铁剑 (Script_70.pvf mswd.equ variation (0,1) matching icon lswd.img #0: dark broad blade + olive-green X-guard)
    "greatsword": (
        "assets/slayer-greatsword.png",
        "sprite_character_swordman_equipment_weapon_mswd.NPK",
        "mswd",
        "0001",
    ),
}


def reference_packs(weapon: str = "none") -> dict[str, tuple[str, str]]:
    if weapon not in WEAPON_PRESETS:
        raise ValueError(f"Unknown weapon preset {weapon!r}; expected one of {tuple(WEAPON_PRESETS)}")
    avatar = body.AVATAR
    _out, npk_name, kind, wid = WEAPON_PRESETS[weapon]
    base = f"sprite/character/swordman/equipment/weapon/{kind}/{kind}{wid}"
    return {
        "hair_d": (
            "sprite_character_swordman_equipment_avatar_hair.NPK",
            f"{avatar}/hair/sm_hair12800d.img",
        ),
        "hair": (
            "sprite_character_swordman_equipment_avatar_hair.NPK",
            f"{avatar}/hair/sm_hair12800a.img",
        ),
        "weapon_b": (npk_name, f"{base}b.img"),
        "weapon_c": (npk_name, f"{base}c.img"),
    }


def recolor_hair_ivory_white(im: Image.Image | None) -> Image.Image | None:
    """Subtle warm-ivory lift on classic 60/70 sm_hair12800a/d to match reference video brightness."""
    if body.is_stub(im):
        return im
    arr = np.asarray(im, dtype=np.float32).copy()
    mask = arr[..., 3] > 0
    r, g, b = arr[..., 0], arr[..., 1], arr[..., 2]
    lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0

    # sm_hair12800a/d is already the exact pre-2012 long spiky hair (no headband),
    # with warm cream-white highlights and tan/brown roots. Lift midtones slightly
    # toward luminous warm ivory-white while keeping the dark umber outlines crisp.
    l2 = np.clip(lum ** 0.84, 0.0, 1.0)
    nr = np.clip(l2 * 255.0 + 6.0, 0, 255)
    ng = np.clip(l2 * 250.0 + 3.0, 0, 255)
    nb = np.clip(l2 * 232.0, 0, 255)
    dark = lum < 0.34
    nr = np.where(dark, r * 1.04, nr)
    ng = np.where(dark, g * 1.02, ng)
    nb = np.where(dark, b * 0.98, nb)
    arr[..., 0] = np.where(mask, np.clip(nr, 0, 255), r)
    arr[..., 1] = np.where(mask, np.clip(ng, 0, 255), g)
    arr[..., 2] = np.where(mask, np.clip(nb, 0, 255), b)
    return Image.fromarray(arr.astype(np.uint8), "RGBA")


def recolor_coat_vest(
    coat_im: Image.Image | None,
    cx: int,
    cy: int,
    body_im: Image.Image | None,
    bx: int,
    by: int,
) -> Image.Image | None:
    """Strip protruding blue shoulder spikes via body mask; recolor trim to slate-teal."""
    if body.is_stub(coat_im):
        return coat_im
    arr = np.asarray(coat_im, dtype=np.float32).copy()
    h, w = arr.shape[:2]
    body_mask = np.zeros((h, w), dtype=bool)
    if not body.is_stub(body_im):
        ba = np.asarray(body_im)[..., 3] > 24
        x0 = max(0, bx - cx)
        y0 = max(0, by - cy)
        x1 = min(w, bx + body_im.width - cx)
        y1 = min(h, by + body_im.height - cy)
        if x1 > x0 and y1 > y0:
            bx0 = x0 - (bx - cx)
            by0 = y0 - (by - cy)
            body_mask[y0:y1, x0:x1] = ba[by0 : by0 + (y1 - y0), bx0 : bx0 + (x1 - x0)]
        body_mask_dil = ndimage.binary_dilation(body_mask, iterations=1)
    else:
        body_mask_dil = np.ones((h, w), dtype=bool)

    a = arr[..., 3]
    r, g, b = arr[..., 0], arr[..., 1], arr[..., 2]
    opaque = a > 0
    is_blue = opaque & ((b - r) > 16) & ((b - g) > 4)
    protruding_blue = is_blue & (~body_mask_dil)
    protruding_dil = ndimage.binary_dilation(protruding_blue, iterations=2)
    remove = protruding_blue | (opaque & (~body_mask_dil) & protruding_dil)
    arr[..., 3] = np.where(remove, 0, a)

    keep = arr[..., 3] > 0
    lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0
    rem_blue = keep & ((b - r) > 12)
    nr = np.where(rem_blue, lum * 170.0 + 10.0, np.clip(r * 1.03 + 6.0, 0, 255))
    ng = np.where(rem_blue, lum * 188.0 + 12.0, np.clip(g * 1.01 + 4.0, 0, 255))
    nb = np.where(rem_blue, lum * 182.0 + 10.0, np.clip(b * 0.94, 0, 255))
    arr[..., 0] = np.where(keep, np.clip(nr, 0, 255), r)
    arr[..., 1] = np.where(keep, np.clip(ng, 0, 255), g)
    arr[..., 2] = np.where(keep, np.clip(nb, 0, 255), b)
    return Image.fromarray(arr.astype(np.uint8), "RGBA")


def recolor_pants_slate_gold(im: Image.Image | None) -> Image.Image | None:
    """Shift sm_pants0000 blue cloth -> medium slate-grey, leg stripes -> warm gold-yellow."""
    if body.is_stub(im):
        return im
    arr = np.asarray(im, dtype=np.float32).copy()
    h, _w = arr.shape[:2]
    mask = arr[..., 3] > 0
    r, g, b = arr[..., 0], arr[..., 1], arr[..., 2]
    lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0

    is_blue = mask & ((b - r) > 18) & ((b - g) > 4)
    is_teal = mask & ((g - r) > 15) & ((b - r) > 10) & (~is_blue)
    is_brown = mask & ((r - b) > 18) & (r < 175)
    ys = np.where(mask)[0]
    y_min, y_max = (ys.min(), ys.max()) if len(ys) else (0, h)
    y_grid = np.arange(h)[:, None]
    below_waist = y_grid > (y_min + 0.24 * (y_max - y_min))
    is_bright_stripe = mask & (~is_blue) & (~is_teal) & (~is_brown) & (lum > 0.52) & below_waist
    is_waist_sash = mask & (~is_blue) & (~is_teal) & (~is_brown) & (lum > 0.45) & (~below_waist)

    nr, ng, nb = r.copy(), g.copy(), b.copy()

    l_cloth = np.clip(lum ** 0.88, 0.0, 1.0)
    nr = np.where(is_blue, l_cloth * 222.0 + 12.0, nr)
    ng = np.where(is_blue, l_cloth * 230.0 + 14.0, ng)
    nb = np.where(is_blue, l_cloth * 246.0 + 16.0, nb)

    nr = np.where(is_teal, lum * 215.0 + 12.0, nr)
    ng = np.where(is_teal, lum * 208.0 + 10.0, ng)
    nb = np.where(is_teal, lum * 198.0 + 8.0, nb)

    nr = np.where(is_brown, lum * 185.0, nr)
    ng = np.where(is_brown, lum * 185.0, ng)
    nb = np.where(is_brown, lum * 195.0, nb)

    nr = np.where(is_bright_stripe, np.clip(lum * 255.0 + 10.0, 0, 255), nr)
    ng = np.where(is_bright_stripe, np.clip(lum * 230.0, 0, 255), ng)
    nb = np.where(is_bright_stripe, np.clip(lum * 120.0, 0, 255), nb)

    nr = np.where(is_waist_sash, lum * 235.0, nr)
    ng = np.where(is_waist_sash, lum * 232.0, ng)
    nb = np.where(is_waist_sash, lum * 224.0, nb)

    arr[..., 0] = np.where(mask, np.clip(nr, 0, 255), r)
    arr[..., 1] = np.where(mask, np.clip(ng, 0, 255), g)
    arr[..., 2] = np.where(mask, np.clip(nb, 0, 255), b)
    return Image.fromarray(arr.astype(np.uint8), "RGBA")


def recolor_shoes_taupe(im: Image.Image | None) -> Image.Image | None:
    """Shift sm_shoes0000 blue/teal boots -> warm grey-brown/taupe boots."""
    if body.is_stub(im):
        return im
    arr = np.asarray(im, dtype=np.float32).copy()
    mask = arr[..., 3] > 0
    r, g, b = arr[..., 0], arr[..., 1], arr[..., 2]
    lum = (0.299 * r + 0.587 * g + 0.114 * b) / 255.0
    is_blue = mask & ((b - r) > 12)
    is_teal = mask & ((g - r) > 12) & (~is_blue)
    nr = np.where(is_blue | is_teal, lum * 212.0 + 8.0, lum * 228.0 + 4.0)
    ng = np.where(is_blue | is_teal, lum * 200.0 + 6.0, lum * 220.0 + 4.0)
    nb = np.where(is_blue | is_teal, lum * 192.0 + 4.0, lum * 214.0 + 2.0)
    dark = lum < 0.22
    nr = np.where(dark, r * 0.9, nr)
    ng = np.where(dark, g * 0.9, ng)
    nb = np.where(dark, b * 0.9, nb)
    arr[..., 0] = np.where(mask, np.clip(nr, 0, 255), r)
    arr[..., 1] = np.where(mask, np.clip(ng, 0, 255), g)
    arr[..., 2] = np.where(mask, np.clip(nb, 0, 255), b)
    return Image.fromarray(arr.astype(np.uint8), "RGBA")


class ReferenceDecoder(body.Decoder):
    """Decoder that applies the reference-video avatar palette & silhouette cleanup."""

    def __init__(self, client: Path, force: bool = False):
        super().__init__(client, force)
        self._body_frames: list[tuple[Image.Image | None, int, int]] | None = None

    def frames(self, key: str):
        raw_frames = super().frames(key)
        if key == "body":
            self._body_frames = raw_frames
            return raw_frames
        if key in ("hair", "hair_d"):
            return [(recolor_hair_ivory_white(im), x, y) for im, x, y in raw_frames]
        if key in ("pants", "pants_b"):
            return [(recolor_pants_slate_gold(im), x, y) for im, x, y in raw_frames]
        if key in ("shoes", "shoes_b"):
            return [(recolor_shoes_taupe(im), x, y) for im, x, y in raw_frames]
        if key == "coat":
            if self._body_frames is None:
                self._body_frames = super().frames("body")
            out = []
            for idx, (im, x, y) in enumerate(raw_frames):
                if idx < len(self._body_frames):
                    bim, bx, by = self._body_frames[idx]
                else:
                    bim, bx, by = None, 0, 0
                out.append((recolor_coat_vest(im, x, y, bim, bx, by), x, y))
            return out
        return raw_frames


@contextmanager
def reference_avatar_profile(weapon: str = "none"):
    overrides = reference_packs(weapon)
    saved_packs = {k: body.PACKS[k] for k in overrides if k in body.PACKS}
    added_packs = [k for k in overrides if k not in body.PACKS]
    saved_layers = list(body.LAYERS)
    saved_overlays = list(body.OVERLAYS)
    saved_decoder = body.Decoder
    body.PACKS.update(overrides)
    body.LAYERS[:] = REFERENCE_LAYERS
    body.OVERLAYS[:] = []
    body.Decoder = ReferenceDecoder
    try:
        yield
    finally:
        for k in added_packs:
            body.PACKS.pop(k, None)
        body.PACKS.update(saved_packs)
        body.LAYERS[:] = saved_layers
        body.OVERLAYS[:] = saved_overlays
        body.Decoder = saved_decoder


def native_wave_body(client: Path, force: bool = False, weapon: str = "none") -> Image.Image:
    with reference_avatar_profile(weapon):
        decoder = ReferenceDecoder(client, force)
        layers = [(key, decoder.frames(key)) for key in body.LAYERS]
        overlays = []
        sheet = Image.new("RGBA", (9 * 384, 320))
        for col, index in enumerate(range(42, 51)):
            pic, x, y, _ = body.composed_frame(layers, overlays, index)
            px, py = x - 232 + 160, y - 333 + 240
            if px < 0 or py < 0 or px + pic.width > 384 or py + pic.height > 320:
                raise ValueError(f"Native reference wave body {index} would be clipped")
            sheet.alpha_composite(pic, (col * 384 + px, py))
        return sheet


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--client", type=Path, default=Path("/mnt/c/dnf/地下城与勇士"))
    parser.add_argument("--force", action="store_true", help="re-extract .img files from client")
    parser.add_argument(
        "--weapons",
        nargs="+",
        choices=tuple(WEAPON_PRESETS.keys()),
        default=list(WEAPON_PRESETS.keys()),
        help="weapon presets to bake (default: all 4 presets)",
    )
    args = parser.parse_args()
    for weapon in args.weapons:
        out_rel, _npk, kind, wid = WEAPON_PRESETS[weapon]
        with reference_avatar_profile(weapon):
            sheet = body.build(args.client, args.force)
        out_path = ROOT / out_rel
        sheet.save(out_path)
        print(
            f"Baked reference Slayer [{weapon} -> {kind}{wid}]: "
            f"{out_rel} ({sheet.width}x{sheet.height})"
        )
    if "none" in args.weapons:
        native_wave_body(args.client, args.force, weapon="none").save(
            ROOT / "assets/normal-wave-body.png"
        )
        print("Baked assets/normal-wave-body.png (3456x320)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
