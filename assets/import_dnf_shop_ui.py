#!/usr/bin/env python3
"""Bake native 60/70 dark-blue shop/inventory chrome and gloved cursors from DNF .NPK.

Extracts directly from local client ImagePacks2_70:
- Gloved pointer / sell / repair / buy cursors:
  sprite_interface_newstyle_windows.NPK :: sprite/interface/newstyle/windows/cursor.img
- Dark-blue 9-slice window frame, 3-slice title bar, blue buttons, dark-blue tabs, gold X:
  sprite_interface.NPK :: sprite/interface/windowcommon.img
- Top-left circular medallions (bag + shop scroll):
  sprite_interface2_window_title_accessory.NPK :: sprite/interface2/window_title_accessory/window_title_accessory.img
- Newstyle inventory interior (arch backdrop, magic circle, equip sockets, weight bar, currency bar):
  sprite_interface_newstyle_windows_inventory.NPK :: sprite/interface/newstyle/windows/inventory/inventory.img

Usage:
    python3 assets/import_dnf_shop_ui.py
    python3 assets/import_dnf_shop_ui.py --table
"""

from __future__ import annotations

import argparse
import json
import pathlib
import sys

from PIL import Image

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from import_dnf_scene import decode_at, shelf_pack  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parent.parent
DEFAULT_CLIENT = pathlib.Path("/mnt/c/dnf/地下城与勇士")
OUT = ROOT / "assets" / "shop-ui.png"
META = ROOT / "assets" / "dnf_src" / "shop-ui.json"

WIN_COMMON = "sprite_interface.NPK"
WIN_COMMON_IMG = "sprite/interface/windowcommon.img"
CURSOR_PACK = "sprite_interface_newstyle_windows.NPK"
CURSOR_IMG = "sprite/interface/newstyle/windows/cursor.img"
TITLE_ACC_PACK = "sprite_interface2_window_title_accessory.NPK"
TITLE_ACC_IMG = "sprite/interface2/window_title_accessory/window_title_accessory.img"
INV_PACK = "sprite_interface_newstyle_windows_inventory.NPK"
INV_IMG = "sprite/interface/newstyle/windows/inventory/inventory.img"

