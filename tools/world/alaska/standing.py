"""What stands about on aprons, round the seaplane lake and at the docks. Used by towns.py.

Where the map has a parking place an aircraft may stand there. All else here is invented: how many there are, which places
are empty, the moorings, the rows on aprons with no places marked, and every container.
"""
import collections
import math
from collections import namedtuple

import numpy as np
from scipy.spatial import cKDTree
from shapely.geometry import Point, Polygon
from shapely.ops import unary_union

from frame import HALF
from place import CONTAINERS_ALONG, DOCK_FRONT, FREIGHT_APRONS, FREIGHT_STANDS, MILITARY, NO_ROWS_OF_AIRCRAFT, OTHER_APRONS, PIERS, SEAPLANE_LAKES
from shapes import heading, long_box, polygons

PIER, LIGHT_PLANE, FLOAT_PLANE, AIRLINER, FREIGHTER, CONTAINERS = range(13, 19)
AIRCRAFT = (LIGHT_PLANE, FLOAT_PLANE, AIRLINER, FREIGHTER)
ROUND = 2 * math.pi

# One row of the file. `walls` is what a tall building must be made of, or -1 for whatever chance gives it.
Thing = namedtuple("Thing", "east north heading length width height kind walls", defaults=(-1,))


def distance(a, b):
    return np.hypot(a[0] - b[0], a[1] - b[1])


def light(at, nose, kind=LIGHT_PLANE):
    return Thing(at[0], at[1], nose % ROUND, 7.5, 10.8, 2.5, kind)


def large(at, nose, freighter):
    return Thing(at[0], at[1], nose % ROUND, *((70.0, 60.0, 17.0, FREIGHTER) if freighter else (39.0, 35.0, 11.5, AIRLINER)))


def everything(ways, areas, nodes, near_docks):
    """`near_docks` is (middle, half the size) of each building about the docks."""
    rng = np.random.default_rng(7)
    places = np.array([n.at for n in nodes if n.tags.get("aeroway") == "parking_position"])
    aprons = [a for a in areas if a.tags.get("aeroway") == "apron"]
    out = tied_down(rng, places) + moored(rng, areas) + in_rows(rng, aprons, places) + at_gates(rng, ways, areas, aprons) + docks() + containers(rng, near_docks)
    print("standing about", dict(collections.Counter(t.kind for t in out)))
    return out


def civil(at):
    return all(distance(at, middle) > reach for middle, reach in MILITARY)


def tied_down(rng, places):
    """Light aircraft on most of the mapped places, across the row that each is in."""
    tree, out = cKDTree(places), []
    for k, at in enumerate(places):
        beside = next(places[j] for j in tree.query(at, 3)[1] if j != k)
        along_row = heading(beside - at)
        if rng.random() > 0.78 or distance(beside, at) < 7.5:
            continue
        out.append(light(at, (along_row + math.pi / 2) % math.pi))
    return out


def moored(rng, areas):
    """Floatplanes with their tails to the bank, all round the lake."""
    lakes = polygons([ring for a in areas if a.tags.get("name") in SEAPLANE_LAKES for ring in a.rings])
    lake, out = unary_union([one.buffer(3) for one in lakes]), []
    for bank in [part.exterior for part in getattr(lake, "geoms", [lake])]:
        for along in np.arange(8, bank.length - 8, 15.5):
            before, after, here = (np.array(bank.interpolate(along + w).coords[0]) for w in (-6, 6, 0))
            chord = np.hypot(*(after - before))
            way = (after - before) / max(chord, 1e-6)
            out_from_bank = np.array([way[1], -way[0]])
            if not lake.contains(Point(here + out_from_bank * 3)):
                out_from_bank = -out_from_bank
            at = here + out_from_bank * 6.0
            # Not in a tight corner, nor where there is no water to leave by.
            if chord < 10.5 or not lake.contains(Point(at + out_from_bank * 28)) or rng.random() > 0.62:
                continue
            out.append(light(at, heading(out_from_bank), FLOAT_PLANE))
    return out


