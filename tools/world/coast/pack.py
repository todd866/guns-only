"""Pack the coast study for guns land. Run after pictures.py."""
import struct

import towns
import rivers
import lakes
import sys
from pathlib import Path

import numpy as np
from scipy import ndimage as nd

from fetch import root

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "alaska"))
import ground_tiles as tiles

out = root / "out"
pack = root / "pack"


def whole(nodes, ways):
    """One can drive from any node to any other on the same side of the ferry."""
    group = list(range(len(nodes)))
    def root(i):
        while group[i] != i: i = group[i]
        return i
    for way in ways: group[root(way[0])] = root(way[1])
    parts = len({root(i) for i in range(len(nodes))})
    print(len(nodes), "nodes", len(ways), "ways in", parts, "pieces")
    assert parts <= 2, "a road does not join"

def roads():
    main, inland, south = (np.load(out / f"{name}.npz") for name in ("main", "inland", "south"))
    a, b = main["ferry"]
    crossings = np.array(rivers.SPANS)
    bridges = np.vstack((main["bridges"], crossings))
    lines = [main["xy"][:a], main["xy"][b:], inland["xy"], south["xy"]]
    spans = [bridges[bridges[:, 1] < a], bridges[bridges[:, 0] >= b] - b, inland["bridges"], south["bridges"]]
    nodes, ways, steps = [], [], []
    # Every stop is a node: the other roads and the drives of the places join there.
    stops = [main["stops"][main["stops"] < a], main["stops"][main["stops"] >= b] - b, inland["stops"], south["stops"]]
    connections = {tuple(p*4) for p, _, _ in towns.streets}
    for line, over, at, width in zip(lines, spans, stops, (8, 8, 7, 8)):
        points = np.rint(line * 4000).astype("<i4")
        # The survey interpolates across the shore. A bank can fall on a
        # triangle with a wet corner, far below the graded approach. Take
        # the next dry point on each side for the long crossings.
        over = over.copy()
        for span in over:
            if span[1]-span[0] > 23:
                span[0] -= 1
                span[1] += 1
        # A bridge is one piece from bank to bank.
        inside = {i for first, last in over for i in range(first+1, last)}
        ends = sorted({0, len(points)-1, *at.tolist(), *over.ravel().tolist(), *(i for i in range(200, len(points)-1, 200) if i not in inside)})
        ends = sorted(set(ends) | {i for i,p in enumerate(points) if tuple(p) in connections})
        assert not inside.intersection(ends)
        spanned = {tuple(pair) for pair in over.tolist()}
        for first, last in zip(ends, ends[1:]):
            for point in (points[first], points[last]):
                if tuple(point) not in nodes:
                    nodes.append(tuple(point))
            strip = width == 8 and 51500 < points[first,0]/4 < 51700 and -24600 <= points[first,1]/4 < -23400
            ways.append((nodes.index(tuple(points[first])), nodes.index(tuple(points[last])),
                         last-first-1, 2 if width == 8 else 3, 0, 72 if strip else width*4, 6 if strip else 2, 22, 2 if (first, last) in spanned else 0))
            steps.extend(np.diff(points[first:last], axis=0))
    for a, b, width in towns.streets:
        if tuple(a*4) not in nodes:
            nodes.append(tuple(a*4))
        first = nodes.index(tuple(a*4))
        end = tuple(b*4)
        if end not in nodes:
            nodes.append(end)
        ways.append((first, nodes.index(end), 0, 5, 0, width*4, 2, 13, 0))
    # The field of the small buggies is one wide piece of pavement, and a drive leads to it.
    field = np.load(out / "field.npz")
    (near, gate), far = np.rint(field["drive"] * 4000).astype("<i4"), np.rint((field["middle"] + [0, .08]) * 4000).astype("<i4")
    first = nodes.index(tuple(near))
    nodes += [tuple(gate), tuple(far)]
    ways += [(first, len(nodes)-2, 0, 6, 0, 8*4, 2, 8, 0), (len(nodes)-2, len(nodes)-1, 0, 6, 0, 60*4, 1, 8, 0)]
    assert np.abs(steps).max() < 8000
    whole(nodes, ways)
    body = b"".join(np.asarray(rows, dtype=kind).T.tobytes() for rows, kind in
                    [(nodes, "<i4"), (steps, "<i2")])
    columns = b"".join(np.asarray(col, dtype=kind).tobytes() for col, kind in
                       zip(zip(*ways), ["<u4", "<u4", "<u2"] + ["u1"]*6))
    body = body[:8*len(nodes)] + columns + body[8*len(nodes):]
    header = struct.pack("<8s6I", b"GOROADS1", 1, len(nodes), len(ways), len(steps), len(body), 0)
    (pack / "pacific.gwr").write_bytes(header + tiles.packed(body))


