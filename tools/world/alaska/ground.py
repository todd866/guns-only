"""Step 5. The ground: sea at nought, airfields level, roads graded, rivers running downhill.

out/ground.npy the heights, out/level.npy how far each is part of an airfield, out/strips.pkl the runways and the height
of each.
"""
import collections
import heapq
from types import SimpleNamespace

import numpy as np
from scipy import ndimage
from scipy.sparse import csr_matrix, diags
from scipy.spatial import cKDTree
from shapely.geometry import LineString, MultiLineString
from shapely.ops import linemerge
from shapely.strtree import STRtree

from frame import HALF, NODES, load, nearest_node, save, walk
from place import AIRFIELDS, GRAVEL_BARS, PUBLISHED_HEIGHTS

ways, areas, _ = load("osm")
roads = [SimpleNamespace(start=r[0], end=r[1], line=r[2], kind=r[3], width=r[5], bridge=bool(r[8] & 2), tunnel=bool(r[8] & 4)) for r in load("roads")]
STREET, SERVICE, TRACK, LINK, RAIL, TAXIWAY = 5, 6, 7, 8, 9, 10


def big(kind):
    return kind <= STREET or kind in (LINK, RAIL)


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
paved = np.zeros((NODES, NODES), bool)            # under its paving, where nothing else has a say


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
    paved[under] = True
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

# --- how high every road and railway lies --------------------------------------------------------------------------
# One network, so that all that meet at a junction agree there. First no steeper than such things are built: the survey's
# cells mix the foot of a cliff with its top, which would send the coast road up and down it. Then smooth.
# No road is steeper than the first of these unless the hill it climbs is, over a few hundred metres, and none steeper than
# the second.
STEEPEST = {
    0: (0.055, 0.08), 1: (0.06, 0.09), 2: (0.08, 0.11), 3: (0.09, 0.13), 4: (0.11, 0.15), LINK: (0.07, 0.10), RAIL: (0.02, 0.035),
    STREET: (0.10, 0.25), SERVICE: (0.10, 0.40), TRACK: (0.12, 0.45),
}
SMOOTHINGS = {True: 40, False: 12}    # how often each point takes the mean of its neighbours, for big roads and for others


SIDE_BY_SIDE, SIDE_SLOPE, CLEAR_OF_BRIDGES = 34.0, 0.02, 90.0
LOW = 0.75           # how much the lower of two answers counts for: see below
TRIANGLE = 52.0       # metres across the triangles of the ground, corner to corner
ROOM_UNDER = 5.6      # metres from a road to the top of a bridge over it


def cleaned(z, wood, large):
    """What the survey sees along a road, without the short heaps and holes: cliffs beside it, bridges over it, creeks under
    it. Under trees it sees their tops, and there the lowest near by is taken."""
    z = ndimage.grey_closing(ndimage.grey_opening(z, 11 if large else 5, mode="nearest"), 5, mode="nearest") if len(z) > 11 else z
    return z + (ndimage.minimum_filter1d(z, 5, mode="nearest") - z) * np.clip(wood * 1.3, 0, 1) if len(z) > 4 else z


def steepest(road, z, apart):
    """How steep each piece may be, from the hill as a whole."""
    usual, most = STEEPEST[road.kind]
    hill = ndimage.gaussian_filter1d(z, 5.0 if road.kind in (STREET, SERVICE, TRACK) else 14.0, mode="nearest")
    return np.clip(1.1 * np.abs(np.diff(hill)) / np.maximum(apart, 1.0), usual, most)


# Where a long bridge is several roads, they meet in the air.
at_ends = collections.defaultdict(list)
for road in roads:
    if not road.tunnel:
        at_ends[road.start].append(road.bridge)
        at_ends[road.end].append(road.bridge)
in_the_air = {n for n, bridges in at_ends.items() if len(bridges) > 1 and all(bridges)}


def over_another():
    """The bridges that cross a road or a railway, not only water: (bridge, what is below, share of the way along the
    bridge, metres along what is below)."""
    kept = [k for k, road in enumerate(roads) if not road.tunnel and len(road.line) > 1]
    lines = [LineString(roads[k].line) for k in kept]
    tree = STRtree(lines)
    for k, line in zip(kept, lines):
        if not roads[k].bridge:
            continue
        for o in tree.query(line, "crosses"):
            below = roads[kept[o]]
            if below.bridge or {below.start, below.end} & {roads[k].start, roads[k].end}:
                continue
            where = line.intersection(lines[o])
            for at in getattr(where, "geoms", [where]):
                if at.geom_type == "Point":
                    yield k, kept[o], line.project(at) / line.length, lines[o].project(at)


