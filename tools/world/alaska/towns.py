"""Step 7. Buildings, car parks, aprons, small airstrips, and what stands about: out/alaska.gwt.

The format is in core/assets/world/FORMAT.md. Footprints are surveyed. Heights are too for about a thousand buildings;
the rest are invented here from what the building is and how large.
"""
import collections
import math
import struct
from collections import namedtuple
from concurrent.futures import ProcessPoolExecutor

import mapbox_earcut as earcut
import numpy as np
import zstandard
from rasterio.features import rasterize
from shapely.geometry import Point, Polygon, box
from shapely.ops import unary_union
from shapely.prepared import prep
from shapely.strtree import STRtree

import standing
from frame import HALF, load, nearest_node
from place import CITY_CORES, DOCK_YARD, FARMS_NORTH_OF, HEIGHTS, MILITARY, NAME, NOT_AIRSTRIPS, RUNWAYS, TOWERS_ON_A_BLOCK, WALLS
from shapes import heading, long_box
from standing import AIRCRAFT, Thing

HOUSE, BLOCK, SHED, HANGAR, TOWER, BARN, TANK, TRAILER, MAST, GLASSHOUSE, PYLON, SILO, FENCE = range(13)
CAR_PARK, APRON = 0, 1
GATE_ROOM = 1.0          # metres between a road and the end of a fence, on each side
SQUARE = 3840.0          # the file is in squares of this many metres, 32 by 32
HOMES = ("house", "detached", "residential", "semidetached_house", "cabin", "bungalow", "terrace", "duplex")

Road = namedtuple("Road", "line width")

ways, areas, nodes = load("osm")
strips = load("strips")
buildings = [a for a in areas if "building" in a.tags]
fields = STRtree([Polygon(outer) for a in areas if a.tags.get("landuse") in ("farmland", "farmyard", "meadow") for outer, _ in a.rings])


def on_map(points):
    return (np.abs(points) < HALF - 60).all()


def number(text, usual=None):
    try:
        return float(str(text).replace("'", "").replace("m", "").split(";")[0])
    except Exception:
        return usual


# --- a footprint as boxes -----------------------------------------------------------------------------------------
def largest_box(free, left, first):
    """In a grid of cells that may be used, the largest rectangle of them of which more than half are still `left`:
    (cells, west, south, east, north)."""
    best = (0,)
    above = np.zeros(free.shape[1], int)
    for y in range(free.shape[0]):
        above = np.where(free[y] > 0, above + 1, 0)
        open_from = []
        for x in range(free.shape[1] + 1):
            high = above[x] if x < free.shape[1] else 0
            west = x
            while open_from and open_from[-1][1] >= high:
                west, tall = open_from.pop()
                cells = tall * (x - west)
                if cells > best[0] and (first or left[y - tall + 1:y + 1, west:x].sum() > 0.5 * cells):
                    best = (cells, west, y - tall + 1, x, y + 1)
            open_from.append((west, high))
    return best


