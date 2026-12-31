import hashlib
import struct
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import zstandard

FAR_CELLS = 2048                     # cover to the horizon, in cells of 240 m
TILE = 256                           # heights along the side of a tile
NEAR, FAR, COVER, TINT, FAR_COVER, FAR_WATER = range(6)
FOREST, GRAVEL, WATER, ICE, MUD = 0, 4, 5, 7, 8     # classes of cover, as in cover.py


def halved(heights):
    """Every other height: the mean of those about it, a quarter of the way to the highest, which keeps far ridges sharp."""
    n = heights.shape[0]
    p = np.pad(heights, 1, mode="edge")
    total, highest = 0, None
    for j in (-1, 0, 1):
        for i in (-1, 0, 1):
            v = p[1 + j:1 + j + n:2, 1 + i:1 + i + n:2]
            total = total + v * (2 - abs(i)) * (2 - abs(j))
            highest = v if highest is None else np.maximum(highest, v)
    mean = total / 16
    return (mean + 0.25 * (highest - mean)).astype(np.float32)


# --- tiles --------------------------------------------------------------------------------------------------------
def packed(b):
    return zstandard.ZstdCompressor(level=19).compress(b)


def heights_tile(a, coarsest=0.8):
    """Its bytes, base, step, size unpacked and worst error. What is kept is how far each is from what its neighbours to
    the west and south foretell, in steps that are finer where the ground is smoother, and no coarser than asked."""
    base = float(np.floor(a.min()))
    north, east = np.gradient(a)
    rough = np.percentile(np.hypot(east, north), 75)
    step = min(0.1 if rough < 2 else 0.2 if rough < 5 else 0.4 if rough < 11 else 0.8, coarsest)
    q = np.rint((a - base) / step).astype(np.int64)
    foretold = np.zeros_like(q)
    foretold[0, 1:] = q[0, :-1]
    foretold[1:, 0] = q[:-1, 0]
    foretold[1:, 1:] = q[1:, :-1] + q[:-1, 1:] - q[:-1, :-1]
    d = q - foretold
    z = ((d << 1) ^ (d >> 63)).astype(np.uint16)
    return packed((z & 255).astype(np.uint8).tobytes() + (z >> 8).astype(np.uint8).tobytes()), base, step, 2 * a.size, float(np.abs(q * step + base - a).max())


def plain_tile(a):
    return packed(a.tobytes()), 0.0, 1.0, a.size, 0.0


def tiles(layer, level, grid, side):
    count = grid.shape[0] // side
    return [(layer, level, x, y, grid[y * side:(y + 1) * side, x * side:(x + 1) * side].copy()) for y in range(count) for x in range(count)]


def write(path, MAP_NUMBER, near, far, cover, two_tints, two_shares, water, coarsest, workers):
    jobs = []
    for layer, levels in ((NEAR, near), (FAR, far)):
        for level, grid in enumerate(levels):
            jobs += tiles(layer, level, grid, TILE)
    jobs += tiles(COVER, 0, cover, 512) + tiles(TINT, 0, two_tints, 256) + tiles(FAR_COVER, 0, two_shares, 512) + tiles(FAR_WATER, 0, (np.rint(water * 15) * 17).astype(np.uint8), 512)
    # The horizon first and then from coarse to fine, so that the beginning of the file is already a world to fly in.
    turn = {FAR: 0, FAR_COVER: 1, FAR_WATER: 1, NEAR: 2, COVER: 3, TINT: 3}
    jobs.sort(key=lambda j: (turn[j[0]], -j[1], j[0], j[3], j[2]))


    def make(job):
        layer, level, x, y, grid = job
        if layer not in (NEAR, FAR):
            return plain_tile(grid)
        return heights_tile(grid, coarsest[y, x]) if (layer, level) == (NEAR, 0) else heights_tile(grid)


    with ThreadPoolExecutor(workers) as pool:
        done = list(pool.map(make, jobs))

    start = 32 + 40 * len(jobs)
    directory, bodies, at, worst = b"", [], start, 0
    for (layer, level, x, y, grid), (body, base, step, size, error) in zip(jobs, done):
        directory += struct.pack("<BBHHHQIIffII", layer, level, x, y, grid.shape[0], at, len(body), size, base, step, 1 if layer in (NEAR, FAR) else 0, 0)
        bodies.append(body)
        at += len(body)
        worst = max(worst, error)
    file = struct.pack("<8sIIQQ", b"GOWORLD1", 2 | (MAP_NUMBER << 16), len(jobs), start, at) + directory + b"".join(bodies)
    with open(path, "wb") as f:
        f.write(file)
    print(len(jobs), "tiles", len(file), "bytes; worst height is out by", worst, "m;", hashlib.sha256(file).hexdigest())