def profiles():
    """For each road: points along it, and the height of each."""
    lines, numbers, at_junction = {}, {}, {}
    survey, free, busy = [], [], []
    ends, others, apart, rise = [], [], [], []
    for k, road in enumerate(roads):
        if road.tunnel or road.kind == TAXIWAY:
            continue
        points, _ = walk(road.line, 12.0)
        if len(points) < 2:
            continue
        z = cleaned(read(height, points), read(wooded, points), big(road.kind) and road.kind != STREET)
        mine = []
        for i in range(len(points)):
            junction = road.start if i == 0 else road.end if i == len(points) - 1 else None
            if junction is not None and junction in at_junction:
                n = at_junction[junction]
                survey[n] = min(survey[n], z[i])
                busy[n] |= big(road.kind)
            else:
                n = len(survey)
                survey.append(z[i])
                # The ground under a bridge does not hold it down.
                free.append(road.bridge and (junction is None or junction in in_the_air))
                busy.append(big(road.kind))
                if junction is not None:
                    at_junction[junction] = n
            mine.append(n)
        long = np.hypot(*np.diff(points, axis=0).T)
        lines[k], numbers[k] = points, np.array(mine)
        ends.append(mine[:-1])
        others.append(mine[1:])
        apart.append(long)
        rise.append(long * steepest(road, z, long))
    survey, free, busy = np.array(survey), np.array(free), np.array(busy)
    ends, others, apart, rise = (np.concatenate(v) for v in (ends, others, apart, rise))

    # Two that run side by side nearer than the ground's nodes lie at much the same height, for it cannot show a step
    # between them. Near a bridge over another road one is above the other, and they are let be.
    place, ahead, kind_at = np.zeros((len(survey), 2)), np.zeros((len(survey), 2)), np.zeros(len(survey), int)
    for k in lines:
        way = np.gradient(lines[k], axis=0)
        place[numbers[k]], ahead[numbers[k]], kind_at[numbers[k]] = lines[k], way / np.maximum(np.hypot(*way.T), 1e-6)[:, None], roads[k].kind
    overs = [o for o in over_another() if o[0] in lines and o[1] in lines]
    bridges = np.unique(np.concatenate([numbers[k] for k, *_ in overs]))
    clear = np.flatnonzero(cKDTree(place[bridges]).query(place)[0] > CLEAR_OF_BRIDGES)
    pairs = clear[cKDTree(place[clear]).query_pairs(SIDE_BY_SIDE, output_type="ndarray")]
    # Not two small ones, which may climb a hill in turns that lie close above each other.
    main, large = (np.isin(kind_at, kinds) for kinds in ((0, 1, 2, LINK, RAIL), (0, 1, 2, 3, 4, STREET, SERVICE, LINK, RAIL)))
    a, b = pairs.T
    between = place[b] - place[a]
    # Beside it, and not further along the same road.
    beside_it = np.maximum(np.abs((between * ahead[a]).sum(1)), np.abs((between * ahead[b]).sum(1))) < 0.5 * np.hypot(*between.T)
    pairs = pairs[beside_it & (main[a] & large[b] | large[a] & main[b])]
    apart_too = np.maximum(np.hypot(*(place[pairs[:, 0]] - place[pairs[:, 1]]).T), 1.0)
    joined = len(ends)
    ends, others = np.r_[ends, pairs[:, 0]], np.r_[others, pairs[:, 1]]
    apart, rise = np.r_[apart, apart_too], np.r_[rise, apart_too * SIDE_SLOPE]

    # The highest that lies nowhere above the survey and climbs no faster than it may, the lowest that lies nowhere below
    # it, and something between: nearer the lower, for what the survey gets wrong beside a road is mostly too high.
    beside = [[] for _ in survey]
    for a, b, r in zip(ends.tolist(), others.tolist(), rise.tolist()):
        beside[a].append((b, r))
        beside[b].append((a, r))

    def no_higher_than(z):
        z = z.tolist()
        todo = [(v, n) for n, v in enumerate(z) if v < 1e8]
        heapq.heapify(todo)
        while todo:
            v, n = heapq.heappop(todo)
            if v > z[n]:
                continue
            for m, r in beside[n]:
                if v + r < z[m] - 1e-3:
                    z[m] = v + r
                    heapq.heappush(todo, (z[m], m))
        return np.array(z)

    z = LOW * no_higher_than(np.where(free, 1e9, survey)) - (1 - LOW) * no_higher_than(np.where(free, 1e9, -survey))

    # A bridge is straight from bank to bank, now and after every smoothing.
    spans = [(numbers[k], np.r_[0, np.cumsum(np.hypot(*np.diff(lines[k], axis=0).T))]) for k in lines if roads[k].bridge]
    inner = np.concatenate([n[1:-1] for n, _ in spans])
    first = np.concatenate([np.full(len(n) - 2, n[0]) for n, _ in spans])
    last = np.concatenate([np.full(len(n) - 2, n[-1]) for n, _ in spans])
    share = np.concatenate([a[1:-1] / a[-1] for _, a in spans])

    def straighten():
        z[inner] = z[first] + (z[last] - z[first]) * share

    straighten()
    held = on_paving(np.concatenate([lines[k] for k in lines]), np.concatenate([numbers[k] for k in lines]), len(z))
    weight = 1 / np.maximum(apart, 1.0)
    total = np.bincount(ends, weight, len(z)) + np.bincount(others, weight, len(z))

    def smooth(z, turns, floor):
        for turn in turns:
            mean = (np.bincount(ends, weight * z[others], len(z)) + np.bincount(others, weight * z[ends], len(z))) / total
            moves = ~held & (busy | (turn < SMOOTHINGS[False]))
            z[moves] = np.maximum(0.5 * (z[moves] + mean[moves]), floor[moves])
            straighten()

    floor = np.full(len(z), -1e9)
    smooth(z, range(max(SMOOTHINGS.values())), floor)

    # Room to pass under. The ends of a bridge are lifted until it has that, and the ways on to it climb to meet them.
    walked = {k: np.r_[0, np.cumsum(np.hypot(*np.diff(lines[k], axis=0).T))] for k in lines}
    climbs = [[] for _ in z]
    for a, b, r, d in zip(ends[:joined].tolist(), others[:joined].tolist(), rise[:joined].tolist(), apart[:joined].tolist()):
        climbs[a].append((b, r, d))
        climbs[b].append((a, r, d))

    def way_on(n):
        """What lies on the ground within a triangle's length of the end of a bridge. It must be as high as the deck, or
        the slope up to the deck would run on past its end and stand out of it."""
        seen, todo = {n: 0.0}, [n]
        while todo:
            m = todo.pop()
            for o, _, d in climbs[m]:
                if not free[o] and seen[m] + d < TRIANGLE and seen[m] + d < seen.get(o, 1e9):
                    seen[o] = seen[m] + d
                    todo.append(o)
        return list(seen)

    for _ in range(4):
        short = 0
        for k, below, share_along, metres in overs:
            first_end, last_end = numbers[k][0], numbers[k][-1]
            deck = z[first_end] + (z[last_end] - z[first_end]) * share_along
            lack = np.interp(metres, walked[below], z[numbers[below]]) + ROOM_UNDER - deck
            if lack > 0.05:
                short += 1
                for n in (first_end, last_end):
                    up = z[n] + lack
                    for m in way_on(n):
                        floor[m] = max(floor[m], up)
        floor[held] = -1e9
        # No approach is steeper than it may be.
        reach = floor.copy()
        todo = [(-v, n) for n, v in enumerate(reach.tolist()) if v > -1e8]
        heapq.heapify(todo)
        while todo:
            v, n = heapq.heappop(todo)
            if -v < reach[n]:
                continue
            for m, r, _ in climbs[n]:
                if -v - r > max(reach[m], z[m]):
                    reach[m] = -v - r
                    heapq.heappush(todo, (v + r, m))
        z = np.where(held, z, np.maximum(z, reach))
        straighten()
        smooth(z, range(8), floor)
    print("bridges too low over a road, before the last lift", short)
    return {k: (lines[k], z[numbers[k]]) for k in lines}