# (name, pack, entry, frame, note)
PIECES = [
    # Native gloved / action cursors
    ("cursor_normal", CURSOR_PACK, CURSOR_IMG, 0, "原生手套默认指针 32x32"),
    ("cursor_buy", CURSOR_PACK, CURSOR_IMG, 2, "原生手套购买光标 39x28"),
    ("cursor_sell", CURSOR_PACK, CURSOR_IMG, 10, "原生手套出售光标 39x28"),
    ("cursor_repair", CURSOR_PACK, CURSOR_IMG, 14, "原生锤子修理光标 34x30"),
    # Dark-blue 9-slice window frame
    ("win_tl", WIN_COMMON, WIN_COMMON_IMG, 0, "深蓝窗框左上角"),
    ("win_t", WIN_COMMON, WIN_COMMON_IMG, 1, "深蓝窗框上边"),
    ("win_tr", WIN_COMMON, WIN_COMMON_IMG, 2, "深蓝窗框右上角"),
    ("win_l", WIN_COMMON, WIN_COMMON_IMG, 3, "深蓝窗框左边"),
    ("win_c", WIN_COMMON, WIN_COMMON_IMG, 4, "深蓝窗框底色"),
    ("win_r", WIN_COMMON, WIN_COMMON_IMG, 5, "深蓝窗框右边"),
    ("win_bl", WIN_COMMON, WIN_COMMON_IMG, 6, "深蓝窗框左下角"),
    ("win_b", WIN_COMMON, WIN_COMMON_IMG, 7, "深蓝窗框下边"),
    ("win_br", WIN_COMMON, WIN_COMMON_IMG, 8, "深蓝窗框右下角"),
    # 3-slice title bar
    ("title_l", WIN_COMMON, WIN_COMMON_IMG, 9, "深蓝标题栏左"),
    ("title_m", WIN_COMMON, WIN_COMMON_IMG, 10, "深蓝标题栏中"),
    ("title_r", WIN_COMMON, WIN_COMMON_IMG, 11, "深蓝标题栏右"),
    # Native blue buttons
    ("btn_norm", WIN_COMMON, WIN_COMMON_IMG, 12, "原生蓝色按钮常态 56x23"),
    ("btn_hover", WIN_COMMON, WIN_COMMON_IMG, 13, "原生蓝色按钮悬停 56x23"),
    ("btn_down", WIN_COMMON, WIN_COMMON_IMG, 14, "原生蓝色按钮激活 56x23"),
    ("btn_wide_norm", WIN_COMMON, WIN_COMMON_IMG, 90, "原生宽蓝色按钮常态 77x23"),
    ("btn_wide_hover", WIN_COMMON, WIN_COMMON_IMG, 91, "原生宽蓝色按钮悬停 77x23"),
    ("btn_wide_down", WIN_COMMON, WIN_COMMON_IMG, 92, "原生宽蓝色按钮激活 77x23"),
    # Native scrollbar arrows
    ("scroll_up", WIN_COMMON, WIN_COMMON_IMG, 16, "原生滚动条上箭头 9x13"),
    ("scroll_down", WIN_COMMON, WIN_COMMON_IMG, 22, "原生滚动条下箭头 9x13"),
    # Native dark-blue tabs
    ("tab_off", WIN_COMMON, WIN_COMMON_IMG, 29, "原生分页未选中 60x20"),
    ("tab_hover", WIN_COMMON, WIN_COMMON_IMG, 30, "原生分页悬停 60x20"),
    ("tab_on", WIN_COMMON, WIN_COMMON_IMG, 31, "原生分页选中 60x21"),
    # Close X
    ("close_off", WIN_COMMON, WIN_COMMON_IMG, 42, "金色关闭X常态 10x9"),
    ("close_hover", WIN_COMMON, WIN_COMMON_IMG, 43, "金色关闭X悬停 10x9"),
    # Circular title medallions
    ("medallion_bag", TITLE_ACC_PACK, TITLE_ACC_IMG, 0, "装备栏左上角背包徽章 30x30"),
    ("medallion_shop", TITLE_ACC_PACK, TITLE_ACC_IMG, 15, "商店左上角卷轴徽章 30x30"),
    # Newstyle inventory interior pieces
    ("inv_arch_bg", INV_PACK, INV_IMG, 0, "装备栏角色背景拱门 246x140"),
    ("weight_fill", INV_PACK, INV_IMG, 1, "重量条红色填充 149x8"),
    ("weight_track", INV_PACK, INV_IMG, 2, "重量条暗底轨道 151x10"),
    ("icon_cera", INV_PACK, INV_IMG, 3, "点券图标 23x23"),
    ("icon_gold", INV_PACK, INV_IMG, 7, "金币钱袋图标 23x23"),
    ("currency_bar", INV_PACK, INV_IMG, 13, "底部复活币/胜点货币栏 246x49"),
    ("magic_circle", INV_PACK, INV_IMG, 18, "装备栏青色魔法阵 109x45"),
    ("equip_sockets", INV_PACK, INV_IMG, 21, "原生10格装备槽位框 242x100"),
]


def resolve_pack(client: pathlib.Path, pack: str) -> str:
    if (client / "ImagePacks2_70" / pack).exists():
        return "../ImagePacks2_70/" + pack
    return pack


def main() -> None:
    ap = argparse.ArgumentParser()
    ap.add_argument("--client", type=pathlib.Path, default=DEFAULT_CLIENT)
    ap.add_argument("--table", action="store_true")
    args = ap.parse_args()

    art = []
    meta_pieces = {}
    for name, pack, entry, frame, note in PIECES:
        src_pack = resolve_pack(args.client, pack)
        picture, offset = decode_at(args.client, src_pack, entry, frame)
        art.append((name, picture))
        meta_pieces[name] = {
            "pack": src_pack,
            "entry": entry,
            "frame": frame,
            "size": list(picture.size),
            "offset": list(offset),
            "note": note,
        }

    width = 512
    spots, height = shelf_pack([(p.width, p.height) for _, p in art], width)
    sheet = Image.new("RGBA", (width, height), (0, 0, 0, 0))
    rects = {}
    for (name, picture), (x, y, w, h) in zip(art, spots):
        sheet.alpha_composite(picture, (x, y))
        rects[name] = {"x": x, "y": y, "w": w, "h": h}
        meta_pieces[name]["rect"] = rects[name]

    if args.table:
        print("// Generated by assets/import_dnf_shop_ui.py --table")
        for name, _ in art:
            r = rects[name]
            const_name = f"SHOP_UI_{name.upper()}"
            print(f"const {const_name}: [u32; 4] = [{r['x']}, {r['y']}, {r['w']}, {r['h']}];")
        return

    sheet.save(OUT)
    META.parent.mkdir(parents=True, exist_ok=True)
    META.write_text(
        json.dumps(
            {"sheet": {"w": sheet.width, "h": sheet.height}, "pieces": meta_pieces},
            ensure_ascii=False,
            indent=2,
        ),
        encoding="utf-8",
    )
    print(f"{len(art)} pieces -> {OUT} ({sheet.size[0]}x{sheet.size[1]})")


if __name__ == "__main__":
    main()
