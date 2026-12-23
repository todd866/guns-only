"""Step 1. What we may want of OpenStreetMap inside the map, in metres: out/osm.pkl."""
import glob

import numpy as np
import osmium

from frame import Area, Node, Way, save, to_earth, to_map

KEYS = ("highway", "railway", "waterway", "natural", "building", "aeroway", "landuse", "power", "man_made", "bridge", "leisure", "amenity", "place", "barrier")
REACH = 64000

corners = [to_earth(x, y) for x in (-REACH, 0, REACH) for y in (-REACH, 0, REACH)]
west, east = min(a for a, _ in corners), max(a for a, _ in corners)
south, north = min(b for _, b in corners), max(b for _, b in corners)
print("longitudes", west, east, "latitudes", south, north)


def inside(longitude, latitude):
    return west < longitude < east and south < latitude < north


def on_map(places):
    a = np.array(places)
    e, n = to_map(a[:, 0], a[:, 1])
    return np.stack([e, n], 1)


[extract] = glob.glob("dl/osm/*.osm.pbf")
ways, areas, nodes = [], [], []
wanted = osmium.filter.KeyFilter(*KEYS)
for o in osmium.FileProcessor(extract).with_locations().with_areas(osmium.filter.KeyFilter(*KEYS)).with_filter(wanted):
    tags = {tag.k: tag.v for tag in o.tags}
    if o.is_node():
        if inside(o.location.lon, o.location.lat):
            nodes.append((o.id, tags, (o.location.lon, o.location.lat)))
    elif o.is_way():
        try:
            line = [(n.ref, n.location.lon, n.location.lat) for n in o.nodes if n.location.valid()]
        except Exception:
            continue
        if any(inside(a, b) for _, a, b in line):
            ways.append((o.id, tags, line))
    elif o.is_area():
        rings = []
        for ring in o.outer_rings():
            outer = [(n.lon, n.lat) for n in ring]
            inner = [[(n.lon, n.lat) for n in hole] for hole in o.inner_rings(ring)]
            if any(inside(a, b) for a, b in outer):
                rings.append((outer, inner))
        if rings:
            areas.append((o.orig_id(), o.from_way(), tags, rings))

save("osm", (
    [Way(i, tags, [n[0] for n in line], on_map([n[1:] for n in line])) for i, tags, line in ways if line],
    [Area(i, whole, tags, [(on_map(outer), [on_map(hole) for hole in inner]) for outer, inner in rings]) for i, whole, tags, rings in areas],
    [Node(i, tags, on_map([at])[0]) for i, tags, at in nodes],
))
print(len(ways), "ways", len(areas), "areas", len(nodes), "nodes")