def in_rows(rng, aprons, places):
    """Light aircraft in rows along the other aprons."""
    tree, out = cKDTree(places), []
    for apron in aprons:
        if any(word in apron.tags.get("name", "") for word in OTHER_APRONS):
            continue
        for (outer, _), shape in zip(apron.rings, polygons(apron.rings)):
            at = outer.mean(0)
            if not (np.abs(outer) < HALF - 60).all() or not civil(at) or shape.area < 1300:
                continue
            if any(distance(at, middle) < reach for middle, reach in NO_ROWS_OF_AIRCRAFT) or any(shape.contains(Point(p)) for p in places[tree.query_ball_point(at, 600)]):
                continue
            room = shape.buffer(-8)
            middle, along, across, length, width = long_box(shape)
            here = []
            for v in np.arange(-width / 2 + 9, width / 2 - 8, 27.0):
                for u in np.arange(-length / 2 + 8, length / 2 - 7, 13.0):
                    p = middle + along * u + across * v
                    if len(here) < 36 and room.contains(Point(p)) and rng.random() < 0.42:
                        here.append(light(p, heading(across)))
            out += here
    return out


def at_gates(rng, ways, areas, aprons):
    """Airliners with their noses to the terminal, and large freighters on the remote stands and the freight aprons."""
    terminals = unary_union(polygons([ring for a in areas if a.tags.get("aeroway") == "terminal" or a.tags.get("building") == "terminal" for ring in a.rings]))
    out, taken = [], []

    def room_for(at, half):
        return all(distance(at, other) >= reach + half for other, reach in taken)

    for way in ways:
        if way.tags.get("aeroway") != "parking_position" or not civil(way.line[0]):
            continue
        length = float(np.hypot(*(way.line[-1] - way.line[0])))
        if length < 25:
            continue
        nose, tail = sorted([way.line[0], way.line[-1]], key=lambda p: terminals.distance(Point(p)))
        freighter = (way.tags.get("ref") or way.tags.get("name") or "").startswith(FREIGHT_STANDS) and length > 75
        ahead = (nose - tail) / np.hypot(*(nose - tail))
        at = nose - ahead * ((36 if freighter else 20) + 2)
        half = 33 if freighter else 18
        if rng.random() < 0.25 or not room_for(at, half):
            continue
        taken.append((at, half))
        out.append(large(at, heading(ahead), freighter))

    west, east, south, north = FREIGHT_APRONS
    for apron in aprons:
        for outer, inner in apron.rings:
            room, at = Polygon(outer, inner).buffer(-34), outer.mean(0)
            if not (west < at[0] < east and south < at[1] < north) or room.is_empty:
                continue
            middle, along, across, length, width = long_box(room)
            if width < 1:
                continue
            for u in np.arange(-length / 2, length / 2 + 1, 72.0):
                p = middle + along * u
                if room.contains(Point(p)) and rng.random() < 0.7 and all(distance(p, other) > reach + 34 for other, reach in taken):
                    taken.append((p, 33))
                    out.append(large(p, heading(across), True))
    return out


def docks():
    """The decks of the piers, in pieces of at most 90 m."""
    out = []
    for start, end, width in [DOCK_FRONT, *PIERS]:
        start, end = np.array(start, float), np.array(end, float)
        d = end - start
        length = np.hypot(*d)
        pieces = max(int(np.ceil(length / 90)), 1)
        for k in range(pieces):
            at = start + d * ((k + 0.5) / pieces)
            out.append(Thing(at[0], at[1], heading(d) % math.pi, length / pieces + 0.3, width, 1.5, PIER))
    return out


def containers(rng, near_docks):
    """Blocks of containers behind the front, one to three high."""
    start, end = np.array(DOCK_FRONT[0], float), np.array(DOCK_FRONT[1], float)
    along = (end - start) / np.hypot(*(end - start))
    inland = np.array([-along[1], along[0]])
    if inland[0] < 0:
        inland = -inland
    out = []
    for u in range(*CONTAINERS_ALONG):
        # A container is 13 m with its gap, and every seventh is left out for a road.
        if u % 13 or u % 91 >= 78:
            continue
        for block in range(5):
            for row in range(5):
                at = start + along * u + inland * (120 + block * 26 + row * 2.7)
                if rng.random() < 0.32 or any(distance(at, middle) < size * 0.8 + 9 for middle, size in near_docks):
                    continue
                out.append(Thing(at[0], at[1], heading(along) % math.pi, 12.2, 2.45, 2.5 * int(rng.integers(1, 4)), CONTAINERS))
    return out
