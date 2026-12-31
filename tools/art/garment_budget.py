"""Choose ring sizes for a GAR1 preview under a triangle ceiling.

python3 tools/art/garment_budget.py INPUT.gar OUTPUT.gar 1348
blender -b -P tools/art/explorer.py -- reconstruct OUTPUT.gar preview.blend 0

Only the sampling counts change. Keep the artist's original for sculpting.
"""
import math
from pathlib import Path
import sys

from garment_code import decode, sample


def error(rows, shape, n):
    """Worst sampled deviation from the decoded curves, in millimetres."""
    worst = 0
    for j, row in enumerate(rows):
        ring = [sample(row, shape, j, math.tau*i/n) for i in range(n)]
        for i, p in enumerate(ring):
            q = ring[(i+1) % n]
            for t in (0.25, 0.5, 0.75):
                actual = sample(row, shape, j, math.tau*(i+t)/n)
                chord = [a+t*(b-a) for a, b in zip(p, q)]
                worst = max(worst, math.dist(actual, chord))
    return worst


def allocate(data, budget):
    groups = {}
    offsets = []
    def collect(name, n, rows, shape, arm, offset):
        # Keep both arms equally detailed, even after an asymmetric edit.
        group = "sleeves" if arm else name
        groups.setdefault(group, []).append((rows, shape))
        offsets.append((offset, group))
    decode(data, collect, with_offsets=True)
    if not groups:
        raise ValueError("empty garment")

    # N vertices per row and two N-gon caps give 2*N*rows - 4 triangles.
    # For each error threshold, the cheapest qualifying size per group
    # is optimal. Don't assume sampling error decreases at every step.
    choices = {}
    for group, pieces in groups.items():
        def cost(n):
            return sum(2*n*len(rows)-4 for rows, _ in pieces)
        choices[group] = [(max(error(rows, shape, n) for rows, shape in pieces), cost(n), n)
                          for n in range(6, 33, 2)]
    for limit in sorted({e for options in choices.values() for e, _, _ in options}):
        selected = {}
        total = 0
        for group, options in choices.items():
            match = next(((cost, n) for e, cost, n in options if e <= limit), None)
            if match is None:
                break
            used, selected[group] = match
            total += used
        if len(selected) == len(groups) and total <= budget:
            result = bytearray(data)
            for offset, group in offsets:
                result[offset] = selected[group]
            return bytes(result), total, limit, selected
    raise ValueError("triangle budget too small for six sides per piece")


if __name__ == "__main__":
    source, output, budget = sys.argv[1:]
    result, total, limit, sizes = allocate(Path(source).read_bytes(), int(budget))
    with Path(output).open("xb") as dest:
        dest.write(result)
    print(total, "triangles, maximum sampled chord error mm", round(limit, 3), sizes)
