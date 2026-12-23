"""Says whether the files just made are those in a folder: compare.py FOLDER. If not, says which parts differ."""
import hashlib
import struct
import sys
from pathlib import Path

import zstandard

from place import NAME

HEADS = {"gwr": ("<8s6I", 32), "gwt": ("<8s7I", 36)}

different = False
for kind in ("gwp", "gwr", "gwt"):
    made, there = ((Path(folder) / f"{NAME}.{kind}").read_bytes() for folder in ("out", sys.argv[1]))
    if made == there:
        print(f"{NAME}.{kind}: the same, {len(made)} bytes, SHA-256 {hashlib.sha256(made).hexdigest()}")
        continue
    different = True
    print(f"{NAME}.{kind}: NOT the same: {len(made)} bytes, and {len(there)} there")
    if kind in HEADS:
        layout, start = HEADS[kind]
        for word, file in (("made", made), ("there", there)):
            body = zstandard.ZstdDecompressor().decompress(file[start:], 1 << 30)
            print("   ", word, "counts", struct.unpack_from(layout, file)[2:-2], "body", hashlib.sha256(body).hexdigest()[:16])
sys.exit(different)
