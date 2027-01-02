#!/usr/bin/env python3
"""Verify that a model processed by tools/workshop/finish.py preserves every game contract.

    python3 tools/workshop/check.py ORIGINAL.glb FINISHED.glb [--max-webp-mb 4.5]

Prints one PASS/FAIL line per check and exits non-zero if any check fails.
"""

from __future__ import annotations

import argparse
import json
import math
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image


def read_glb(path: Path) -> tuple[dict, bytes]:
    raw = path.read_bytes()
    if len(raw) < 28 or raw[:4] != b"glTF" or struct.unpack_from("<I", raw, 4)[0] != 2:
        raise ValueError(f"{path}: not a glTF 2.0 binary")
    at = 12
    scene = None
    body = b""
    while at + 8 <= len(raw):
        clen, ctype = struct.unpack_from("<II", raw, at)
        chunk = raw[at + 8 : at + 8 + clen]
        if ctype == 0x4E4F534A:
            scene = json.loads(chunk.decode("utf-8"))
        elif ctype == 0x004E4942:
            body = chunk
        at += 8 + clen
    if scene is None:
        raise ValueError(f"{path}: missing JSON chunk")
    return scene, body


def read_accessor(scene: dict, body: bytes, acc_idx: int) -> np.ndarray:
    acc = scene["accessors"][acc_idx]
    bv = scene["bufferViews"][acc["bufferView"]]
    count = acc["count"]
    ctype = acc["componentType"]
    shape = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}[acc["type"]]
    dtype_map = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
    dt = np.dtype(dtype_map[ctype])
    start = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    stride = bv.get("byteStride")
    item_bytes = dt.itemsize * shape
    if stride is None or stride == item_bytes:
        arr = np.frombuffer(body, dtype=dt, count=count * shape, offset=start).reshape(count, shape)
    else:
        rows = [
            np.frombuffer(body, dtype=dt, count=shape, offset=start + i * stride)
            for i in range(count)
        ]
        arr = np.vstack(rows) if rows else np.zeros((0, shape), dtype=dt)
    arr = arr.astype(np.float64)
    if ctype == 5120:
        arr /= 127.0
    elif ctype == 5122:
        arr /= 32767.0
    elif ctype == 5123 and acc["type"] != "SCALAR":
        arr /= 65535.0
    return arr


def node_bounds(scene: dict, body: bytes) -> tuple[dict[str, tuple[np.ndarray, np.ndarray]], int, int]:
    bounds: dict[str, tuple[np.ndarray, np.ndarray]] = {}
    total_corners = 0
    total_tris = 0
    for node in scene.get("nodes", []):
        name = node.get("name", "")
        mi = node.get("mesh")
        if mi is None:
            continue
        size = float(node.get("extras", {}).get("size", 1.0))
        pts_list = []
        for prim in scene["meshes"][mi]["primitives"]:
            pos = read_accessor(scene, body, prim["attributes"]["POSITION"]) * size
            pts_list.append(pos)
            total_corners += len(pos)
            if "indices" in prim:
                total_tris += scene["accessors"][prim["indices"]]["count"] // 3
            else:
                total_tris += len(pos) // 3
        if pts_list:
            pts = np.vstack(pts_list)
            bounds[name] = (pts.min(axis=0), pts.max(axis=0))
    return bounds, total_corners, total_tris


def screen_uvs(scene: dict, body: bytes) -> dict[str, np.ndarray]:
    out = {}
    for node in scene.get("nodes", []):
        name = node.get("name", "")
        mi = node.get("mesh")
        if mi is None:
            continue
        if not (name.startswith("screen_") or name == "hud_glass"):
            continue
        uvs = []
        for prim in scene["meshes"][mi]["primitives"]:
            if "TEXCOORD_0" in prim["attributes"]:
                uvs.append(read_accessor(scene, body, prim["attributes"]["TEXCOORD_0"]))
        if uvs:
            out[name] = np.vstack(uvs)
    return out


