"""Step 2. Every source picture laid on the map's own grids.

    warp.py near       out/surveyed.npy heights, out/water.npy the sea and lakes of the height survey, out/landcover.npy
    warp.py photo      out/photo.npy red, green, blue and near infrared
    warp.py far        out/surveyed_far.npy heights to the horizon
"""
import glob
import sys

import numpy as np
import rasterio
from rasterio.crs import CRS
from rasterio.merge import merge
from rasterio.transform import Affine
from rasterio.warp import Resampling, reproject

from frame import CELLS, FAR_HALF, FAR_NODES, HALF, NODES, PROJECTION, bounds

MAP = CRS.from_proj4(PROJECTION)


def mosaic(files, within):
    tiles = [rasterio.open(f) for f in files]
    # Tiles north of 60 have half as many columns: join them at the finest there is.
    finest = (min(t.res[0] for t in tiles), min(t.res[1] for t in tiles))
    joined, transform = merge(tiles, bounds=within, res=finest, resampling=Resampling.bilinear if tiles[0].dtypes[0] == "float32" else Resampling.nearest)
    return joined[0], transform, tiles[0].crs


def lay(source, count, size, half, how, at_nodes=True):
    """On a grid of `count` by `count`, either of points or of cells between them."""
    picture, transform, crs = source
    out = np.zeros((count, count), picture.dtype)
    k = size / 2 if at_nodes else 0
    target = Affine(size, 0, -half - k, 0, -size, half - size + k + (0 if at_nodes else size))
    reproject(picture, out, src_transform=transform, src_crs=crs, dst_transform=target, dst_crs=MAP, resampling=how, num_threads=16)
    return out[::-1]


what = sys.argv[1]
if what == "near":
    within = bounds(HALF + 3000)
    heights = lay(mosaic(sorted(glob.glob("dl/dem30/*_DEM.tif")), within), NODES, 30.0, HALF, Resampling.cubic)
    np.save("out/surveyed.npy", heights)
    np.save("out/water.npy", lay(mosaic(sorted(glob.glob("dl/dem30/*_WBM.tif")), within), NODES, 30.0, HALF, Resampling.nearest))
    np.save("out/landcover.npy", lay(mosaic(sorted(glob.glob("dl/wc/*.tif")), within), CELLS, 15.0, HALF, Resampling.mode, at_nodes=False))
    print("heights", heights.min(), heights.max())
elif what == "photo":
    photo = np.zeros((4, CELLS, CELLS), np.float32)
    for file in sorted(glob.glob("dl/s2/*.tif")):
        with rasterio.open(file) as tile:
            for band in range(4):
                part = np.zeros((CELLS, CELLS), np.float32)
                reproject(rasterio.band(tile, band + 1), part, src_nodata=0, dst_nodata=0, dst_transform=Affine(15, 0, -HALF, 0, -15, HALF), dst_crs=MAP, resampling=Resampling.average, num_threads=16)
                new = (photo[band] == 0) & (part > 0)
                photo[band][new] = part[new]
    photo = photo[:, ::-1].astype(np.uint16)
    np.save("out/photo.npy", photo)
    print("share not seen", (photo == 0).mean())
elif what == "far":
    picture, transform, crs = mosaic(sorted(glob.glob("dl/dem90/*.tif")), bounds(FAR_HALF + 6000))
    picture[~np.isfinite(picture)] = 0
    heights = lay((picture, transform, crs), FAR_NODES, 480.0, FAR_HALF, Resampling.average)
    np.save("out/surveyed_far.npy", heights)
    print("far heights", heights.min(), heights.max())
else:
    sys.exit(__doc__)
