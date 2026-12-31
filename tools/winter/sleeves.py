#!/usr/bin/env python3
"""Measure the shoulders in two exports of the same eight chase fitting poses.

For each revision, run from core with a different absolute output directory:
    ALYESKA_STUDY=/tmp/before cargo test --locked --profile quick -p guns-app --lib chase_fitting_poses
From the project root, compare the two directories:
    python3 tools/winter/sleeves.py /tmp/before /tmp/after

Follow the same three outside columns of cloth from the root to the upper
elbow. Each peak is the largest turn between successive edges in 3D. Check
closed seams, root cover and wrist registration independently of the camera.
"""

from argparse import ArgumentParser
from collections import Counter
from dataclasses import dataclass
from math import atan2, degrees, dist, hypot, isfinite
from pathlib import Path
from statistics import mean, median


POSES = {"compress-right", "compress", "heel", "indy-right", "indy", "neutral", "ski", "wing"}
FILES = sorted(f"{name}.obj" for name in POSES)


def sub(a, b):
    return tuple(x - y for x, y in zip(a, b))


def dot(a, b):
    return sum(x * y for x, y in zip(a, b))


def cross(a, b):
    x, y, z = a
    u, v, w = b
    return y*w - z*v, z*u - x*w, x*v - y*u


def unit(a):
    length = hypot(*a)
    if not length:
        raise ValueError("collapsed shoulder axis")
    return tuple(x / length for x in a)


def centre(points):
    return tuple(map(mean, zip(*points)))


def angle(a, b):
    return degrees(atan2(hypot(*cross(a, b)), dot(a, b)))


def read_parts(path):
    # study.rs writes three fresh coloured vertices per triangle and flips
    # only the last two indices. Row reconstruction relies on that order.
    parts = {}
    vertices = []
    start = 1
    with path.open(encoding="utf-8") as source:
        for number, line in enumerate(source, 1):
            fields = line.split()
            if not fields:
                continue
            op, *args = fields
            if op == "o" and len(args) == 1 and not vertices and args[0] not in parts:
                group = parts[args[0]] = []
            elif op == "v" and parts and len(args) == 6 and len(vertices) < 3:
                values = tuple(map(float, args))
                if not all(map(isfinite, values)):
                    raise ValueError(f"non-finite vertex at line {number}")
                vertices.append(values[:3])
            elif op == "f" and len(args) == len(vertices) == 3:
                i, j, k = map(int, args)
                if i != start or {j, k} != {start + 1, start + 2}:
                    raise ValueError(f"unexpected face indices at line {number}")
                group.append((vertices[0], vertices[j - start], vertices[k - start]))
                vertices.clear()
                start += 3
            else:
                raise ValueError(f"unexpected fitting record at line {number}")
    equipment = {"ski": ["Skis", "Poles"], "wing": ["Skis", "Toggles"]}.get(path.stem, ["Board"])
    expected = ["Shell", "Harness", "Trousers", "Helmet", "Arms", "Boots", *equipment]
    # OBJ has no end marker. A truncated file can still end on a valid
    # triangle, so check the final equipment section of the fitting export.
    end_count = {"Board": 616, "Toggles": 24, "Poles": 68}[expected[-1]]
    if (vertices or list(parts) != expected or not all(parts.values())
            or len(parts[expected[-1]]) != end_count):
        raise ValueError("incomplete fitting export")
    return parts


def closed(triangles, rim):
    # Temporarily close the skirt or wrist so every edge must be paired.
    cap = [(rim[0], rim[i], rim[i + 1]) for i in range(1, len(rim) - 1)]
    edges = Counter()
    for a, b, c in triangles + cap:
        if hypot(*cross(sub(b, a), sub(c, a))) <= 1e-6:
            raise ValueError("collapsed face")
        edges.update((frozenset((a, b)), frozenset((b, c)), frozenset((c, a))))
    if set(edges.values()) != {2}:
        raise ValueError("open or non-manifold seam")
    return triangles + cap


def load(path):
    try:
        parts = read_parts(path)
        # Seven ten-panel bands and the eight triangles of the neck cap.
        body = parts["Shell"][:148]
        arms = parts["Arms"]
        if len(body) != 148 or len(arms) != 2 * 231:
            raise ValueError("unexpected torso or arm topology")
        torso = closed(body, [body[2*i][0] for i in range(10)])
        return torso, (arms[:231], arms[231:])
    except ValueError as error:
        raise ValueError(f"{path}: {error}") from error


def inside(p, torso):
    # An oblique ray from inside a closed shell crosses it an odd number
    # of times. Count a shared edge only once.
    direction = (0.71318, -0.30811, 0.518707)
    hits = set()
    for a, b, c in torso:
        e, f, d = sub(b, a), sub(c, a), sub(p, a)
        h = cross(direction, f)
        det = dot(e, h)
        if abs(det) < 1e-12:
            continue
        q = cross(d, e)
        u, v, t = dot(h, d)/det, dot(q, direction)/det, dot(q, f)/det
        if u >= 0 and v >= 0 and u + v <= 1 and t > 0:
            hits.add(round(t, 9))
    return len(hits) % 2


