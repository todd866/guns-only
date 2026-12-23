"""Shapes that more than one step needs."""
import math

import numpy as np
from shapely.geometry import Polygon


def polygons(rings):
    """Sound polygons from rings of (outer, [inner, ...])."""
    return [Polygon(outer, inner).buffer(0) for outer, inner in rings]


def heading(d):
    """Of a line or a vector, clockwise from north, radians."""
    return math.atan2(d[0], d[1])


def long_box(polygon):
    """The smallest box round a shape: its middle, unit vectors along its long side and its short one, and their lengths."""
    corners = np.array(polygon.minimum_rotated_rectangle.exterior.coords)[:4]
    sides = sorted([corners[1] - corners[0], corners[2] - corners[1]], key=lambda v: -np.hypot(*v))
    length, width = np.hypot(*sides[0]), np.hypot(*sides[1])
    return corners.mean(0), sides[0] / length, sides[1] / width, length, width
