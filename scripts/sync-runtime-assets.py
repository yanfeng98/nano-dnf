#!/usr/bin/env python3
"""Sync ONLY runtime-loaded assets from `assets/` into a target directory.

Derives the exact allowlist directly from the Rust source files (`sprites.rs`,
`audio.rs`, `music-rs/src/lib.rs`, `core-rs/src/town.rs`) so local Windows
portable builds (`dist/nano-dnf-windows/assets`) and GitHub Releases
(`.github/workflows/release.yml`) never ship unused importer files, `dnf_src/`,
preview sheets, or unreferenced audio.
"""

from __future__ import annotations

import argparse
import pathlib
import re
import shutil
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent

SCAN_SOURCES = [
    ROOT / "rust" / "render-rs" / "src" / "sprites.rs",
    ROOT / "rust" / "app" / "src" / "audio.rs",
    ROOT / "rust" / "music-rs" / "src" / "lib.rs",
    ROOT / "rust" / "core-rs" / "src" / "town.rs",
]

ASSET_RE = re.compile(r'"(assets/[A-Za-z0-9_./-]+\.(?:png|ogg|ttf|otf))"')


def collect_runtime_assets() -> list[str]:
    found: set[str] = set()
    for src in SCAN_SOURCES:
        text = src.read_text(encoding="utf-8")
        for m in ASSET_RE.finditer(text):
            rel = m.group(1)
            # Strip leading "assets/" so paths are relative to assets/
            found.add(rel.removeprefix("assets/"))
    return sorted(found)


def sync_assets(dest_assets: pathlib.Path, dry_run: bool = False) -> tuple[int, int, int]:
    src_assets = ROOT / "assets"
    required = collect_runtime_assets()
    missing = [rel for rel in required if not (src_assets / rel).is_file()]
    if missing:
        raise SystemExit(f"Missing required runtime assets in {src_assets}: {missing}")

    if dry_run:
        total_bytes = sum((src_assets / rel).stat().st_size for rel in required)
        return len(required), 0, total_bytes

    # Remove any stale/unused files & directories inside dest_assets
    removed = 0
    required_set = set(required)
    if dest_assets.exists():
        # Walk bottom-up to remove unused files and empty/unused directories
        for path in sorted(dest_assets.rglob("*"), reverse=True):
            rel = path.relative_to(dest_assets).as_posix()
            if path.is_file() or path.is_symlink():
                if rel not in required_set:
                    path.unlink()
                    removed += 1
            elif path.is_dir():
                try:
                    path.rmdir()
                except OSError:
                    pass
    else:
        dest_assets.mkdir(parents=True, exist_ok=True)

    total_bytes = 0
    for rel in required:
        src = src_assets / rel
        dst = dest_assets / rel
        dst.parent.mkdir(parents=True, exist_ok=True)
        if (
            not dst.exists()
            or dst.stat().st_size != src.stat().st_size
            or int(dst.stat().st_mtime) < int(src.stat().st_mtime)
        ):
            shutil.copy2(src, dst)
        total_bytes += src.stat().st_size

    return len(required), removed, total_bytes


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "dest",
        nargs="?",
        default=str(ROOT / "dist" / "nano-dnf-windows" / "assets"),
        help="Destination assets directory (default: dist/nano-dnf-windows/assets)",
    )
    parser.add_argument("--dry-run", action="store_true", help="Print count/size without modifying disk")
    args = parser.parse_args()

    dest = pathlib.Path(args.dest).resolve()
    count, removed, total_bytes = sync_assets(dest, dry_run=args.dry_run)
    mb = total_bytes / (1024 * 1024)
    mode = "DRY-RUN" if args.dry_run else "SYNCED"
    print(f"[{mode}] {dest}: {count} runtime files ({mb:.2f} MB), removed {removed} unused files")
    return 0


if __name__ == "__main__":
    sys.exit(main())