def ground():
    h = np.load(out / "heights.npy")
    climate = nd.gaussian_filter(np.load(root / "zones.npy"), 45)
    slope = np.hypot(*np.gradient(h)) / 30
    shore = nd.distance_transform_edt(h > 0) * 30
    rng = np.random.default_rng(42)
    patch = nd.gaussian_filter(rng.standard_normal(h.shape, dtype="f"), 6)
    patch /= patch.std()
    limit = np.interp(climate, range(6), [0, 650, 1250, 1450, 1300, 0])
    density = np.interp(climate, range(6), [-5, 1.6, 2, 1.8, -1.4, -5])
    north = np.gradient(h, axis=0) / 30
    folds = nd.gaussian_filter(h, 6) - h
    density += np.clip(1 - abs(climate - 4), 0, 1) * np.clip(folds / 12 - north * 3, -1, 2)
    density -= np.clip(1 - abs(climate - 1), 0, 1) * np.maximum(0, h - 300) / 160
    forest = patch + density > 0
    # The dry hills: scrub in the gullies and on the slopes that face away from the sun, oaks where it is thickest,
    # and gold grass on the ridges between.
    ragged = nd.gaussian_filter(np.random.default_rng(43).standard_normal(h.shape, dtype="f"), 1.6)
    damp = np.clip(folds/7, -1.6, 2.2) - np.clip(north*2.6, -1.4, 1.4) + .45*patch + .55*ragged/ragged.std()
    dry_hills = (climate > 3.3) & (climate < 4.6)
    forest = np.where(dry_hills, damp > np.interp(climate, [3.3, 3.7, 4.2, 4.6], [.6, 1.7, 2.2, 3.4]), forest)
    # Beaches: wide in the bays, a strip of stones on the points and along the rainforest, more of them further south.
    bays = nd.gaussian_filter(rng.standard_normal(h.shape, dtype="f"), 14)
    beach = 28 + np.interp(climate, range(6), [30, 22, 26, 40, 52, 60]) * np.clip(.5 + .9*bays/bays.std(), 0, 2)
    forest &= (h < limit + 60*patch) & (slope < .85) & (shore > np.minimum(beach, 60))
    # What is drawn and planted as scrub there is the class of old fields: the plain shrub class shows as grass.
    cover = np.where(dry_hills & (damp > .30), 3, np.where(~dry_hills & (patch > .25), 1, 2))
    print("scrub on", round(100*(cover[dry_hills & (h > 0)] == 3).mean()), "% of the dry hills, oaks on", round(100*forest[dry_hills & (h > 0)].mean()), "%")
    cover[forest] = 0
    cover[(slope > .85) | (h > limit + 400) & (climate < 3.6)] = 4
    cover[(shore < beach) & (h < 12)] = 4
    cover[np.load(root / "dunes.npy") > .3] = 4
    cover[h == 0] = 5
    # Clear the blocks, leaving the forest outside the streets intact.
    for p, q, _ in towns.streets:
        indices = towns.cells(towns.samples(p,q,10))
        for y,x in zip(*indices):
            area = cover[y-2:y+3,x-2:x+3]
            area[area<4] = 9
    # Open the wood along the road into town, less and less on the way out, so that the skyline shows from it.
    for approach in towns.approaches:
        out_of_town = np.abs(np.linspace(-1, 1, len(approach)))
        for y,x,far in zip(*towns.cells(approach),out_of_town):
            wide = round(6 * (1-far))
            area = cover[y-wide:y+wide+1,x-wide:x+wide+1]
            area[area==0] = 2
    green = np.interp(climate, range(6), [5, 9, 13, 12, 5, 2])
    rivers.rivers(h, cover, green, climate)
    lakes.lakes(h, cover)
    cover = cover.astype("u1").repeat(2, 0).repeat(2, 1)
    # In a town the lower half says how built up a place is: from yards to the paving between its towers.
    built = np.zeros_like(h)
    for p, _, length, width, _, kind in towns.buildings:
        y,x = towns.cells(p[None,:])
        if kind in (0,1,2,4,7,8):
            area = cover[2*y[0]-3:2*y[0]+5,2*x[0]-3:2*x[0]+5]
            area[area<4] = 9
        if kind in (1, 2, 4, 7, 8):
            built[towns.cells(p[None,:])] += length * width
    built = np.clip(nd.gaussian_filter(built, 1.6) / 900 * 130, 0, 15)
    green = np.where((cover[::2,::2] == 9) & (climate > 1.4), built, green + patch)
    tint = np.clip(np.rint(green), 0, 15).astype("u1")
    tint |= np.rint(climate * 3).astype("u1") << 4
    near = [h]
    for _ in range(4):
        near.append(tiles.halved(near[-1]))
    far = [np.load(out / "far.npy")]
    far[0][384:640,384:640] = near[-1]
    far.extend([tiles.halved(far[0])])
    far.append(tiles.halved(far[1]))
    wet = far[0].repeat(2,0).repeat(2,1) == 0
    water = wet.astype("f")
    trees = np.zeros_like(water)
    for grid, kind in ((trees, 0), (water, 5)):
        grid[768:1280,768:1280] = (cover == kind).reshape(512,16,512,16).mean((1,3))
    tiles.write(pack / "pacific.gwp", 3, near, far, cover, tint, np.rint(trees*15).astype("u1"),
                water, np.full((16,16), .2), 8)


if __name__ == "__main__":
    pack.mkdir(exist_ok=True)
    towns.layout()
    towns.write(pack, tiles.packed)
    roads()
    ground()
