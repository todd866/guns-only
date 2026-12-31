"""Run with python3 tools/art/garment_code.py OUTPUT to fit the explorer's winter gear.
Inspect with Blender -b -P tools/art/explorer.py -- reconstruct OUTPUT FILE.blend 32.
Only the encoder needs the authored pattern. Measurements are in millimetres.
"""
import math
from pathlib import Path
from timeit import repeat
import struct
import sys

# Closed garment sections have a periodic position in each axis. Store the
# mean and significant sine/cosine coefficients at 1/8 mm, through harmonic 12.
def basis(u, v):
    yield 1.
    a, b = u, v
    for _ in range(12):
        yield a
        yield b
        a, b = a*v + b*u, b*v - a*u


def sample(section, shape, j, a):
    height, x, y, width, depth, _ = section
    u, v = math.sin(a), math.cos(a)
    return shape(j, u, v, x + width*u, y + depth*v, height)


def coefficients(points):
    # On an edited ring of even length the highest cosine is sampled at
    # alternating +1/-1, so its norm is the same as the constant term.
    n = len(points)
    angles = [math.tau*i/n for i in range(n)]
    waves = list(zip(*(basis(math.sin(a), math.cos(a)) for a in angles)))
    for axis, values in enumerate(zip(*points)):
        for i, wave in enumerate(waves[:n+1]):
            if n % 2 == 0 and i == n-1:
                continue
            factor = 1 if i == 0 or i == n else 2
            yield 3*i+axis, sum(x*y for x, y in zip(wave, values)) * factor/n


def encode(pattern, edits=None):
    data = bytearray(b"GAR1")
    remaining = dict(edits or {})

    def fit(name, n, sections, shape, arm=0):
        label = name.encode()
        data.extend(struct.pack("<BbBB", len(label), arm, n, len(sections)))
        data.extend(label)
        edited = remaining.pop(name) if edits is not None else None
        if edited and (len(edited[0]) != n*len(sections) or edited[2] != arm):
            raise ValueError(f"{name}: keep rings and arm assignments intact")
        for j, section in enumerate(sections):
            points = [sample(section, shape, j, math.tau*i/128) for i in range(128)]
            weights = dict(coefficients(points))
            fabric = section[-1]
            if edited:
                vertices, fabrics, _ = edited
                fabric = fabrics[j]
                # Preserve the original high-frequency folds between vertices.
                # Only the artist's displacement needs fitting at mesh resolution.
                delta = []
                for i, xyz in enumerate(vertices[j*n:(j+1)*n]):
                    base = sample(section, shape, j, math.tau*i/n)
                    delta.append(tuple(x-y for x,y in zip(xyz,base)))
                if any(abs(x) > 0.001 for d in delta for x in d):
                    for key, value in coefficients(delta):
                        weights[key] += value
            terms = [(key, round(8*w)) for key,w in weights.items() if abs(round(8*w)) >= 2]
            data.extend(bytes((fabric, len(terms))))
            for term in terms:
                data.extend(struct.pack("<Bh", *term))
    pattern(fit)
    if remaining:
        raise ValueError(f"unknown garment pieces: {list(remaining)}")
    return bytes(data)


def decode(data, emit, sides=0, *, with_offsets=False):
    if data[:4] != b"GAR1" or (sides and not 6 <= sides <= 128):
        raise ValueError("invalid garment or tessellation")
    pos = 4
    while pos < len(data):
        length, arm, n, count = struct.unpack_from("<BbBB", data, pos)
        size_offset = pos + 2
        pos += 4
        name = data[pos:pos+length].decode()
        pos += length
        rows, rings = [], []
        for _ in range(count):
            fabric, k = struct.unpack_from("BB", data, pos)
            pos += 2
            rows.append((0, 0, 0, 0, 0, fabric))
            rings.append(list(struct.iter_unpack("<Bh", memoryview(data)[pos:pos+3*k])))
            pos += 3*k

        def point(j, u, v, *_, coeffs=rings):
            weights = tuple(basis(u, v))
            xyz = [0., 0., 0.]
            for key, q in coeffs[j]:
                xyz[key % 3] += weights[key // 3] * (q / 8)
            return xyz
        if with_offsets:
            emit(name, sides or n, rows, point, arm, size_offset)
        else:
            emit(name, sides or n, rows, point, arm)


def verify(pattern, data):
    originals = {}
    pattern(lambda name, n, rows, shape, arm=0: originals.update({name:(n, rows, shape, arm)}))
    errors = []

    def compare(name, n, rows, shape, arm):
        expected, source, fn, joint = originals.pop(name)
        assert n == expected and arm == joint
        assert [r[-1] for r in rows] == [r[-1] for r in source]
        start = len(errors)
        for j, row in enumerate(source):
            for i in range(257):
                # Half-step offset and a coprime sample count avoid the fitting grid.
                a = math.tau*(i+0.37)/257
                errors.append(math.dist(sample(row, fn, j, a), sample(rows[j], shape, j, a)))
        print(name, "max mm", round(max(errors[start:]), 3))
    decode(data, compare)
    assert not originals
    rms = math.sqrt(sum(e*e for e in errors)/len(errors))
    print(len(data), "bytes,", len(errors), "probe points, RMS mm", round(rms, 3), "max mm", round(max(errors), 3))
    assert rms < 1 and max(errors) < 4


def measure(pattern, data, sides):
    # Compare the actual straight edges of the reconstructed sections with
    # the original continuous pattern. This includes the cost of faceting.
    source = {}

    def reference(name, n, rows, shape, arm=0):
        source[name] = (rows, shape)
    pattern(reference)

    def construct():
        result = {}

        def mesh(name, n, rows, shape, arm):
            result[name] = [[sample(row, shape, j, math.tau*i/n) for i in range(n)]
                            for j, row in enumerate(rows)]
        decode(data, mesh, sides)
        return result

    pieces = construct()
    times = repeat(construct, number=5, repeat=5)
    errors = []
    triangles = 0
    for name, rings in pieces.items():
        rows, shape = source[name]
        triangles += 2*len(rings)*len(rings[0])-4
        for j, ring in enumerate(rings):
            for i, vertex in enumerate(ring):
                other = ring[(i+1) % len(ring)]
                for u in (0.25, 0.5, 0.75):
                    p = sample(rows[j], shape, j, math.tau*(i+u)/len(ring))
                    q = [x + u*(y-x) for x, y in zip(vertex, other)]
                    errors.append(math.dist(p, q))
    print(sides or "authored", "sides,", triangles, "triangles, worst edge error mm",
          round(max(errors), 2), "median Python vertex generation ms", round(sorted(times)[2]*200, 2))
    return max(errors)


if __name__ == "__main__":
    from explorer import winter
    encoded = encode(winter)
    verify(winter, encoded)
    coarse, medium, fine = [measure(winter, encoded, n) for n in (8, 16, 32)]
    assert fine < medium < coarse
    measure(winter, encoded, 0)
    Path(sys.argv[1]).write_bytes(encoded)
