#!/usr/bin/env python3
"""Build all six traffic & parked vehicle bodies from declarative TOML layouts in
`tools/workshop/layouts/traffic/`, generate the ONE shared CC0-backed PBR texture sheet,
export 4 purpose-built LOD GLBs per vehicle (`lod0` <= 6000, `lod1` <= 1500, `lod2` <= 400,
`lod3` <= 90 tris), and enforce the total asset size budget.

Usage (from repository root):
    python3 tools/workshop/build_traffic.py                 # build atlas + all 6 vehicles x 4 LODs
    python3 tools/workshop/build_traffic.py --look          # also render Cycles turnaround sheets
    python3 tools/workshop/build_traffic.py --only saloon   # rebuild one layout
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
from pathlib import Path

WORKSHOP = Path(__file__).resolve().parent
ROOT = WORKSHOP.parents[1]
LAYOUTS_DIR = WORKSHOP / "layouts/traffic"
MODELS_DIR = ROOT / "core/assets/models"
OUT_LOOK = ROOT / "core/target/traffic_shop"

VEHICLES = ["saloon", "estate", "suv", "work_pickup", "van", "bus"]


def _pyenv_python() -> str:
    cand = Path.home() / ".local/state/guns-only/winter-anchorage/pyenv/bin/python"
    return str(cand) if cand.is_file() else sys.executable


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Build shared atlas and 6 traffic vehicle GLBs (4 LODs each).")
    parser.add_argument("--only", nargs="+", choices=VEHICLES, help="Only build named vehicle(s)")
    parser.add_argument("--look", action="store_true", help="Render Cycles turnaround previews to core/target/traffic_shop/")
    parser.add_argument("--skip-atlas", action="store_true", help="Keep existing traffic_color/detail.webp")
    args = parser.parse_args(argv)

    # 1. Build the ONE shared CC0-backed PBR texture sheet (color + detail WebP)
    if not args.skip_atlas:
        subprocess.run([_pyenv_python(), str(WORKSHOP / "parts/body/traffic_atlas.py")], cwd=ROOT, check=True)

    # 2. Invoke Blender 5.2 once to build & export all requested vehicles cleanly
    targets = args.only or VEHICLES
    threads = os.environ.get("WORKSHOP_THREADS", "12")
    cmd = [
        "nice", "-n", "10",
        "blender", "-b", "--factory-startup", "-t", str(threads),
        "--python-exit-code", "1",
        "--python", str(WORKSHOP / "parts/body/traffic_body.py"),
        "--",
        "--layouts-dir", str(LAYOUTS_DIR),
        "--out-dir", str(MODELS_DIR),
        "--vehicles", *targets,
    ]
    if args.look:
        cmd.extend(["--look-dir", str(OUT_LOOK)])
    subprocess.run(cmd, cwd=ROOT, check=True)

    # 3. Verify combined asset size budget
    if not args.only:
        files = [MODELS_DIR / "traffic_color.webp", MODELS_DIR / "traffic_detail.webp"]
        for v in VEHICLES:
            for lod in range(4):
                files.append(MODELS_DIR / f"traffic_{v}_lod{lod}.glb")
        total = sum(p.stat().st_size for p in files)
        print(f"\n[build_traffic] TOTAL ({len(files)} files): {total / 1e6:.3f} MB ({total:,} bytes)")
        for v in VEHICLES:
            vsz = sum((MODELS_DIR / f"traffic_{v}_lod{lod}.glb").stat().st_size for lod in range(4))
            print(f"  {v:12s}: {vsz / 1e3:6.1f} kB across 4 LODs")
        tex_sz = sum((MODELS_DIR / f"traffic_{k}.webp").stat().st_size for k in ("color", "detail"))
        print(f"  {'shared atlas':12s}: {tex_sz / 1e3:6.1f} kB (color + detail WebP)")
        assert total <= 2_500_000, f"Traffic assets {total/1e6:.3f} MB exceed 2.50 MB budget!"
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