def check_all(orig_path: Path, fin_path: Path, max_webp_mb: float = 4.5, max_corner_growth: float = 0.10) -> int:
    s0, b0 = read_glb(orig_path)
    s1, b1 = read_glb(fin_path)

    results: list[tuple[str, bool, str]] = []

    def record(name: str, ok: bool, detail: str):
        results.append((name, ok, detail))
        status = "PASS" if ok else "FAIL"
        print(f"{status:4s}  {name:<16s} {detail}")

    # 1. GLB contract (guns-models/src/glb.rs)
    ext_req = s1.get("extensionsRequired", [])
    n_nodes = len(s1.get("nodes", []))
    record(
        "glb_contract",
        (not ext_req) and n_nodes <= 256,
        f"nodes={n_nodes}/256 extensionsRequired={ext_req}",
    )

    # 2. Parts (names & parent-child hierarchy)
    names0 = [n.get("name", "") for n in s0.get("nodes", [])]
    names1 = [n.get("name", "") for n in s1.get("nodes", [])]
    set0, set1 = set(names0), set(names1)
    missing = sorted(set0 - set1)
    added = sorted(set1 - set0)
    by0 = {n.get("name", ""): n for n in s0.get("nodes", [])}
    by1 = {n.get("name", ""): n for n in s1.get("nodes", [])}
    bad_children = []
    for nm in sorted(set0 & set1):
        ch0 = sorted(names0[c] for c in by0[nm].get("children", []))
        ch1 = sorted(names1[c] for c in by1[nm].get("children", []))
        if ch0 != ch1:
            bad_children.append(nm)
    record(
        "parts",
        not missing and not added and not bad_children,
        f"{len(names1)} parts (missing={len(missing)}, added={len(added)}, hierarchy_diff={len(bad_children)})",
    )

    # 3. Pivots, transforms & hinge extras
    max_t_mm = 0.0
    max_r_err = 0.0
    max_s_err = 0.0
    extras_diff = []
    for nm in sorted(set0 & set1):
        n0, n1 = by0[nm], by1[nm]
        t0 = np.array(n0.get("translation", [0.0, 0.0, 0.0]), dtype=np.float64)
        t1 = np.array(n1.get("translation", [0.0, 0.0, 0.0]), dtype=np.float64)
        max_t_mm = max(max_t_mm, float(np.linalg.norm(t1 - t0)) * 1000.0)
        r0 = np.array(n0.get("rotation", [0.0, 0.0, 0.0, 1.0]), dtype=np.float64)
        r1 = np.array(n1.get("rotation", [0.0, 0.0, 0.0, 1.0]), dtype=np.float64)
        # q and -q represent the same rotation
        r_err = min(float(np.linalg.norm(r1 - r0)), float(np.linalg.norm(r1 + r0)))
        max_r_err = max(max_r_err, r_err)
        sc0 = np.array(n0.get("scale", [1.0, 1.0, 1.0]), dtype=np.float64)
        sc1 = np.array(n1.get("scale", [1.0, 1.0, 1.0]), dtype=np.float64)
        max_s_err = max(max_s_err, float(np.max(np.abs(sc1 - sc0))))
        ex0 = {k: v for k, v in n0.get("extras", {}).items() if k != "size"}
        ex1 = {k: v for k, v in n1.get("extras", {}).items() if k != "size"}
        if ex0 != ex1:
            extras_diff.append(nm)
    record(
        "pivots",
        max_t_mm <= 0.5 and max_r_err <= 1e-3 and max_s_err <= 1e-3 and not extras_diff,
        f"max_pos_err={max_t_mm:.3f}mm max_rot_err={max_r_err:.5f} max_scale_err={max_s_err:.5f} extras_diff={extras_diff}",
    )

    # 4. Bounds to 1.0 mm
    bmap0, c0, t0 = node_bounds(s0, b0)
    bmap1, c1, t1 = node_bounds(s1, b1)
    max_b_mm = 0.0
    worst_part = ""
    for nm in sorted(set(bmap0) & set(bmap1)):
        lo0, hi0 = bmap0[nm]
        lo1, hi1 = bmap1[nm]
        err = float(max(np.max(np.abs(lo1 - lo0)), np.max(np.abs(hi1 - hi0)))) * 1000.0
        if err > max_b_mm:
            max_b_mm = err
            worst_part = nm
    record(
        "bounds",
        set(bmap0) == set(bmap1) and max_b_mm <= 1.0,
        f"max_bound_err={max_b_mm:.3f}mm (worst={worst_part or 'none'}, limit=1.000mm)",
    )

    # 5. Corner count <= +10%
    growth = (c1 - c0) / max(c0, 1)
    record(
        "corners",
        growth <= max_corner_growth,
        f"{c0} -> {c1} ({growth * 100:+.2f}%, limit +{max_corner_growth * 100:.0f}%; tris {t0} -> {t1})",
    )

    # 6. Screen & glass UVs preserved, baked UVs in [0, 1]
    suv0 = screen_uvs(s0, b0)
    suv1 = screen_uvs(s1, b1)
    uv_err = 0.0
    uv_ok = set(suv0) == set(suv1)
    for nm in sorted(set(suv0) & set(suv1)):
        if suv0[nm].shape != suv1[nm].shape:
            uv_ok = False
        else:
            uv_err = max(uv_err, float(np.max(np.abs(suv1[nm] - suv0[nm]))))
    # Also check all UVs lie inside [0, 1]
    oob = 0
    for node in s1.get("nodes", []):
        mi = node.get("mesh")
        if mi is None:
            continue
        for prim in s1["meshes"][mi]["primitives"]:
            if "TEXCOORD_0" in prim["attributes"]:
                uv = read_accessor(s1, b1, prim["attributes"]["TEXCOORD_0"])
                if np.any(uv < -1e-4) or np.any(uv > 1.0 + 1e-4):
                    oob += 1
    record(
        "uvs",
        uv_ok and uv_err <= 1e-3 and oob == 0,
        f"screen_glass_uv_err={uv_err:.5f} out_of_bounds_prims={oob}",
    )

    # 7. Paired textures (_color.webp and _detail.webp)
    stem = fin_path.stem
    col_p = fin_path.parent / f"{stem}_color.webp"
    det_p = fin_path.parent / f"{stem}_detail.webp"
    if col_p.is_file() and det_p.is_file():
        cim = Image.open(col_p)
        dim = Image.open(det_p)
        carr = np.asarray(cim.convert("RGBA"))
        darr = np.asarray(dim.convert("RGBA"))
        tot_mb = (col_p.stat().st_size + det_p.stat().st_size) / 1e6
        w, h = cim.size
        pow2 = (w & (w - 1) == 0) and (h & (h - 1) == 0) and cim.size == dim.size
        # Matches guns-models/src/textures.rs test: alpha mean < 230 and min < 200
        ca_ok = float(carr[..., 3].mean()) < 230 and int(carr[..., 3].min()) < 200
        da_ok = float(darr[..., 3].mean()) < 230 and int(darr[..., 3].min()) < 200
        nrm_ok = abs(float(darr[..., 0].mean()) - 127.5) < 25 and abs(float(darr[..., 1].mean()) - 127.5) < 25
        # Only enforce 4.5 MB cap at 2048 and below
        size_ok = (tot_mb <= max_webp_mb) if max(w, h) <= 2048 else True
        record(
            "textures",
            pow2 and ca_ok and da_ok and nrm_ok and size_ok,
            f"{w}x{h} color={col_p.stat().st_size/1e3:.0f}kB + detail={det_p.stat().st_size/1e3:.0f}kB = {tot_mb:.2f}MB "
            f"(rough_mean={carr[...,3].mean():.0f} metal_mean={darr[...,3].mean():.0f} ao_mean={darr[...,2].mean():.0f})",
        )
    else:
        record("textures", False, f"missing {col_p.name} or {det_p.name}")

    failed = sum(1 for _, ok, _ in results if not ok)
    return 0 if failed == 0 else 1


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("original", type=Path)
    p.add_argument("finished", type=Path)
    p.add_argument("--max-webp-mb", type=float, default=4.5)
    p.add_argument("--max-corner-growth", type=float, default=0.10)
    args = p.parse_args()
    sys.exit(check_all(args.original, args.finished, args.max_webp_mb, args.max_corner_growth))


if __name__ == "__main__":
    main()
