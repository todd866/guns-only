"""The map's frame and grids, and what every step needs of them.

The map is a square of 122.88 km. Heights are at nodes 30 m apart, land cover in cells of 15 m. Row 0 of every grid is
the south, column 0 the west. Beyond the square lies a coarser one of 491.52 km, for the horizon.
"""
import pickle
from collections import namedtuple

import numpy as np
from pyproj import Transformer
from rasterio.features import rasterize
from rasterio.transform import Affine

from place import MIDDLE_LATITUDE, MIDDLE_LONGITUDE

HALF = 61440.0        # half the side of the map
FAR_HALF = 245760.0   # half the side of the horizon
NODES = 4096          # heights along a side, 30 m apart
CELLS = 8192          # cells of land cover along a side, 15 m each
FAR_NODES = 1024      # heights of the horizon, 480 m apart

PROJECTION = f"+proj=tmerc +lat_0={MIDDLE_LATITUDE} +lon_0={MIDDLE_LONGITUDE} +k=1 +x_0=0 +y_0=0 +datum=WGS84 +units=m +no_defs"
_to_map = Transformer.from_crs("EPSG:4326", PROJECTION, always_xy=True)
_to_earth = Transformer.from_crs(PROJECTION, "EPSG:4326", always_xy=True)

# What is kept of OpenStreetMap. `line` and `at` are in metres on the map; a ring is (outer, [inner, ...]).
Way = namedtuple("Way", "id tags refs line")
Area = namedtuple("Area", "id from_way tags rings")
Node = namedtuple("Node", "id tags at")


def to_map(longitude, latitude):
    return _to_map.transform(longitude, latitude)


def to_earth(east, north):
    return _to_earth.transform(east, north)


def bounds(half):
    """West, south, east and north of a square on the map, in degrees."""
    edge = [to_earth(x, y) for t in np.linspace(-half, half, 41) for x, y in ((t, -half), (t, half), (-half, t), (half, t))]
    a = np.array(edge)
    return a[:, 0].min(), a[:, 1].min(), a[:, 0].max(), a[:, 1].max()


def load(name):
    with open(f"out/{name}.pkl", "rb") as f:
        return pickle.load(f)


def save(name, what):
    with open(f"out/{name}.pkl", "wb") as f:
        pickle.dump(what, f)


def draw(shapes, size, count, touched=False):
    """Polygons as a grid of `count` cells a side of `size` metres: 1 inside, 0 outside. `touched` takes every cell that
    is touched, not only those whose middle is inside."""
    drawn = [({"type": "Polygon", "coordinates": [outer.tolist()] + [i.tolist() for i in inner if len(i) > 3]}, 1) for outer, inner in shapes if len(outer) >= 4]
    if not drawn:
        return np.zeros((count, count), np.uint8)
    return rasterize(drawn, out_shape=(count, count), transform=Affine(size, 0, -HALF, 0, size, -HALF), fill=0, all_touched=touched, dtype=np.uint8)


def walk(line, step):
    """Points about `step` metres apart along a line, and how far along each is."""
    long = np.hypot(*np.diff(line, axis=0).T)
    along = np.r_[0, np.cumsum(long)]
    if along[-1] < 1e-3:
        return line[:1], np.zeros(1)
    stops = np.linspace(0, along[-1], max(2, int(along[-1] / step) + 1))
    return np.stack([np.interp(stops, along, line[:, 0]), np.interp(stops, along, line[:, 1])], 1), stops


def nearest_node(points):
    """Column and row of the height nearest to each point."""
    return np.clip(np.rint((points + HALF) / 30).astype(int), 0, NODES - 1)
