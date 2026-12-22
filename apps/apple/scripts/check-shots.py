#!/usr/bin/env python3
"""Fails if any screenshot is blank or two in a row are the same picture. macOS only: uses sips."""

import struct
import subprocess
import sys
import tempfile
from pathlib import Path


def small_picture(path):
    """Rows of brightness, 0 to 255, from a copy 240 pixels wide."""
    with tempfile.TemporaryDirectory() as folder:
        copy = Path(folder) / "small.bmp"
        command = ["sips", "--resampleWidth", "240", "--setProperty", "format", "bmp"]
        subprocess.run([*command, str(path), "--out", str(copy)], check=True, capture_output=True)
        data = copy.read_bytes()
    start = struct.unpack_from("<I", data, 10)[0]
    width, height, _, depth = struct.unpack_from("<iiHH", data, 18)
    step, stride = depth // 8, (width * depth // 8 + 3) // 4 * 4
    return [
        sum(data[start + row * stride + column * step + channel] for channel in range(3)) / 3
        for row in range(abs(height))
        for column in range(width)
    ]


def main(paths):
    last, bad = None, False
    for path in paths:
        picture = small_picture(path)
        mean = sum(picture) / len(picture)
        spread = (sum((value - mean) ** 2 for value in picture) / len(picture)) ** 0.5
        change = None if last is None else sum(abs(a - b) for a, b in zip(picture, last)) / len(picture)
        print(f"{Path(path).name}: brightness {mean:.0f}, spread {spread:.1f}, change {change if change is None else round(change, 1)}")
        if spread < 4:
            print(f"::error::{Path(path).name} is blank")
            bad = True
        if change is not None and change < 0.5:
            print(f"::error::{Path(path).name} is the same picture as the one before")
            bad = True
        last = picture
    sys.exit(bad)


if __name__ == "__main__":
    main(sys.argv[1:])
