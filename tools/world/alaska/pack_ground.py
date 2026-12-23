"""Step 6. Heights, cover and tint, near and to the horizon, as tiles: out/alaska.gwp.

The format is in core/assets/world/FORMAT.md. This is version 2, which carries the map's number.
"""
import glob
import hashlib
import struct
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import rasterio
import zstandard
from rasterio.crs import CRS
from rasterio.transform import Affine
from rasterio.warp import Resampling, reproject

from frame import FAR_HALF, NODES, PROJECTION, load, nearest_node, walk
from place import MAP_NUMBER, NAME

FAR_CELLS = 2048                     # cover to the horizon, in cells of 240 m
TILE = 256                           # heights along the side of a tile
NEAR, FAR, COVER, TINT, FAR_COVER, FAR_WATER = range(6)
FOREST, GRAVEL, WATER, ICE, MUD = 0, 4, 5, 7, 8     # classes of cover, as in cover.py


def far_cover():
    """Shares of forest, ice and water to the horizon, south first."""
    seen = np.zeros((4, FAR_CELLS, FAR_CELLS), np.float32)
    target = Affine(240, 0, -FAR_HALF, 0, -240, FAR_HALF)
    for file in sorted(glob.glob("dl/wc/*.tif")):
        with rasterio.open(file) as tile:
            picture = tile.read(1, out_shape=(4500, 4500), resampling=Resampling.nearest)
            transform = tile.transform * Affine.scale(8, 8)
            for i, code in enumerate((10, 70, 80, None)):
                mask = (picture > 0) if code is None else picture == code
                part = np.zeros((FAR_CELLS, FAR_CELLS), np.float32)
                reproject(mask.astype(np.float32), part, src_transform=transform, src_crs=tile.crs, dst_transform=target, dst_crs=CRS.from_proj4(PROJECTION), resampling=Resampling.average, num_threads=16, dst_nodata=0)
                seen[i] += np.nan_to_num(part)
    share = np.clip(seen[:3] / np.clip(seen[3], 1e-3, None), 0, 1)
    # The open sea is not in the survey.
    share[2] = np.where(seen[3] < 0.2, 1, share[2])
    return share[:, ::-1]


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


# --- the levels of the heights ------------------------------------------------------------------------------------
near = [np.load("out/ground.npy")]
for _ in range(4):
    near.append(halved(near[-1]))
far = [np.maximum(np.load("out/surveyed_far.npy"), 0)]
# In the middle of the horizon lies the map itself, and there the two must agree.
far[0][384:640, 384:640] = near[4]
for _ in range(2):
    far.append(halved(far[-1]))

cover = np.load("out/cover.npy")
# Where a road by the sea stands on what the survey calls water, it stands on rocks that were tipped there.
bank = np.repeat(np.repeat((np.load("out/water.npy") == 1) & (near[0] > 0.6), 2, 0), 2, 1)
cover[bank & np.isin(cover, (WATER, MUD))] = GRAVEL
shares = far_cover()
middle = slice(768, 1280)
for share, kind in zip(shares, (FOREST, ICE, WATER)):
    share[middle, middle] = (cover == kind).astype(np.float32).reshape(512, 16, 512, 16).mean((1, 3))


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


# Two numbers of four bits to a byte. The second takes only eight values, and shares of the horizon too: it packs better.
tint = np.load("out/tint.npy").astype(np.float32).reshape(NODES, 2, NODES, 2, 2).mean((1, 3))
two_tints = np.rint(tint[..., 0] / 17).astype(np.uint8) | ((np.rint(tint[..., 1] / 36.43) * 34 / 17).astype(np.uint8) << 4)
forest, ice, water = (np.clip(s, 0, 1) for s in shares)
two_shares = (np.rint(forest * 7) * 15 / 7).astype(np.uint8) | ((np.rint(ice * 7) * 15 / 7).astype(np.uint8) << 4)

# Wheels feel a coarse step: none under a road, and the finest on an airfield.
coarsest = np.full((NODES // TILE, NODES // TILE), 0.8)
for _, _, line, kind, *_ in load("roads"):
    if kind not in (7, 10):      # tracks, taxiways
        column, row = nearest_node(walk(line, 30.0)[0]).T // TILE
        coarsest[row, column] = 0.2
for row, column in np.argwhere(np.load("out/level.npy").reshape(NODES // TILE, TILE, NODES // TILE, TILE).max((1, 3)) > 0.98):
    coarsest[row, column] = 0.1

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


with ThreadPoolExecutor(16) as pool:
    done = list(pool.map(make, jobs))

start = 32 + 40 * len(jobs)
directory, bodies, at, worst = b"", [], start, 0
for (layer, level, x, y, grid), (body, base, step, size, error) in zip(jobs, done):
    directory += struct.pack("<BBHHHQIIffII", layer, level, x, y, grid.shape[0], at, len(body), size, base, step, 1 if layer in (NEAR, FAR) else 0, 0)
    bodies.append(body)
    at += len(body)
    worst = max(worst, error)
file = struct.pack("<8sIIQQ", b"GOWORLD1", 2 | (MAP_NUMBER << 16), len(jobs), start, at) + directory + b"".join(bodies)
with open(f"out/{NAME}.gwp", "wb") as f:
    f.write(file)
print(len(jobs), "tiles", len(file), "bytes; worst height is out by", worst, "m;", hashlib.sha256(file).hexdigest())
