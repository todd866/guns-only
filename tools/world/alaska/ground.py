"""Step 5. The ground: sea at nought, airfields level, roads graded, rivers running downhill.

out/ground.npy the heights, out/level.npy how far each is part of an airfield, out/strips.pkl the runways and the height
of each.
"""
import collections
import heapq
from types import SimpleNamespace

import numpy as np
from scipy import ndimage
from shapely.geometry import LineString, MultiLineString
from shapely.ops import linemerge

from frame import HALF, NODES, load, nearest_node, save, walk
from place import AIRFIELDS, GRAVEL_BARS, PUBLISHED_HEIGHTS

ways, areas, _ = load("osm")
roads = [SimpleNamespace(start=r[0], end=r[1], line=r[2], kind=r[3], width=r[5], bridge=bool(r[8] & 2), tunnel=bool(r[8] & 4)) for r in load("roads")]
STREET, RAIL, TAXIWAY = 5, 9, 10


def big(kind):
    return kind <= STREET or kind == RAIL


def smooth_step(x):
    return x * x * (3 - 2 * x)


def read(grid, points):
    """The height of a grid at places on the map."""
    return ndimage.map_coordinates(grid, [(points[:, 1] + HALF) / 30, (points[:, 0] + HALF) / 30], order=1, mode="nearest")


def by_node(cells):
    return cells.reshape(NODES, 2, NODES, 2).mean((1, 3))


# --- the survey, without its speckle and its houses ---------------------------------------------------------------
height = np.maximum(np.load("out/surveyed.npy"), 0)
sea = np.load("out/water.npy") == 1
cover = np.load("out/cover.npy")
height[sea] = 0
wooded = by_node((cover == 0).astype(np.float32))
built = ndimage.gaussian_filter(by_node((cover == 9).astype(np.float32)), 2.0)
north, east = np.gradient(ndimage.gaussian_filter(height, 2.0), 30.0)
steep = np.hypot(east, north)
speckled = np.clip((0.14 - steep) / 0.09, 0, 1) * (1 - wooded * 0.7)
height = height + (ndimage.gaussian_filter(height, 1.1) - height) * speckled
between_houses = ndimage.gaussian_filter(ndimage.grey_opening(height, 3), 1.3)
height = height + (between_houses - height) * (np.clip(built * 3, 0, 1) * np.clip((0.2 - steep) / 0.1, 0, 1))
height[sea] = 0


# --- airfields ----------------------------------------------------------------------------------------------------
def metres(text, usual):
    try:
        return float(text.replace("'", "").split(";")[0]) * (0.3048 if "'" in text else 1)
    except Exception:
        return usual


def on_land(tags):
    return "water" not in tags.get("surface", "")


strips = []
for way in ways:
    long = float(np.hypot(*np.diff(way.line, axis=0).T).sum())
    if way.tags.get("aeroway") == "runway" and long > 180 and (np.abs(way.line) < 61000).all() and on_land(way.tags):
        width = max(metres(way.tags.get("width", ""), 18.0), 8.0)
        if long > 2000:
            width = max(width, 45.0)
        strips.append(dict(ref=way.tags.get("ref", ""), start=way.line[0], end=way.line[-1], length=long, width=width, surface=way.tags.get("surface", "")))
paving = [(w.line, metres(w.tags.get("width", ""), 20.0)) for w in ways if w.tags.get("aeroway") in ("taxiway", "runway", "taxilane") and on_land(w.tags)]
paving += [(outer, 30.0) for a in areas if a.tags.get("aeroway") == "apron" for outer, _ in a.rings]

level = np.zeros((NODES, NODES), np.float32)      # the height of the airfield
flat = np.zeros((NODES, NODES), np.float32)       # and how much of the ground is at it


