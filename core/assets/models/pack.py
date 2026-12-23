#!/usr/bin/env python3
"""Makes the small files of the helicopter, its ship and the trainer from the ones the workshop builds.

    pack.py WORKSHOP

WORKSHOP holds the folders heron, ship and swift. Pictures become WebP: colour with a little loss, and the
detail pictures without any, because a wrong slope shows in every highlight. Triangle lists take two
bytes a corner where that is enough. Needs numpy and pillow.
"""

import io
import json
import struct
import sys
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).parent


def color(path):
    picture = np.asarray(Image.open(path)).copy()
    # Roughness, in alpha, is kept without loss by the format. Its last bits are noise nobody can see,
    # and were nine tenths of the file.
    picture[..., 3] = np.clip((picture[..., 3].astype(int) + 4) // 8 * 8, 0, 255)
    out = io.BytesIO()
    Image.fromarray(picture, "RGBA").save(out, "WEBP", quality=94, method=6, alpha_quality=100, exact=True)
    return out.getvalue()


def detail(path):
    out = io.BytesIO()
    Image.open(path).save(out, "WEBP", lossless=True, exact=True, method=6)
    return out.getvalue()


def model(path):
    file = path.read_bytes()
    size = struct.unpack_from("<I", file, 12)[0]
    scene, body = json.loads(file[20 : 20 + size]), file[28 + size :]
    out = bytearray()
    lists = {a["bufferView"]: a for a in scene["accessors"] if a["componentType"] == 5125}
    for i, view in enumerate(scene["bufferViews"]):
        start = view.get("byteOffset", 0)
        piece = body[start : start + view["byteLength"]]
        if i in lists and (corners := np.frombuffer(piece, "<u4")).max() < 65535:
            piece = corners.astype("<u2").tobytes()
            lists[i]["componentType"] = 5123
        out += bytes(-len(out) % 4)
        view["byteOffset"], view["byteLength"] = len(out), len(piece)
        out += piece
    out += bytes(-len(out) % 4)
    scene["buffers"][0]["byteLength"] = len(out)
    words = json.dumps(scene, separators=(",", ":")).encode()
    words += b" " * (-len(words) % 4)
    return struct.pack("<4sII", b"glTF", 2, 28 + len(words) + len(out)) + struct.pack("<I4s", len(words), b"JSON") + words + struct.pack("<I4s", len(out), b"BIN\0") + bytes(out)


def main(workshop):
    for path in sorted([*workshop.glob("heron/heron_*"), *workshop.glob("ship/ship_*"), *workshop.glob("swift/swift_*")]):
        if path.suffix == ".glb":
            body, name = model(path), path.name
        elif path.suffix == ".png":
            body, name = (color if "_color" in path.stem else detail)(path), path.stem + ".webp"
        else:
            continue
        (HERE / name).write_bytes(body)
        print(f"{path.stat().st_size / 1e3:7.0f} kB to {len(body) / 1e3:5.0f}  {name}")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
