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

from ground_tiles import FAR_CELLS, TILE, FOREST, GRAVEL, WATER, ICE, MUD, halved, write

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

write(f"out/{NAME}.gwp", MAP_NUMBER, near, far, cover, two_tints, two_shares, water, coarsest, 16)