def make_level(name, lines, margin):
    """The ground under some paving at one height, and the land about it blended in. Returns the height."""
    under = np.zeros((NODES, NODES), bool)
    for line, width in lines:
        node = nearest_node(walk(line, 12.0)[0])
        reach = int(np.ceil((width / 2 + margin) / 30))
        for up in range(-reach, reach + 1):
            for across in range(-reach, reach + 1):
                if across * across + up * up <= reach * reach:
                    under[np.clip(node[:, 1] + up, 0, NODES - 1), np.clip(node[:, 0] + across, 0, NODES - 1)] = True
    rows, columns = np.nonzero(under)
    window = np.s_[max(rows.min() - 20, 0):rows.max() + 21, max(columns.min() - 20, 0):columns.max() + 21]
    under, ground = under[window], height[window]
    at = PUBLISHED_HEIGHTS.get(name, round(float(np.percentile(ground[under], 50)), 1))
    # The more the land must be moved, the wider the slope beside it.
    moved = float(np.percentile(np.abs(ground[under] - at), 95))
    away = ndimage.distance_transform_edt(~under) * 30
    share = smooth_step(np.clip(1 - (away - 30) / float(np.clip(25 * moved, 90, 420)), 0, 1))
    more = share > flat[window]
    level[window][more] = at
    flat[window][more] = share[more]
    return at


done = set()
for name, middle, reach in AIRFIELDS:
    at = make_level(name, [(line, width) for line, width in paving if np.hypot(*(line.mean(0) - middle)) < reach], 45.0)
    print(name, at)
    for k, s in enumerate(strips):
        if np.hypot(*((s["start"] + s["end"]) / 2 - middle)) < reach:
            s["level"], s["field"] = at, name
            done.add(k)
for k, s in enumerate(strips):
    if k not in done:
        s["level"], s["field"] = make_level(None, [(np.array([s["start"], s["end"]]), s["width"])], 20.0), ""
height = height + (level - height) * flat

# --- how high railways and main roads may lie ---------------------------------------------------------------------
# No steeper than they are built. The survey's cells mix the foot of a cliff with its top, which would send the coast road
# up and down it. From the lowest points outward, over the whole network.
STEEPEST = {0: 0.055, 1: 0.06, 2: 0.08, 3: 0.09, 4: 0.11, 8: 0.07, RAIL: 0.02}


def out_of_the_trees(z, wood):
    """Under trees the survey sees their tops: take the lowest near by."""
    return z + (ndimage.minimum_filter1d(z, 5, mode="nearest") - z) * np.clip(wood * 1.3, 0, 1) if len(z) > 4 else z


def highest_allowed(kinds):
    heights, beside, at_junction, numbers = [], [], {}, {}
    for k, road in enumerate(roads):
        if road.kind not in kinds or road.tunnel:
            continue
        points, _ = walk(road.line, 12.0)
        z = out_of_the_trees(read(height, points), read(wooded, points))
        mine = []
        for i in range(len(points)):
            junction = road.start if i == 0 else road.end if i == len(points) - 1 else None
            if junction is not None and junction in at_junction:
                n = at_junction[junction]
                heights[n] = min(heights[n], z[i])
            else:
                n = len(heights)
                # The ground under a bridge does not hold it down.
                heights.append(1e9 if road.bridge and 0 < i < len(points) - 1 else float(z[i]))
                beside.append([])
                if junction is not None:
                    at_junction[junction] = n
            if mine:
                rise = float(np.hypot(*(points[i] - points[i - 1]))) * STEEPEST[road.kind]
                beside[n].append((mine[-1], rise))
                beside[mine[-1]].append((n, rise))
            mine.append(n)
        numbers[k] = mine
    todo = [(z, n) for n, z in enumerate(heights) if z < 1e8]
    heapq.heapify(todo)
    while todo:
        z, n = heapq.heappop(todo)
        if z > heights[n]:
            continue
        for m, rise in beside[n]:
            if z + rise < heights[m] - 1e-3:
                heights[m] = z + rise
                heapq.heappush(todo, (heights[m], m))
    return {k: np.array([heights[n] for n in mine]) for k, mine in numbers.items()}


allowed = {**highest_allowed({0, 1, 2, 3, 4, 8}), **highest_allowed({RAIL})}