def on_paving(points, numbers, count):
    """Which of the points lie on an airfield, whose height is already settled."""
    node = nearest_node(points)
    held = np.zeros(count, bool)
    held[numbers] = paved[node[:, 1], node[:, 0]]
    return held


profile = profiles()
save("profile", profile)      # for whoever looks into it

# --- rivers run downhill ------------------------------------------------------------------------------------------
# Their beds are cut down to the lowest yet passed, at most 8 m, where the survey's cells are wider than the gorge.
by_name = collections.defaultdict(list)
for way in ways:
    if way.tags.get("waterway") in ("river", "stream") and way.tags.get("name") and "tunnel" not in way.tags:
        by_name[way.tags["name"]].append(LineString(way.line))
cut = 0
wet = sea | (by_node((cover == 5).astype(np.float32)) > 0.5)      # where water lies, which roads should not lift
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
        z = height[node[:, 1], node[:, 0]]
        if np.median(z[:10]) < np.median(z[-10:]):
            node = node[::-1]
        # The bed is the lowest of the nine nodes about each point.
        bed = []
        for x, y in node:
            about = height[y - 1:y + 2, x - 1:x + 2]
            if about.shape != (3, 3):
                bed.append((y, x))
                continue
            lowest = np.unravel_index(about.argmin(), (3, 3))
            bed.append((y - 1 + lowest[0], x - 1 + lowest[1]))
        y, x = np.array(bed).T
        wet[y, x] = True
        z = height[y, x]
        falling = np.maximum(np.minimum.accumulate(ndimage.median_filter(z, 3)), z - 8)
        ok = (falling < z - 0.3) & (flat[y, x] < 0.02) & ~sea[y, x]
        cut += int(ok.sum())
        np.minimum.at(height, (y[ok], x[ok]), falling[ok])