def sleeve_rows(arm):
    # Six triangles close the root, then eight bands lead to the glove.
    cap, cloth, glove = arm[:6], arm[6:-97], arm[-97:]
    rows = [[cloth[2*i][0] for i in range(8)]]
    if set(rows[0]) != set(sum(cap, ())):
        raise ValueError("open cap")
    for k in range(0, len(cloth), 16):
        band = cloth[k:k+16]
        quads = [set(band[2*i] + band[2*i+1]) for i in range(8)]
        row = []
        for i, point in enumerate(rows[-1]):
            edge = quads[i-1] & quads[i]
            if len(quads[i]) != 4 or len(edge) != 2 or point not in edge:
                raise ValueError("split at sleeve row")
            row.append((edge - {point}).pop())
        if len(set(row)) != 8:
            raise ValueError("collapsed row")
        rows.append(row)
    closed(cap + cloth, rows[-1])
    if not set(rows[-1]) <= set(sum(glove, ())):
        raise ValueError("detached glove")
    return rows


@dataclass
class Shoulder:
    columns: list
    typical: float
    worst: float
    arc: float
    buried: int
    cuff: list
    spans: int


def inspect(torso, arm, columns=None):
    rows = sleeve_rows(arm)
    anchor = centre(rows[0])
    buried = sum(inside(p, torso) for p in rows[0])
    # The prior cut occasionally exposes one corner of the root.
    if not inside(anchor, torso) or buried < (7 if columns is None else 8):
        raise ValueError(f"exposed sleeve root ({buried}/8 vertices under the yoke)")
    # The old cut had a 25 mm rim-to-cuff band. The new cut spends that
    # row on the shoulder. End the contour at the same upper-elbow loop.
    rim = dist(centre(rows[-2]), centre(rows[-1])) < 0.04
    shoulder = rows[:-(4 + int(rim))]
    if columns is None:
        normal = unit(cross(sub(rows[0][0], rows[0][4]), sub(rows[0][2], rows[0][6])))
        if dot(normal, sub(centre(rows[1]), anchor)) < 0:
            normal = tuple(-x for x in normal)
        upper = unit(sub(centre(shoulder[-1]), centre(shoulder[-2])))
        outer = sub(normal, upper)
        columns = sorted(range(8), key=lambda i: dot(outer, rows[1][i]), reverse=True)[:3]
    peaks, lengths = [], []
    for col in columns:
        path = [ring[col] for ring in shoulder]
        segments = [sub(b, a) for a, b in zip(path, path[1:])]
        peaks.append(max(angle(a, b) for a, b in zip(segments, segments[1:])))
        lengths.append(sum(hypot(*d) for d in segments))
    return Shoulder(columns, median(peaks), max(peaks), 1000*mean(lengths),
                    buried, rows[-1], len(shoulder)-1)


def compare(before, after):
    for folder in (before, after):
        files = {p.name for p in folder.glob("*.obj")}
        if files != set(FILES):
            raise ValueError(f"{folder}: missing or unexpected poses {sorted(files ^ set(FILES))}")
    data = []
    print("pose             arm  outside    median peak°    worst peak°    mean arc mm   buried   cuff Δmm  rows")
    for name in FILES:
        old, left_right = load(before / name)
        new, fitted = load(after / name)
        for side, reference, candidate in zip("LR", left_right, fitted):
            try:
                a = inspect(old, reference)
                b = inspect(new, candidate, a.columns)
                drift = 1000 * max(map(dist, a.cuff, b.cuff))
                if drift > 0.001:
                    raise ValueError(f"cuff moved {drift:.6f} mm")
            except ValueError as error:
                raise ValueError(f"{name} {side}: {error}") from error
            cols = "".join(map(str, a.columns))
            print(f"{Path(name).stem:16} {side:3}  {cols:6}   {a.typical:5.1f} → {b.typical:5.1f}  "
                  f"{a.worst:5.1f} → {b.worst:5.1f}  {a.arc:5.1f} → {b.arc:5.1f}    "
                  f"{a.buried} → {b.buried}    {drift:.4f}   {a.spans} → {b.spans}")
            data.append((a.typical, b.typical, a.worst, b.worst, drift))
    typical, fitted, worst, peak, shifts = zip(*data)
    print(f"{len(data)} shoulders, median of outer peaks {median(typical):.2f}° → {median(fitted):.2f}°, "
          f"largest turn {max(worst):.2f}° → {max(peak):.2f}°, largest cuff shift {max(shifts):.4f} mm")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("before", type=Path)
    parser.add_argument("after", type=Path)
    args = parser.parse_args()
    try:
        compare(args.before, args.after)
    except (OSError, ValueError) as error:
        parser.error(str(error))
