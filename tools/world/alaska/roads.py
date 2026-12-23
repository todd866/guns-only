"""Step 3. Roads, railways and taxiways as a graph: out/alaska.gwr, and out/roads.pkl for the later steps.

The format is in core/assets/world/FORMAT.md.
"""
import collections
import struct
from dataclasses import dataclass

import numpy as np
import zstandard
from scipy.spatial import cKDTree
from shapely.geometry import LineString
from shapely.strtree import STRtree

from frame import HALF, load, save
from place import NAME

MOTORWAY, TRUNK, PRIMARY, SECONDARY, TERTIARY, STREET, SERVICE, TRACK, LINK, RAIL, TAXIWAY = range(11)
KIND_OF = {
    "motorway": MOTORWAY, "trunk": TRUNK, "primary": PRIMARY, "secondary": SECONDARY, "tertiary": TERTIARY,
    "residential": STREET, "unclassified": STREET, "living_street": STREET, "service": SERVICE, "track": TRACK,
    "motorway_link": LINK, "trunk_link": LINK, "primary_link": LINK, "secondary_link": LINK, "tertiary_link": LINK,
}
USUAL_SPEED = [29, 27, 22, 20, 18, 13, 6, 7, 18, 22, 8]   # metres a second, by kind

ASPHALT, CONCRETE, GRAVEL, DIRT, RAILS = range(5)
SURFACE_OF = {
    **dict.fromkeys(("asphalt", "paved", "chipseal", "concrete:plates", "bitumen"), ASPHALT),
    "concrete": CONCRETE,
    **dict.fromkeys(("gravel", "fine_gravel", "compacted", "pebblestone", "unpaved", "crushed_limestone"), GRAVEL),
    **dict.fromkeys(("dirt", "ground", "earth", "mud", "grass", "sand", "soil", "grass;gravel"), DIRT),
}
ONE_WAY, BRIDGE, TUNNEL = 1, 2, 4

EDGE = HALF - 40         # roads end here
LONGEST_STEP = 1900      # metres: more would not fit in the file


@dataclass
class Road:
    start: int
    end: int
    line: np.ndarray
    kind: int
    surface: int
    width: float
    lanes: int
    speed: float
    flags: int

    def like(self, other):
        mine, theirs = ((r.kind, r.surface, r.width, r.lanes, r.speed, r.flags) for r in (self, other))
        return mine == theirs

    def turn_round(self):
        self.start, self.end, self.line = self.end, self.start, self.line[::-1]


def surface_of(tags):
    return SURFACE_OF.get(tags.get("surface", ""))


def metres(text):
    try:
        return float(text.replace("'", "").split(";")[0].split()[0]) * (0.3048 if "'" in text else 1)
    except Exception:
        return None


def width_of(kind, tags, lanes, surface, one_way):
    surveyed = metres(tags.get("width", "")) if "width" in tags else None
    if surveyed and 2 < surveyed < 70:
        return surveyed
    paved = surface < GRAVEL
    match kind:
        case 9:  # railway
            return 4.2
        case 10:  # taxiway
            return 23.0
        case 0:  # motorway
            return lanes * 3.65 + 4.2
        case 8:  # link
            return lanes * 3.65 + 2.6
        case 1 | 2:  # trunk, primary
            return lanes * 3.65 + (3.6 if paved else 1)
        case 3 | 4:  # secondary, tertiary
            return lanes * 3.5 + (1.8 if paved else 0.6)
        case 5:  # street
            return 9.0 if paved and lanes <= 2 else 6.8 if surface == GRAVEL else 5.0 if surface == DIRT else lanes * 3.4
        case 6:  # service
            return 3.6 if tags.get("service") == "driveway" else 6.0
    return 3.2


def fewer_points(p, slack=0.35):
    """The same line with no more points than it needs to stay within `slack` metres."""
    keep = np.zeros(len(p), bool)
    keep[[0, -1]] = True
    todo = [(0, len(p) - 1)]
    while todo:
        a, b = todo.pop()
        if b - a < 2:
            continue
        d = p[b] - p[a]
        long = np.hypot(*d)
        q = p[a + 1:b] - p[a]
        off = np.abs(q[:, 0] * d[1] - q[:, 1] * d[0]) / long if long > 1e-6 else np.hypot(q[:, 0], q[:, 1])
        worst = int(off.argmax())
        if off[worst] > slack:
            worst += a + 1
            keep[worst] = True
            todo += [(a, worst), (worst, b)]
    return p[keep]