def boxes(outer, inner, area):
    """Boxes that fill a footprint: (east, north, heading, length, width) of each."""
    shape = Polygon(outer).minimum_rotated_rectangle
    if shape.geom_type != "Polygon":
        return []
    corners = np.array(shape.exterior.coords)[:4]
    side, other = corners[1] - corners[0], corners[2] - corners[1]
    length, width = np.hypot(*side), np.hypot(*other)
    if length < width:
        side, length, width = other, width, length
    if width < 1.5:
        return []
    along = side / length
    turn = heading(along) % math.pi
    middle = corners.mean(0)
    full = area / (length * width)
    if full > 0.80 or area < 170 or length > 400:
        k = 1 if full > 0.8 else 0.93
        return [(middle[0], middle[1], turn, length * k, width * k)]
    # A crooked one: draw it on a grid that lies along it, and take the largest box again and again.
    across = np.array([along[1], -along[0]])
    cell = max(1.0, math.sqrt(length * width) / 45)
    columns, rows = max(int(length / cell), 2), max(int(width / cell), 2)
    cell_long, cell_wide = length / columns, width / rows

    def on_grid(ring):
        return np.stack([((ring - middle) @ along + length / 2) / cell_long, ((ring - middle) @ across + width / 2) / cell_wide], 1).tolist()

    free = rasterize([({"type": "Polygon", "coordinates": [on_grid(outer)] + [on_grid(hole) for hole in inner]}, 1)], out_shape=(rows, columns), fill=0, dtype=np.uint8)
    left, total, found = free.copy(), free.sum(), []
    while left.sum() > 0.06 * total and len(found) < 7:
        best = largest_box(free, left, not found)
        if best[0] * cell_long * cell_wide < 18:
            break
        _, west, south, east, north = best
        if left[south:north, west:east].sum() == 0:
            break
        left[south:north, west:east] = 0
        free[south:north, west:east] = 0
        u, v = (west + east) / 2 * cell_long - length / 2, (south + north) / 2 * cell_wide - width / 2
        long, wide = (east - west) * cell_long, (north - south) * cell_wide
        at = middle + along * u + across * v
        found.append((at[0], at[1], turn if long >= wide else (turn + math.pi / 2) % math.pi, max(long, wide), min(long, wide)))
    return found or [(middle[0], middle[1], turn, length * 0.85, width * 0.85)]


def towers_on_a_block(outer, block, towers):
    middle, along, across, length, width = long_box(Polygon(outer))
    turn = heading(along) % math.pi
    out = [(*middle, turn, length * 0.96, width * 0.96, block)]
    for u, v, height in towers:
        out.append((*(middle + along * u * length + across * v * width), turn, min(length * 0.26, 30.0), min(width * 0.42, 24.0), height))
    return out


# --- what a building is, and how tall -----------------------------------------------------------------------------
def kind_and_height(tags, area, at, floors, height, by_farmland, rng):
    """From what the map says of it, and chance where that is little."""
    what = tags["building"]
    side = math.sqrt(area)
    if what in ("static_caravan", "mobile_home") or (what in ("yes", "house", "residential") and 45 < area < 110 and rng.random() < 0.08):
        kind, guess = TRAILER, 3.4
    elif what == "hangar" or tags.get("aeroway") == "hangar":
        kind, guess = HANGAR, min(6 + side * 0.16, 19)
    elif what == "greenhouse":
        kind, guess = GLASSHOUSE, 3.6
    elif what in ("storage_tank", "silo"):
        kind, guess = TANK, 9
    elif what in ("barn", "farm_auxiliary", "stable", "cowshed") or (by_farmland and 160 < area < 1500 and rng.random() < 0.5):
        kind, guess = BARN, 6.5 + side * 0.12
    elif floors and floors >= 8 or height and height > 28:
        kind, guess = TOWER, (floors or 8) * 3.6 + 2
    elif what in HOMES or (what == "yes" and area < 420):
        kind, guess = HOUSE, (5.0 + rng.random() * 2.6 + min(area, 300) * 0.004) if area > 70 else 3.6
    elif what in ("shed", "garage", "garages", "carport") and area < 200:
        kind, guess = HOUSE, 3.7
    elif what in ("industrial", "warehouse", "manufacture", "storage", "service") or (what == "yes" and area > 1500 and rng.random() < 0.45):
        kind, guess = SHED, 6.5 + min(side * 0.07, 6)
    else:
        kind, guess = BLOCK, 4.8 + min(side * 0.05, 3.2) + (3.3 if rng.random() < 0.25 and area < 3000 else 0)
    if what == "apartments" and not floors:
        guess = 9.5 + rng.random() * 2
    # The middle of the city is taller than its survey says: most of it has no height there at all.
    from_core = min(np.hypot(*(at - middle)) / reach for middle, reach in CITY_CORES)
    if kind == BLOCK and not floors and not height and from_core < 1 and area > 350 and rng.random() < 0.55 * (1 - from_core) + 0.15:
        stories = int(3 + rng.integers(0, 6) * (1 - from_core * 0.5))
        guess = stories * 3.6 + 1
        if stories >= 7:
            kind = TOWER
    if floors and kind != TOWER:
        guess = floors * 3.2 + (1.8 if kind == HOUSE else 0.8)
    return kind, height or guess


