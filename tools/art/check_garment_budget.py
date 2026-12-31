"""Run with python3 tools/art/check_garment_budget.py, without Blender."""
from pathlib import Path

from explorer import winter
from garment_budget import allocate
from garment_code import decode, measure


def check():
    path = Path(__file__).resolve().parents[2] / "core/crates/guns-models/src/living/explorer/winter.gar"
    signature = path.read_bytes()
    offsets = set()
    decode(signature, lambda *args: offsets.add(args[-1]), with_offsets=True)
    previous = float("inf")
    for budget, uniform in [(860, 8), (1740, 16)]:
        fitted, count, error, sizes = allocate(signature, budget)
        assert len(fitted) == len(signature)
        assert all(a == b or i in offsets for i, (a, b) in enumerate(zip(signature, fitted)))
        triangles = []
        def inspect(name, n, rows, shape, arm):
            assert n == sizes["sleeves" if arm else name]
            triangles.append(2*n*len(rows)-4)
        decode(fitted, inspect)
        assert sum(triangles) == count <= budget
        assert error < previous
        previous = error
        # Check against the original unquantised pattern as well.
        print("Budget", budget, sizes)
        assert measure(winter, fitted, 0) < measure(winter, signature, uniform)
    try:
        allocate(signature, 639)
    except ValueError as exc:
        assert "too small" in str(exc)
    else:
        raise AssertionError("accepted a budget below the minimum")


if __name__ == "__main__":
    check()