print("river bed nodes cut", cut)
height[sea & (flat < 0.5)] = 0

# --- the ground under every road ----------------------------------------------------------------------------------
# The ground is triangles between nodes 30 m apart, and a road crosses them anyhow. So the nodes are asked for together:
# whatever heights put the surface itself, at the middle of every road and at both its edges, where the road is to lie,
# and move the land as little and as gently as that allows.
WEIGHT = {3: 0.4, 4: 0.3, LINK: 0.3, STREET: 0.12, SERVICE: 0.04, TRACK: 0.015, RAIL: 0.4}     # the biggest count for 1
KEEP, GENTLE, KEEP_WATER = 0.001, 0.003, 0.1      # what moving a node costs, and moving it otherwise than its neighbour
EVENLY = 170.0                     # what a change of the error from one point to the next, 6 m on, costs
AT_A_DECK = 8.0                    # how much more it counts where a bridge begins
UNDER_A_BRIDGE = 1.2               # metres of air that the ground must leave under the middle of a deck


def corners_of(points):
    """The three nodes that the surface at each point hangs from, and the share of each: as Ground::height has it."""
    at = (points + HALF) / 30
    column, row = np.clip(np.floor(at).astype(int), 0, NODES - 2).T
    u, v = (at - np.stack([column, row], 1)).T
    low = u + v <= 1
    node = row * NODES + column
    nodes = np.stack([np.where(low, node, node + NODES + 1), np.where(low, node + 1, node + NODES), np.where(low, node + NODES, node + 1)], 1)
    shares = np.stack([np.where(low, 1 - u - v, u + v - 1), np.where(low, u, 1 - u), np.where(low, v, 1 - v)], 1)
    return nodes, shares


def solved(matrix, right, start):
    """x where matrix @ x = right, by conjugate gradients. Written out, because a library may add in an order that depends on
    how many processors there are, and then the map would not come out the same twice."""
    def dot(a, b):
        return float(np.sum(a * b))

    scale = 1 / matrix.diagonal()
    x = start.copy()
    left = right - matrix @ x
    way = scale * left
    size, enough = dot(left, way), 1e-14 * dot(right, right)
    for _ in range(5000):
        if dot(left, left) <= enough:
            return x
        turned = matrix @ way
        step = size / dot(way, turned)
        x += step * way
        left -= step * turned
        fresh = scale * left
        size, before = dot(left, fresh), size
        way = fresh + (size / before) * way
    raise ArithmeticError("the roads could not be laid")


