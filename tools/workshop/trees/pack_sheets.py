#!/usr/bin/env python3
"""Attach (or replace) the TREESHT1 texture-sheet trailer on core/assets/scenery/scenery.gws.

Usage:
    python3 tools/workshop/trees/pack_sheets.py core/assets/scenery/scenery.gws \
        tree_color=core/target/trees/sheets/tree_color.webp \
        tree_detail=core/target/trees/sheets/tree_detail.webp \
        tree_snow=core/target/trees/sheets/tree_snow.webp

Leaves the GWSCENE1 mesh section untouched so core/assets/scenery/pack.py and older readers stay compatible.
"""
import os
import struct
import sys


def gwscene_body(data):
    if data[:8] != b"GWSCENE1":
        raise SystemExit("not a GWSCENE1 file")
    count, corners, indices = struct.unpack_from("<3I", data, 8)
    end = 24 + count * 48 + corners * 20 + indices * 4
    if end > len(data):
        raise SystemExit("truncated GWSCENE1 file")
    return data[:end]


def main():
    if len(sys.argv) < 3:
        raise SystemExit("usage: pack_sheets.py SCENERY.gws name=path ...")
    gws_path = sys.argv[1]
    raw = open(gws_path, "rb").read()
    body = gwscene_body(raw)

    sheets = []
    total_sheet_bytes = 0
    for arg in sys.argv[2:]:
        name, path = arg.split("=", 1)
        blob = open(path, "rb").read()
        if len(name.encode("ascii")) > 16:
            raise SystemExit(f"sheet name too long: {name}")
        sheets.append((name, blob))
        total_sheet_bytes += len(blob)

    out = bytearray(body)
    out += b"TREESHT1"
    out += struct.pack("<I", len(sheets))
    for name, blob in sheets:
        out += struct.pack("<16sI", name.encode("ascii"), len(blob))
        out += blob

    with open(gws_path, "wb") as f:
        f.write(out)

    print(
        f"{gws_path}: base {len(body)/1024:.1f} KB + {len(sheets)} sheets "
        f"{total_sheet_bytes/1024:.1f} KB ({total_sheet_bytes/1e6:.3f} MB) = {len(out)/1e6:.3f} MB"
    )
    if total_sheet_bytes > 1_500_000:
        raise SystemExit(f"ERROR: sheets exceed 1.5 MB budget ({total_sheet_bytes} bytes)")


if __name__ == "__main__":
    main()