# --- the ground under every road ----------------------------------------------------------------------------------
total, weight, most = np.zeros((NODES, NODES)), np.zeros((NODES, NODES)), np.zeros((NODES, NODES))
for k, road in enumerate(roads):
    if road.bridge or road.tunnel or road.kind == TAXIWAY:
        continue
    points, _ = walk(road.line, 12.0)
    z = read(height, points)
    if k in allowed:
        z = np.minimum(z, allowed[k])
    if len(z) > 4:
        z = ndimage.gaussian_filter1d(out_of_the_trees(z, read(wooded, points)), 6.0 if big(road.kind) else 3.0, mode="nearest")
    whole = 18.0 + road.width / 2
    fades = whole + (34.0 if big(road.kind) else 22.0)
    at = (points + HALF) / 30
    corner = np.floor(at).astype(int)
    for up in range(-2, 4):
        for across in range(-2, 4):
            x, y = corner[:, 0] + across, corner[:, 1] + up
            away = np.hypot(x - at[:, 0], y - at[:, 1]) * 30
            share = smooth_step(np.clip((fades - away) / (fades - whole), 0, 1))
            ok = (x >= 0) & (y >= 0) & (x < NODES) & (y < NODES) & (share > 0)
            # A main road counts for more than a lane beside it, and what is near for more than what is far.
            counts = (1 if road.kind > STREET else 4) * np.exp(-(away / 20) ** 2) * share + 1e-6
            np.add.at(total, (y[ok], x[ok]), (counts * z)[ok])
            np.add.at(weight, (y[ok], x[ok]), counts[ok])
            np.maximum.at(most, (y[ok], x[ok]), share[ok])
graded = most * (1 - flat) * ~sea
ground = height + np.where(weight > 0, total / np.maximum(weight, 1e-9) - height, 0) * graded
print("share graded", float((graded > 0.5).mean()), "most moved", float(np.abs(ground - height).max()))

# --- rivers run downhill ------------------------------------------------------------------------------------------
# Their beds are cut down to the lowest yet passed, at most 8 m, where the survey's cells are wider than the gorge.
by_name = collections.defaultdict(list)
for way in ways:
    if way.tags.get("waterway") in ("river", "stream") and way.tags.get("name") and "tunnel" not in way.tags:
        by_name[way.tags["name"]].append(LineString(way.line))
cut = 0
for lines in by_name.values():
    joined = linemerge(MultiLineString(lines)) if len(lines) > 1 else lines[0]
    for line in getattr(joined, "geoms", [joined]):
        if line.length < 1500:
            continue
        points = np.array([line.interpolate(i * 20.0).coords[0][:2] for i in range(int(line.length / 20))])
        points = points[(np.abs(points) < 61000).all(1)]
        if len(points) < 30:
            continue
        node = nearest_node(points)
        z = ground[node[:, 1], node[:, 0]]
        if np.median(z[:10]) < np.median(z[-10:]):
            node = node[::-1]
        # The bed is the lowest of the nine nodes about each point.
        bed = []
        for x, y in node:
            about = ground[y - 1:y + 2, x - 1:x + 2]
            if about.shape != (3, 3):
                bed.append((y, x))
                continue
            lowest = np.unravel_index(about.argmin(), (3, 3))
            bed.append((y - 1 + lowest[0], x - 1 + lowest[1]))
        y, x = np.array(bed).T
        z = ground[y, x]
        falling = np.maximum(np.minimum.accumulate(ndimage.median_filter(z, 3)), z - 8)
        ok = (falling < z - 0.3) & (flat[y, x] < 0.02) & ~sea[y, x]
        cut += int(ok.sum())
        np.minimum.at(ground, (y[ok], x[ok]), falling[ok])
print("river bed nodes cut", cut)
ground[sea & (flat < 0.5)] = 0

# --- gravel bars that are landed on: level, half a metre over the water, and gently down to it --------------------
rows, columns = np.mgrid[0:NODES, 0:NODES]
easts, norths = columns * 30.0 - HALF, rows * 30.0 - HALF
for (e, n), heading, long, wide in GRAVEL_BARS:
    s, c = np.sin(np.radians(heading)), np.cos(np.radians(heading))
    row, column = int((n + HALF) / 30), int((e + HALF) / 30)
    window = np.s_[row - 25:row + 25, column - 25:column + 25]
    along = (easts[window] - e) * s + (norths[window] - n) * c
    across = np.abs((easts[window] - e) * c - (norths[window] - n) * s)
    away = np.hypot(np.maximum(np.maximum(-along, along - long), 0), np.maximum(across - wide / 2, 0))
    at = round(float(np.median(ground[window][away < 40])) + 0.5, 1)
    ground[window] += (at - ground[window]) * smooth_step(np.clip(1 - (away - 48) / 110, 0, 1))
    print("bar at", e, n, "height", at)

np.save("out/ground.npy", np.maximum(ground, 0).astype(np.float32))
np.save("out/level.npy", flat)
save("strips", strips)
