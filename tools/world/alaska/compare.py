"""Says whether the files just made are those in a folder: compare.py FOLDER. If not, says which parts differ."""
import hashlib
import struct
import sys
from pathlib import Path

import numpy as np
import zstandard

from frame import NODES
from place import NAME

HEADS = {"gwr": ("<8s6I", 32), "gwt": ("<8s7I", 36)}


def heights_of(file):
    """The finest heights of a .gwp, as FORMAT.md has them."""
    out = np.zeros((NODES, NODES), np.float32)
    for i in range(struct.unpack_from("<I", file, 12)[0]):
        layer, level, x, y, side, at, size, raw, base, step, *_ = struct.unpack_from("<BBHHHQIIffII", file, 32 + 40 * i)
        if (layer, level) == (0, 0):
            body = np.frombuffer(zstandard.ZstdDecompressor().decompress(file[at:at + size], raw), np.uint8).reshape(2, side, side).astype(np.int64)
            z = body[0] | body[1] << 8
            out[y * side:(y + 1) * side, x * side:(x + 1) * side] = base + ((z >> 1) ^ -(z & 1)).cumsum(0).cumsum(1) * step
    return out


different = False
for kind in ("gwp", "gwr", "gwt"):
    made, there = ((Path(folder) / f"{NAME}.{kind}").read_bytes() for folder in ("out", sys.argv[1]))
    if made == there:
        print(f"{NAME}.{kind}: the same, {len(made)} bytes, SHA-256 {hashlib.sha256(made).hexdigest()}")
        continue
    different = True
    print(f"{NAME}.{kind}: NOT the same: {len(made)} bytes, and {len(there)} there")
    if kind == "gwp":
        heights, others = heights_of(made), heights_of(there)
        apart = np.abs(heights - others)
        print(f"    {int((apart > 0.001).sum())} of {apart.size} heights differ, by at most {apart.max():.2f} m")
    if kind in HEADS:
        layout, start = HEADS[kind]
        for word, file in (("made", made), ("there", there)):
            body = zstandard.ZstdDecompressor().decompress(file[start:], 1 << 30)
            print("   ", word, "counts", struct.unpack_from(layout, file)[2:-2], "body", hashlib.sha256(body).hexdigest()[:16])
sys.exit(different)