def lay_roads(ground):
    places, wanted, counts, under, follows, room = [], [], [], [], [], []
    for k, (points, z) in profile.items():
        road = roads[k]
        long = np.hypot(*np.diff(points, axis=0).T)
        along = np.r_[0, np.cumsum(long)]
        stops = np.linspace(0, along[-1], max(2, int(np.ceil(along[-1] / 6.0)) + 1))
        middle = np.stack([np.interp(stops, along, points[:, 0]), np.interp(stops, along, points[:, 1])], 1)
        level = np.interp(stops, along, z)
        way = np.gradient(middle, axis=0)
        way /= np.maximum(np.hypot(*way.T), 1e-6)[:, None]
        right = np.stack([way[:, 1], -way[:, 0]], 1) * (road.width / 2 + 1.0)
        for side in (-1, 0, 1):
            places.append(middle + right * side)
            wanted.append(level)
            count = np.full(len(level), WEIGHT.get(road.kind, 1.0) * (1.0 if side == 0 else 0.9))
            # A deck begins just where the ground is there, and that must be right.
            for end, n in ((0, road.start), (-1, road.end)):
                if any(at_ends[n]):
                    count[end] *= AT_A_DECK
            counts.append(count)
            # Only the ends of a bridge rest on the ground.
            above = np.full(len(level), road.bridge)
            above[[0, -1]] = [road.bridge and n in in_the_air for n in (road.start, road.end)]
            under.append(above)
            room.append(np.minimum(UNDER_A_BRIDGE, 0.03 * np.minimum(stops, stops[-1] - stops)))
            # Whether the one before it is the point before it along the same line, with ground under both.
            follows.append(np.r_[False, ~above[1:] & ~above[:-1]])
    places, wanted, counts, under, follows, room = (np.concatenate(v) for v in (places, wanted, counts, under, follows, room))
    nodes, shares = corners_of(places)

    # Those nodes, and two about each for the land to come down over.
    used = np.zeros((NODES, NODES), bool)
    used.reshape(-1)[nodes[~under].ravel()] = True
    used.reshape(-1)[nodes[under].ravel()] = True
    used = ndimage.binary_dilation(used, iterations=2)
    movable = used & ~paved
    number = np.full(NODES * NODES, -1)
    number[movable.ravel()] = np.arange(movable.sum())
    count = int(movable.sum())

    old = ground.reshape(-1).astype(float)
    gap = wanted - (old[nodes] * shares).sum(1)
    pair_a, pair_b = [], []
    grid = np.arange(NODES * NODES).reshape(NODES, NODES)
    for a, b in ((grid[:, :-1], grid[:, 1:]), (grid[:-1], grid[1:])):
        a, b = a.ravel(), b.ravel()
        # A shore may be steep: raised land does not lift the water beside it.
        near = ((number[a] >= 0) | (number[b] >= 0)) & ~wet.reshape(-1)[a] & ~wet.reshape(-1)[b]
        pair_a.append(a[near])
        pair_b.append(b[near])
    pair_a, pair_b = np.concatenate(pair_a), np.concatenate(pair_b)

    def matrix(nodes, shares):
        row = np.repeat(np.arange(len(nodes)), nodes.shape[1])
        column, value = number[nodes].ravel(), shares.ravel()
        ok = column >= 0
        return csr_matrix((value[ok], (row[ok], column[ok])), (len(nodes), count))

    on_road = matrix(nodes, shares)
    # A wheel feels how the height changes and not how high it is, so being out by the same all along costs less.
    after = np.flatnonzero(follows)
    change = on_road[after] - on_road[after - 1]
    change_gap, change_counts = gap[after] - gap[after - 1], EVENLY * np.minimum(counts[after], counts[after - 1])
    between = matrix(np.stack([pair_a, pair_b], 1), np.tile([1.0, -1.0], (len(pair_a), 1)))
    # Water stays where it is, except right under a road.
    keep = np.where(wet.reshape(-1)[movable.ravel()], KEEP_WATER, KEEP)
    move = np.zeros(count)
    for turn in range(6):
        # Under a bridge the ground is only asked for where it would be in the way.
        now = (old[nodes] * shares).sum(1) + on_road @ move
        in_the_way = under & (now > wanted - room)
        w = np.where(under, np.where(in_the_way, 3.0 * counts, 0.0), counts)
        target = gap - np.where(under, room, 0.0)
        normal = on_road.T @ diags(w) @ on_road + change.T @ diags(change_counts) @ change + GENTLE * (between.T @ between) + diags(keep)
        move = solved(normal, on_road.T @ (w * target) + change.T @ (change_counts * change_gap), move)
    left = on_road @ move - gap
    ok = ~under
    print("roads laid on", count, "nodes; off by", float(np.sqrt((left[ok] ** 2).mean())), "m, 99 in 100 by less than", float(np.percentile(np.abs(left[ok]), 99)), "most moved", float(np.abs(move).max()))
    out = old.copy()
    out[movable.ravel()] += move
    return out.reshape(NODES, NODES)


ground = np.maximum(lay_roads(height), 0)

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
np.save("out/level.npy", np.maximum(flat * (flat < 0.98), paved))
save("strips", strips)