def raise_building(k):
    """One building of the map as boxes. The same building always comes out the same, whatever else is in the map."""
    building = buildings[k]
    tags, rng, out = building.tags, np.random.default_rng(building.id), []
    for outer, inner in building.rings:
        if len(outer) < 4 or not on_map(outer):
            continue
        shape = Polygon(outer)
        if shape.area < 14 or HEIGHTS.get(building.id) == 0:
            continue
        # Nothing hidden on the base is shown, though it is on the public map.
        if tags["building"] in ("roof", "ruins", "no", "collapsed") or tags.get("military") in ("bunker", "ammunition"):
            continue
        at = outer.mean(0)
        by_farmland = len(fields.query(shape.centroid.buffer(160))) > 0 and at[1] > FARMS_NORTH_OF
        height = HEIGHTS.get(building.id, number(tags.get("height")))
        kind, height = kind_and_height(tags, shape.area, at, number(tags.get("building:levels")), height, by_farmland, rng)
        walls = WALLS.get(building.id, -1)
        if building.id in TOWERS_ON_A_BLOCK:
            out += [Thing(*part, kind, walls) for part in towers_on_a_block(outer, *TOWERS_ON_A_BLOCK[building.id])]
            continue
        for part in boxes(outer, inner, shape.area):
            # The wings of a house are lower than the house.
            wing = kind == HOUSE and part[3] * part[4] <= 0.4 * shape.area
            out.append(Thing(*part, height * (0.8 if wing else 1), kind, walls))
    return out


# --- the fence, and its gates -------------------------------------------------------------------------------------
def crossings(a, b, roads_near):
    """Where roads cross a straight piece of fence: how far along it, and half the width of the gap that each needs."""
    d = b - a
    length = np.hypot(*d)
    for road in roads_near:
        for p, q in zip(road.line[:-1], road.line[1:]):
            e = q - p
            cross = d[0] * e[1] - d[1] * e[0]
            if abs(cross) < 1e-9:
                continue
            along = ((p[0] - a[0]) * e[1] - (p[1] - a[1]) * e[0]) / cross
            on_road = ((p[0] - a[0]) * d[1] - (p[1] - a[1]) * d[0]) / cross
            if 0 <= along <= 1 and 0 <= on_road <= 1:
                slant = abs(cross) / (length * np.hypot(*e))
                yield along * length, (road.width / 2 + GATE_ROOM) / max(slant, 0.35), e / np.hypot(*e), road.width


