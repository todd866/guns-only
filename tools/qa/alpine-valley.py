#!/usr/bin/env python3
"""Find sudden changes on the far bank in a five-second Alyeska wing capture.

Use the web build's numpy and Pillow. All values are in 8-bit luma units.
The camera is moving. Inspect the reported frames before attributing a jump
to shimmer, as the camera also moves snow and trees across tile boundaries.
"""

import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image


# Exclude the instruments, wing, cables, chalet and snow lip over all 120 frames.
BANK = (704, 136, 928, 232)
# Keep the original bank for comparisons. This lower strip includes the
# nearest tips on the far bank, starting to the right of the chalet.
TREES = (736, 200, 928, 248)
COUNT = 120
TILE = 8


def read(folder):
    paths = sorted(folder.glob("*.png"))
    if [p.name for p in paths] != [f"{k:04d}.png" for k in range(COUNT)]:
        raise ValueError(f"{folder} must contain the valley frames 0000.png through 0119.png")
    for path in paths:
        with Image.open(path) as image:
            if image.size != (960, 540):
                raise ValueError(f"{path} must be a 960 by 540 valley frame")
            yield tuple(np.asarray(image.crop(box).convert("L"), dtype=np.float32) for box in (BANK, TREES))


def measure(frames):
    count, h, w = frames.shape
    tiles = frames.reshape(count, h // TILE, TILE, w // TILE, TILE).mean(axis=(2, 4))
    step = np.abs(np.diff(tiles, axis=0))
    # The second difference responds to an abrupt change of direction.
    # Report the middle frame of the triple, in the source image coordinates.
    bump = np.abs(np.diff(tiles, n=2, axis=0))
    i, y, x = map(int, np.unravel_index(bump.argmax(), bump.shape))
    lo, hi = np.percentile(frames, (5, 95), axis=(1, 2))
    return {
        "frames": count,
        "median_contrast_p95_p5": float(np.median(hi - lo)),
        "pixel_step_p95": float(np.percentile(np.abs(np.diff(frames, axis=0)), 95)),
        "tile_step_p99": float(np.percentile(step, 99)),
        "tile_step_max": float(step.max()),
        "tile_second_difference_p99": float(np.percentile(bump, 99)),
        "tile_second_difference_max": float(bump[i, y, x]),
        "peak_frame": i + 1,
        "peak_tile": [BANK[0] + TILE * x, BANK[1] + TILE * y],
        "largest_mean_frame_step": float(np.max(np.abs(np.diff(frames.mean(axis=(1, 2)))))),
    }


def tree_reversals(frames):
    # Detect a bright or dark excursion before averaging over a tile.
    # Two neighbouring pixels can flicker in opposite directions while
    # their mean stays level. Count only the part of the change that
    # reverses at the next frame. A passing branch can also do this.
    count, h, w = frames.shape
    delta = np.diff(frames, axis=0)
    a, b = delta[:-1], delta[1:]
    reversal = np.where(a * b < 0, np.minimum(np.abs(a), np.abs(b)), 0)
    squares = np.square(reversal).reshape(count - 2, h // TILE, TILE, w // TILE, TILE)
    rms = np.sqrt(squares.mean(axis=(2, 4)))
    # Leave room to inspect two frames on each side of each peak without
    # repeatedly reporting the same five-frame sequence.
    strongest = rms.max(axis=(1, 2))
    peaks = []
    for i in np.argsort(-strongest, kind="stable"):
        frame = int(i) + 1
        if strongest[i] == 0 or len(peaks) == 3:
            break
        if any(abs(frame - peak["frame"]) < 5 for peak in peaks):
            continue
        y, x = map(int, np.unravel_index(rms[i].argmax(), rms[i].shape))
        peaks.append({
            "frame": frame,
            "tile": [TREES[0] + TILE * x, TREES[1] + TILE * y],
            "rms": float(strongest[i]),
        })
    lo, hi = np.percentile(frames, (5, 95), axis=(1, 2))
    return {
        "tree_median_contrast_p95_p5": float(np.median(hi - lo)),
        "tree_reversal_rms_p99": float(np.percentile(rms, 99)),
        "tree_reversal_rms_max": float(strongest.max()),
        "tree_reversal_peaks": peaks,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("captures", nargs="+", type=Path, help="output of guns winter DIR 960x540 valley")
    args = parser.parse_args()
    try:
        rows = []
        names = [folder.name for folder in args.captures]
        for i, folder in enumerate(args.captures, 1):
            # Typical inputs end in "valley" on both sides. Use argument
            # order to distinguish them without exposing parent directories.
            label = folder.name if names.count(folder.name) == 1 else f"{folder.name} [{i}]"
            bank, trees = zip(*read(folder))
            rows.append({"clip": label, **measure(np.stack(bank)), **tree_reversals(np.stack(trees))})
    except (OSError, ValueError) as error:
        parser.error(str(error))
    print(json.dumps(rows, indent=2))


if __name__ == "__main__":
    main()