def short_steps(line):
    """The same line, with long straights cut so that every step fits in the file."""
    parts = [line[:1]]
    for a, b in zip(line[:-1], line[1:]):
        n = int(np.hypot(*(b - a)) // LONGEST_STEP) + 1
        parts.append(a + (b - a) * (np.arange(1, n + 1) / n)[:, None])
    return np.concatenate(parts)


# --- which ways there are -----------------------------------------------------------------------------------------
picked = []
for way in load("osm")[0]:
    tags = way.tags
    if tags.get("area") == "yes":
        continue
    if "highway" in tags and tags["highway"] in KIND_OF:
        if tags.get("service") in ("parking_aisle", "drive-through", "emergency_access"):
            continue
        kind = KIND_OF[tags["highway"]]
    elif tags.get("railway") == "rail":
        kind = RAIL
    elif tags.get("aeroway") == "taxiway":
        kind = TAXIWAY
    else:
        continue
    picked.append((kind, way))
print("ways", len(picked))

# Where the survey does not say what a small road is made of, the nearest ones for which it does tell.
known = [(w.line.mean(0), surface_of(w.tags) < GRAVEL) for kind, w in picked if kind == STREET and surface_of(w.tags) is not None]
known_places = cKDTree([at for at, _ in known])
known_paved = np.array([paved for _, paved in known], float)


def guess_surface(kind, line):
    if kind == TRACK:
        return DIRT
    if kind == RAIL:
        return RAILS
    if kind <= TERTIARY or kind in (LINK, TAXIWAY):
        return ASPHALT
    away, which = known_places.query(line.mean(0), 9)
    weight = 1 / (away + 60)
    return ASPHALT if (known_paved[which] * weight).sum() / weight.sum() > 0.5 else GRAVEL


# --- cut them where they meet -------------------------------------------------------------------------------------
uses = collections.Counter()
for _, way in picked:
    uses.update(way.refs)
    uses[way.refs[0]] += 1
    uses[way.refs[-1]] += 1

number_of, places, roads = {}, [], []


def node(ref, at):
    if ref not in number_of:
        number_of[ref] = len(places)
        places.append(at)
    return number_of[ref]


for kind, way in picked:
    tags, refs, line = way.tags, way.refs, way.line
    inside = (np.abs(line) < EDGE).all(1)
    one_way = tags.get("oneway") in ("yes", "1", "true", "-1") or tags.get("highway") == "motorway" or tags.get("junction") == "roundabout"
    if tags.get("oneway") == "-1":
        refs, line, inside = refs[::-1], line[::-1], inside[::-1]
    surface = RAILS if kind == RAIL else surface_of(tags)
    if surface is None:
        surface = guess_surface(kind, line)
    try:
        lanes = int(tags.get("lanes", "").split(";")[0])
    except Exception:
        lanes = (2 if kind <= PRIMARY else 1) if one_way else (1 if kind in (SERVICE, TRACK, RAIL, TAXIWAY) else 2)
    lanes = max(1, min(lanes, 8))
    width = width_of(kind, tags, lanes, surface, one_way)
    flags = ONE_WAY if one_way else 0
    if tags.get("bridge", "no") not in ("no", ""):
        flags |= BRIDGE
    if tags.get("tunnel", "no") not in ("no", "") and tags.get("tunnel") != "culvert":
        flags |= TUNNEL
    try:
        limit = tags["maxspeed"]
        speed = float(limit.split()[0]) * (0.447 if "mph" in limit else 0.278)
    except Exception:
        speed = USUAL_SPEED[kind] * (0.8 if surface in (GRAVEL, DIRT) and kind < SERVICE else 1)

    def keep(a, b):
        if b - a >= 1:
            piece = short_steps(fewer_points(line[a:b + 1]))
            roads.append(Road(node(refs[a], line[a]), node(refs[b], line[b]), piece, kind, surface, width, lanes, speed, flags))

    start = None
    for j in range(len(refs)):
        if not inside[j]:
            if start is not None and j - 1 > start:
                keep(start, j - 1)
            start = None
        elif start is None:
            start = j
        elif uses[refs[j]] > 1 or j == len(refs) - 1:
            keep(start, j)
            start = j

# --- join two that meet alone and are alike -----------------------------------------------------------------------
ends_at = collections.defaultdict(list)
for k, road in enumerate(roads):
    ends_at[road.start].append(k)
    ends_at[road.end].append(k)
gone = set()
for n in list(ends_at):
    here = ends_at[n]
    if len(here) != 2 or here[0] == here[1]:
        continue
    k, m = here
    if not roads[k].like(roads[m]):
        continue
    a, b = roads[k], roads[m]
    one_way = a.flags & ONE_WAY
    if one_way and not ((a.end == n and b.start == n) or (a.start == n and b.end == n)):
        continue
    if a.start == n and not a.end == n:
        if one_way:
            a, b, k, m = b, a, m, k
        else:
            a.turn_round()
    if a.end != n:
        continue
    if b.start != n:
        b.turn_round()
    if b.start != n or a.start == b.end:
        continue
    a.end = b.end
    a.line = np.concatenate([a.line, b.line[1:]])
    gone.add(m)
    ends_at[n] = []
    others = ends_at[b.end]
    others[others.index(m)] = k
roads = [r for k, r in enumerate(roads) if k not in gone]
for road in roads:
    road.line = fewer_points(road.line)

# --- longer bridges over other roads ------------------------------------------------------------------------------
# The ground is known every 30 m and cannot be low under a bridge and high at its ends if those are near. So where a
# bridge crosses a road or a railway, the way on to it is made part of it, until its ends stand far enough back.
STAND_BACK = 60.0


def crossings(roads):
    """Bridges and the roads they cross: (bridge, road below, how far along the bridge)."""
    lines = [LineString(r.line) for r in roads]
    tree = STRtree(lines)
    for k, bridge in enumerate(roads):
        if not bridge.flags & BRIDGE or bridge.flags & TUNNEL:
            continue
        for m in tree.query(lines[k], "crosses"):
            below = roads[m]
            if not below.flags & (BRIDGE | TUNNEL) and not {below.start, below.end} & {bridge.start, bridge.end}:
                where = lines[k].intersection(lines[m])
                for at in getattr(where, "geoms", [where]):
                    if at.geom_type == "Point":
                        yield k, int(m), lines[k].project(at)


def split_at(line, metres):
    walked = np.r_[0, np.cumsum(np.hypot(*np.diff(line, axis=0).T))]
    at = np.array([np.interp(metres, walked, line[:, i]) for i in (0, 1)])
    return np.concatenate([line[walked < metres - 0.01], [at]]), np.concatenate([[at], line[walked > metres + 0.01]])


touching = collections.defaultdict(list)
for k, road in enumerate(roads):
    touching[road.start].append(k)
    touching[road.end].append(k)
need = collections.defaultdict(float)
for k, _, along in crossings(roads):
    long = LineString(roads[k].line).length
    need[k, True] = max(need[k, True], STAND_BACK - along)
    need[k, False] = max(need[k, False], STAND_BACK - (long - along))
longer = 0
for (k, at_start), more in need.items():
    bridge = roads[k]
    n = bridge.start if at_start else bridge.end
    here = [m for m in touching[n] if m != k]
    if more <= 1 or len(here) != 1 or roads[here[0]].flags & (BRIDGE | TUNNEL) or roads[here[0]].start == roads[here[0]].end:
        continue
    road = roads[here[0]]
    long = LineString(road.line).length
    more = min(more, long - 12.0)
    if more < 2:
        continue
    from_bridge = road.line if road.start == n else road.line[::-1]
    taken, left = split_at(from_bridge, more)
    road.line = left if road.start == n else left[::-1]
    bridge.line = np.concatenate([taken[::-1], bridge.line[1:]]) if at_start else np.concatenate([bridge.line, taken[1:]])
    places[n] = left[0]
    longer += 1
print("bridges made longer at", longer, "ends")

# --- write, in quarter metres, near ones together -----------------------------------------------------------------
used = sorted({n for r in roads for n in (r.start, r.end)})
renumbered = {n: i for i, n in enumerate(used)}
nodes = np.rint(np.array(places)[used] * 4).astype(np.int64)
roads.sort(key=lambda r: (int((r.line[0][1] + HALF) // 7680), int((r.line[0][0] + HALF) // 7680), r.kind))
starts, ends, counts, steps, columns = [], [], [], [], [[] for _ in range(6)]
for road in roads:
    road.start, road.end = renumbered[road.start], renumbered[road.end]
    line = np.rint(short_steps(road.line) * 4).astype(np.int64)
    line[0], line[-1] = nodes[road.start], nodes[road.end]
    step = np.diff(line[:-1], axis=0)
    assert (np.abs(step) < 32768).all()
    starts.append(road.start)
    ends.append(road.end)
    counts.append(len(line) - 2)
    steps.append(step)
    road.line = line / 4.0
    for column, value in zip(columns, (road.kind, road.surface, round(min(road.width, 63) * 4), road.lanes, round(road.speed), road.flags)):
        column.append(int(value))
steps = np.concatenate(steps)
body = b"".join([
    nodes[:, 0].astype("<i4").tobytes(), nodes[:, 1].astype("<i4").tobytes(),
    np.array(starts, "<u4").tobytes(), np.array(ends, "<u4").tobytes(), np.array(counts, "<u2").tobytes(),
    *(np.array(c, np.uint8).tobytes() for c in columns),
    steps[:, 0].astype("<i2").tobytes(), steps[:, 1].astype("<i2").tobytes(),
])
packed = zstandard.ZstdCompressor(level=19).compress(body)
with open(f"out/{NAME}.gwr", "wb") as f:
    f.write(struct.pack("<8sIIIIII", b"GOROADS1", 1, len(nodes), len(roads), len(steps), len(body), 0) + packed)
save("roads", [tuple(vars(r).values()) for r in roads])

long = sum(float(np.hypot(*np.diff(r.line, axis=0).T).sum()) for r in roads) / 1000
print(len(nodes), "nodes", len(roads), "roads", round(long), "km", sum(bool(r.flags & BRIDGE) for r in roads), "bridges", len(packed) + 32, "bytes")