def airfield_fence():
    """The fence of the first military airfield, in straight lengths. Where a road goes through there is a gap, and a gate
    of two leaves that stands open along the road."""
    middle, reach = MILITARY[0]
    lines = [w.line for w in ways if w.tags.get("barrier") == "fence" and np.hypot(*(w.line.mean(0) - middle)) < reach]
    through = [r for r in (Road(np.asarray(line), width) for _, _, line, _, _, width, _, _, flags in load("roads") if not flags & 4) if np.hypot(*(r.line - middle).T).min() < reach + 1000]
    out, gates = [], []

    def length_of_fence(a, b):
        d = b - a
        length = float(np.hypot(*d))
        pieces = max(int(np.ceil(length / 60)), 1)
        if length >= 1.5:
            for k in range(pieces):
                at = a + d * ((k + 0.5) / pieces)
                out.append(Thing(at[0], at[1], heading(d) % math.pi, length / pieces, 0.25, 2.5, FENCE))

    for line in lines:
        walked = np.r_[0, np.cumsum(np.hypot(*np.diff(line, axis=0).T))]
        gaps = []
        for a, b, before in zip(line[:-1], line[1:], walked):
            for along, half, way, width in crossings(a, b, through):
                gaps.append((before + along - half, before + along + half))
                gates.append((a + (b - a) * (along / np.hypot(*(b - a))), way, width))
        for a, b, before in zip(line[:-1], line[1:], walked):
            length = np.hypot(*(b - a))
            start = before
            for low, high in sorted(gaps) + [(before + length, math.inf)]:
                low = min(low, before + length)
                if low > start:
                    length_of_fence(a + (b - a) * ((start - before) / length), a + (b - a) * ((low - before) / length))
                start = max(start, min(high, before + length))
    seen = []
    for at, way, width in gates:
        if any(np.hypot(*(at - other)) < 6 for other in seen):
            continue
        seen.append(at)
        side = np.array([way[1], -way[0]])
        leaf = max(width / 2 + GATE_ROOM, 2.0)
        for hand in (-1, 1):
            post = at + side * hand * (width / 2 + GATE_ROOM)
            length_of_fence(post, post + way * leaf)
    print("gates", len(seen), [tuple(np.round(at).astype(int).tolist()) for at in seen])
    return out


# --- tanks, masts, pylons ------------------------------------------------ ------------------------------------------------------------------------------
def other_things():
    base = prep(unary_union([Polygon(outer).buffer(0) for a in areas if a.tags.get("landuse") == "military" or a.tags.get("military") in ("base", "airfield") for outer, _ in a.rings]))
    out = []
    for area in areas:
        what = area.tags.get("man_made")
        if what not in ("storage_tank", "silo", "gasometer", "tank") or "building" in area.tags:
            continue
        for outer, _ in area.rings:
            at = outer.mean(0)
            # Those of the base are left out on purpose, though they are on the public map.
            if not on_map(outer) or base.contains(Point(at)):
                continue
            radius = math.sqrt(Polygon(outer).area / math.pi)
            if radius >= 2:
                silo = what == "silo"
                out.append(Thing(at[0], at[1], 0.0, 2 * radius, 2 * radius, 14.0 if silo else min(4 + radius * 0.75, 15), SILO if silo else TANK))

    # A pylon stands across its line.
    line_at = {}
    for way in ways:
        if way.tags.get("power") == "line" and len(way.line) > 1:
            for k, p in enumerate(way.line):
                d = way.line[min(k + 1, len(way.line) - 1)] - way.line[max(k - 1, 0)]
                line_at[round(p[0], 1), round(p[1], 1)] = heading(d) % math.pi
    for node in nodes:
        tags, at = node.tags, node.at
        if not on_map(at):
            continue
        if tags.get("power") == "tower":
            out.append(Thing(at[0], at[1], line_at.get((round(at[0], 1), round(at[1], 1)), 0.0), 1.0, 1.0, 24.0, PYLON))
        elif tags.get("man_made") in ("mast", "tower") and tags.get("tower:type", tags.get("mast:type")) == "communication" or tags.get("man_made") == "chimney":
            if not base.contains(Point(at)):
                out.append(Thing(at[0], at[1], 0.0, 2.4, 2.4, min(number(tags.get("height"), 42.0) or 42.0, 126.0), MAST))

    out += airfield_fence()
    return out


# --- paving, as triangles -----------------------------------------------------------------------------------------
def pieces(shape, least):
    return [p for p in getattr(shape, "geoms", [shape]) if p.geom_type == "Polygon" and p.area > least]


def triangles(polygon):
    rings = [np.array(ring.coords)[:-1] for ring in (polygon.exterior, *polygon.interiors)]
    corners = np.concatenate(rings)
    ends = np.cumsum([len(r) for r in rings]).astype(np.uint32)
    out = []
    for t in corners[earcut.triangulate_float64(corners, ends).reshape(-1, 3)]:
        # All one way round.
        if (t[1][0] - t[0][0]) * (t[2][1] - t[0][1]) - (t[1][1] - t[0][1]) * (t[2][0] - t[0][0]) > 0:
            t = t[::-1]
        out.append(t)
    return out


def paved_lots():
    level = np.load("out/level.npy")
    lots = []
    for area in areas:
        tags = area.tags
        apron = tags.get("aeroway") == "apron"
        car_park = tags.get("amenity") == "parking" and tags.get("parking") not in ("underground", "multi-storey")
        if not (apron or car_park):
            continue
        for outer, inner in area.rings:
            if len(outer) < 4 or not on_map(outer):
                continue
            shape = Polygon(outer, inner).buffer(0).simplify(0.4)
            if shape.area < 200 or tags.get("surface") in ("grass", "ground"):
                continue
            node = nearest_node(outer)
            flat = apron and (level[node[:, 1], node[:, 0]] > 0.999).all()
            lots += [(APRON if apron else CAR_PARK, part, flat) for part in getattr(shape, "geoms", [shape])]
    return lots


def lay_lot(job):
    """Its triangles, cut where the ground's own triangles meet, or only at the edges of the squares if it is level."""
    kind, shape, flat = job
    west, south, east, north = shape.bounds
    side = SQUARE if flat else 30
    out = []

    def span(low, high):
        return range(int((low + HALF) // side), int((high + HALF) // side) + 1)

    if flat:
        for i in span(west, east):
            for j in span(south, north):
                for part in pieces(shape.intersection(box(i * side - HALF, j * side - HALF, (i + 1) * side - HALF, (j + 1) * side - HALF)), 1):
                    out += triangles(part)
        return kind, out
    for j in span(south, north):
        for i in span(west, east):
            a, b = i * 30 - HALF, j * 30 - HALF
            for corners in (((a, b), (a + 30, b), (a, b + 30)), ((a + 30, b), (a + 30, b + 30), (a, b + 30))):
                for part in pieces(shape.intersection(Polygon(corners)), 0.8):
                    out += triangles(part)
    return kind, out


# --- the file -----------------------------------------------------------------------------------------------------
def choose_walls(rows, west, south):
    """The game takes the walls of a tower from chance, and chance from where it stands. So a building whose walls are
    known is moved by up to half a metre until chance gives it the right ones. This is `mixed` in land.wgsl."""
    whole = 0xFFFFFFFF

    def mixed(x, y, seed):
        h = ((x & whole) * 0x9E3779B1 & whole) ^ ((y & whole) * 0x85EBCA77 & whole) ^ (seed * 0xC2B2AE3D & whole)
        h = (h ^ h >> 15) * 0x2C1B3C6D & whole
        h = (h ^ h >> 12) * 0x297A2D39 & whole
        return h ^ h >> 15

    middle = int(SQUARE * 8)      # of a square, in sixteenths of a metre
    for k in np.nonzero(rows[:, 7] >= 0)[0]:
        x, y = int(np.rint((rows[k, 0] - west[k]) * 16)), int(np.rint((rows[k, 1] - south[k]) * 16))
        for step in range(1, 400):
            u, v = x + step % 20 - 10, y + step // 20 - 10
            if min(int((mixed(u - middle, v - middle, 700) & 0xFFFFFF) / 16777215.0 * 7), 6) == rows[k, 7]:
                rows[k, 0], rows[k, 1] = west[k] + u / 16, south[k] + v / 16
                break


def halves(v):
    """16 bits each: all the low bytes and then all the high ones, which packs better."""
    v = v.astype(np.uint16)
    return (v & 255).astype(np.uint8).tobytes() + (v >> 8).astype(np.uint8).tobytes()


def whole_steps(v, steps, most):
    return np.clip(np.rint(v * steps), 0, most)


def things_part(things):
    def square(t):
        return int((t.north + HALF) // SQUARE) * 32 + int((t.east + HALF) // SQUARE)

    things.sort(key=lambda t: (square(t), -(max(t.length, t.height) * 4 + t.width)))
    rows = np.array(things)
    squares = np.array([square(t) for t in things])
    west, south = (squares % 32) * SQUARE - HALF, (squares // 32) * SQUARE - HALF
    choose_walls(rows, west, south)
    east, north, turn, length, width, height, kind, _ = rows.T
    # A box is the same from both ends and an aircraft is not: 100 metres too tall means the other way round.
    height = height + np.where(np.isin(kind, AIRCRAFT) & (turn >= math.pi), 100.0, 0.0)
    return b"".join([
        np.bincount(squares, minlength=1024).astype("<u4").tobytes(),
        halves(whole_steps(east - west, 16, 61439)), halves(whole_steps(north - south, 16, 61439)),
        halves(whole_steps(turn / math.pi % 1.0, 65536, 65535)),
        halves(whole_steps(length, 4, 65535)), halves(whole_steps(width, 4, 65535)),
        whole_steps(height, 2, 255).astype(np.uint8).tobytes(), kind.astype(np.uint8).tobytes(),
    ])


def lots_part(lots):
    corners = [np.array(t).reshape(-1, 2) for _, t in lots]
    origins = np.array([np.rint(c[0] * 4) for c in corners]).astype(np.int64)
    steps = np.concatenate([np.rint(c * 4).astype(np.int64) - o for c, o in zip(corners, origins)])
    assert np.abs(steps).max() < 32768
    return len(steps), b"".join([
        bytes([kind for kind, _ in lots]), np.array([len(c) // 3 for c in corners], "<u2").tobytes(),
        origins[:, 0].astype("<i4").tobytes(), origins[:, 1].astype("<i4").tobytes(), halves(steps[:, 0]), halves(steps[:, 1]),
    ])


def strips_part(small):
    ends = np.array([[*s["start"], *s["end"]] for s in small])
    return b"".join(np.rint(ends[:, k] * 4).astype("<i4").tobytes() for k in range(4)) + bytes([min(int(s["width"] * 2), 255) for s in small]) + bytes([0 if any(w in s["surface"] for w in ("grass", "turf")) else 1 for s in small])


def main():
    with ProcessPoolExecutor(16) as pool:
        raised = list(pool.map(raise_building, range(len(buildings)), chunksize=400))
        lots = [lot for lot in pool.map(lay_lot, paved_lots(), chunksize=40) if lot[1]]
    middle, reach = DOCK_YARD
    near_docks = [((t.east, t.north), (t.length + t.width) / 2) for b, boxes_of in zip(buildings, raised) if np.hypot(*(b.rings[0][0].mean(0) - middle)) < reach for t in boxes_of]
    things = [t for boxes_of in raised for t in boxes_of] + other_things() + standing.everything(ways, areas, nodes, near_docks)

    elsewhere = [at for _, at, *_ in RUNWAYS] + NOT_AIRSTRIPS
    small = [s for s in strips if min(np.hypot(*((s["start"] + s["end"]) / 2 - at)) for at in elsewhere) > 40]

    first = things_part(things)
    corners, second = lots_part(lots)
    body = first + second + strips_part(small)
    packed = zstandard.ZstdCompressor(level=19).compress(body)
    with open(f"out/{NAME}.gwt", "wb") as f:
        f.write(struct.pack("<8sIIIIIII", b"GOTOWNS1", 1, len(things), len(lots), corners, len(small), len(body), 0) + packed)
    print(len(things), "things", dict(sorted(collections.Counter(t.kind for t in things).items())), len(lots), "lots", corners, "corners", len(small), "airstrips", len(packed) + 36, "bytes")


if __name__ == "__main__":
    main()
