#!/usr/bin/env python3
"""Makes the files that the web page downloads, much smaller than the ones the apps carry.

    pack.py ASSETS OUT CODE SOUND

ASSETS is core/assets, CODE the compiled program and SOUND the synthesiser. Writes files named after their contents into OUT/data, and OUT/files.json, which
says what each is called, how large it is and whether it is squeezed.

The page flies as soon as the "first" files are there and fetches the rest behind the flight.
Needs numpy, pillow and zstandard.
"""

import gzip
import hashlib
import io
import json
import lzma
import re
import struct
import subprocess
import sys
from pathlib import Path

if __name__ == "__main__":
    # Before anything else: it stops here if there is mail that is not for everybody.
    if subprocess.run([sys.executable, Path(__file__).resolve().parents[2] / "tools/private-mail", sys.argv[1]]).returncode:
        sys.exit(1)

import numpy as np
import zstandard
from PIL import Image

NEAR = 4096
CELL = 16  # near nodes to one node of the floor map: 480 m
TILE = 256 * 30.0  # metres to a side of one tile of anything near
# What core/crates/guns-world/src/maps.rs says of each map: its files, metres in one step of the floor map, and
# the places, east and north, that somebody may fly low over in the first seconds.
MAPS = {
    1: {"world": "world.gwp", "step": 9.0,
        # Where a flight begins, the photographs, and the runway.
        "early": [(18_000.0, 42_000.0), (-41_000.0, -20_500.0), (32_700.0, 30_500.0)]},
    2: {"world": "alaska.gwp", "roads": "alaska.gwr", "towns": "alaska.gwt", "step": 12.0,
        # Over the Knik Arm.
        "early": [(-27_500.0, 12_500.0)]},
}
HEADER, ENTRY = 32, 40


def near_heights(world):
    """Metres above sea level at every node of the near grid. The layout is in world/FORMAT.md."""
    count = struct.unpack_from("<I", world, 12)[0]
    out = np.zeros((NEAR, NEAR), np.float32)
    seen = 0
    for i in range(count):
        entry = struct.unpack_from("<BBHHHQIIffII", world, 32 + 40 * i)
        layer, level, column, row, side, at, squeezed, plain, base, step = entry[:10]
        if (layer, level) != (0, 0):
            continue
        body = zstandard.ZstdDecompressor().decompress(world[at : at + squeezed], plain)
        low, high = np.frombuffer(body, np.uint8).reshape(2, side, side).astype(np.int32)
        z = low | high << 8
        # Each height is stored as its difference from west + south - southwest, so two running sums
        # bring it back.
        steps = ((z >> 1) ^ -(z & 1)).cumsum(0).cumsum(1)
        out[row * side : (row + 1) * side, column * side : (column + 1) * side] = base + steps * step
        seen += 1
    assert seen == 256, f"{seen} tiles of near heights"
    return out


def draft(world, early):
    """A pack of the same format with enough to begin on: everything coarsely, and round those places finely.
    `Pack::is_draft` tells it from a whole one."""
    count = struct.unpack_from("<I", world, 12)[0]
    kept = []
    for i in range(count):
        entry = list(struct.unpack_from("<BBHHHQIIffII", world, HEADER + ENTRY * i))
        layer, level, column, row = entry[:4]
        near = layer in (0, 2, 3)
        size = TILE * 2**level
        away = min(max(max(corner * size - 61_440 - at, at - (corner + 1) * size + 61_440) for corner, at in zip((column, row), place)) for place in early)
        reach = {0: 9_000.0, 1: 16_000.0}.get(level if layer == 0 else 0, 1e9)
        # Of the far heights only the finest are ever read.
        if away < reach if near else level == 0:
            kept.append(entry)
    at = HEADER + ENTRY * len(kept)
    directory, bodies = b"", b""
    for entry in kept:
        body = world[entry[5] : entry[5] + entry[6]]
        entry[5] = at + len(bodies)
        directory += struct.pack("<BBHHHQIIffII", *entry)
        bodies += body
    return world[:12] + struct.pack("<IQQ", len(kept), at, at + len(bodies)) + directory + bodies


def floor_map(world, step):
    """The highest land within one cell of each node, rounded up, so that it is never below the land."""
    heights = near_heights(world)
    padded = np.pad(heights, ((0, 1), (0, 1)), "edge")
    nodes = NEAR // CELL
    block = np.array([[padded[j * CELL : j * CELL + CELL + 1, i * CELL : i * CELL + CELL + 1].max() for i in range(nodes)] for j in range(nodes)])
    around = np.pad(block, ((1, 0), (1, 0)), "edge")
    highest = np.maximum.reduce([around[1:, 1:], around[:-1, 1:], around[1:, :-1], around[:-1, :-1]])
    steps = np.ceil(highest / step)
    assert steps.max() <= 255
    return steps.astype(np.uint8).tobytes()


def webp(picture, quality):
    out = io.BytesIO()
    picture.save(out, "WEBP", quality=quality, method=6)
    return out.getvalue()


def spread(plane, used):
    """What lies on the model, carried on over the rest of the picture, which nobody sees. An edge between something and
    nothing costs more to send than all that is on the jet."""
    steps = [(plane * used, used)]
    while len(used := steps[-1][1]) > 1:
        total, share = (a[::2, ::2] + a[1::2, ::2] + a[::2, 1::2] + a[1::2, 1::2] for a in (steps[-1][0], used))
        steps.append((total / np.maximum(share, 1), (share > 0) * 1.0))
    out = steps.pop()[0]
    for total, used in reversed(steps):
        out = np.where(used > 0, total, out.repeat(2, 0).repeat(2, 1))
    return np.clip(out + 0.5, 0, 255).astype(np.uint8)


def skin(color, detail, side, quality, rough=None):
    """A colour picture, and the other five values of each texel as grey pictures one above another,
    of a quality of their own if `rough` says so.
    See `skin` in guns-web/src/prepare.rs."""
    color, detail = (np.asarray(Image.open(p).convert("RGBA").resize((side, side), Image.BOX)) for p in (color, detail))
    # A slope of nothing and nothing is steeper than any there is: that is where no part of the model lies.
    used = (detail[..., :2].max(2) > 8) * 1.0
    color, detail = (np.stack([spread(p[..., k], used) for k in range(4)], 2) for p in (color, detail))
    planes = np.concatenate([color[..., 3], *(detail[..., k] for k in range(4))])
    return webp(Image.fromarray(color[..., :3]), quality), webp(Image.fromarray(planes).convert("RGB"), rough or quality)


def plainer(model):
    """A model to the nearest half millimetre, with its faces to the nearest half degree: what goes beyond that cannot be seen
    in the few seconds that it is, and does not squeeze. The file is laid out as before."""
    long = struct.unpack_from("<I", model, 12)[0]
    layout, start = json.loads(model[20 : 20 + long]), 28 + long
    body = bytearray(model)
    steps = {"POSITION": 2048, "NORMAL": 128, "TEXCOORD_0": 8192}
    for mesh in layout["meshes"]:
        for part in mesh["primitives"]:
            for name, which in part["attributes"].items():
                values = layout["accessors"][which]
                view = layout["bufferViews"][values["bufferView"]]
                # Already no wider than it needs to be: see tools/workshop/slim.py.
                if values["componentType"] != 5126:
                    assert values["componentType"] in (5120, 5121, 5122, 5123), name
                    continue
                assert "byteStride" not in view, name
                at, count = start + view.get("byteOffset", 0), view["byteLength"] // 4
                exact = np.frombuffer(model, "<f4", count, at)
                body[at : at + 4 * count] = (np.round(exact * steps[name]) / steps[name] + 0.0).astype("<f4").tobytes()
    return bytes(body)


def squeezed_hard(body):
    """As a .lzma file, which unsqueeze.js opens: a quarter smaller than gzip, and slower to open. For what is waited for."""
    tries = []
    # What suits a program, a model and a map.
    for lc, lp, pb in ((4, 0, 0), (1, 2, 2), (3, 0, 0)):
        how = {"id": lzma.FILTER_LZMA1, "preset": 9 | lzma.PRESET_EXTREME, "dict_size": 1 << 24, "lc": lc, "lp": lp, "pb": pb}
        tries.append(lzma.compress(body, format=lzma.FORMAT_ALONE, filters=[how]))
    best = min(tries, key=len)
    # Python leaves the length out.
    return best[:5] + struct.pack("<Q", len(body)) + best[13:]


def unremarked(code, shaders):
    """The program without what only people need in its shaders, which are in it as they were written: the remarks, and the
    spaces between things. As much room as they took is left at the end of each, so that nothing else moves."""
    found = 0
    for path in sorted(shaders.rglob("*.wgsl")):
        text = path.read_bytes()
        bare = re.sub(rb"\s+", b" ", re.sub(rb"//[^\n]*", b"", text))
        # Only round those that mean the same whatever they touch.
        bare = re.sub(rb" ?([+(){},;:]) ?", rb"\1", bare).ljust(len(text))
        found += text in code
        code = code.replace(text, bare)
    assert found > 20, f"only {found} shaders are in the program as they were written"
    return code


def main(assets, out, code, sound):
    models = assets / "models"
    data = out / "data"
    data.mkdir(parents=True, exist_ok=True)
    files = {}

    def put(name, first, body, squeeze=True):
        """Squeezed files are given a plain ending, or some servers would unsqueeze them on the way."""
        how = ("lzma" if first else "gzip") if squeeze else None
        sent = {"lzma": squeezed_hard, "gzip": lambda b: gzip.compress(b, 9, mtime=0), None: bytes}[how](body)
        path = f"data/{name}-{hashlib.sha256(sent).hexdigest()[:12]}.bin"
        (out / path).write_bytes(sent)
        files[name] = {"path": path, "bytes": len(sent), "squeezed": how, "first": first}

    jet = (models / "f15_color.webp", models / "f15_detail.webp")
    # Seen for the first seconds only.
    color, planes = skin(*jet, 1024, 50, 25)
    put("code", True, unremarked(code.read_bytes(), assets.parent / "crates/guns-render/src"))
    # Every word that is not an instrument. With the first files: the first picture already has words on it.
    put("lettering", True, (assets / "lettering/overpass.bin").read_bytes())
    worlds = {number: (assets / "world" / m["world"]).read_bytes() for number, m in MAPS.items()}
    for number, m in MAPS.items():
        put(f"floor-{number}", True, floor_map(worlds[number], m["step"]))
    put("jet-light", True, plainer((models / "f15_lod1.glb").read_bytes()))
    put("jet-light-color", True, color, squeeze=False)
    put("jet-light-planes", True, planes, squeeze=False)

    put("sound", False, sound.read_bytes())
    # Squeezed already. The ground is fetched only when the story goes there.
    put("sound-flight", False, (assets / "sound/flight.gsn").read_bytes(), squeeze=False)
    put("sound-helo", False, (assets / "sound/helo.gsn").read_bytes(), squeeze=False)
    put("sound-ground", False, (assets / "sound/ground.gsn").read_bytes(), squeeze=False)
    put("sound-anthem", False, (assets / "sound/anthem.gsn").read_bytes(), squeeze=False)
    put("jet", False, (models / "f15_lod0.glb").read_bytes())
    put("jet-far", False, (models / "f15_lod2.glb").read_bytes())
    # As the apps have them: his own paint, the other pilot's, and the bumps that both share.
    for name, file in (("jet-color", "color"), ("jet-blue", "blue_color"), ("jet-detail", "detail")):
        put(name, False, (models / f"f15_{file}.webp").read_bytes(), squeeze=False)
    color, planes = skin(models / "cockpit_color.webp", models / "cockpit_detail.webp", 2048, 88)
    for name in ("airlifter.glb", "airlifter_open.glb", "tanker.glb", "radar.glb", "heavies_color.png", "heavies_detail.png"):
        put(name.split(".")[0], False, (models / name).read_bytes())
    put("cockpit", False, (models / "cockpit.glb").read_bytes())
    put("cockpit-color", False, color, squeeze=False)
    put("cockpit-planes", False, planes, squeeze=False)
    # Only fetched by somebody who chooses to fly one of them. The game says which files those are.
    crafts = (assets.parent / "crates/guns-app/src/craft.rs").read_text()
    for path in sorted(models / name for name in set(re.findall(r'"models/([a-z0-9_.]+)"', crafts)) - files.keys()):
        put(path.name, False, path.read_bytes(), squeeze=path.suffix == ".glb")
    put("scenery", False, (assets / "scenery/scenery.gws").read_bytes())
    for number, m in MAPS.items():
        put(f"draft-{number}", False, draft(worlds[number], m["early"]), squeeze=False)
        put(f"world-{number}", False, worlds[number], squeeze=False)
        for kind in ("roads", "towns"):
            if kind in m:
                put(f"{kind}-{number}", False, (assets / "world" / m[kind]).read_bytes(), squeeze=False)

    # The days and stations of a campaign and what stands about on them, which this repository does not have, or else the sample.
    written = lambda folder: sorted(p for p in folder.glob("*.txt") if re.fullmatch(r"(day-\d+|(radio|tv|props)-[\w-]+)", p.stem))
    ours, sample = written(assets / "inbox"), written(assets.parent / "crates/guns-app/week")
    name = lambda stem: f"day {int(stem[4:])}" if stem.startswith("day-") else stem.replace("-", " ", 1)
    text = "" if ours else "== sample\n"
    put("mail", True, (text + "\n".join(f"== {name(p.stem)}\n{p.read_text()}" for p in ours or sample)).encode())

    (out / "files.json").write_text(json.dumps(files, indent=1) + "\n")
    for name, f in files.items():
        print(f"{'first' if f['first'] else '     '} {f['bytes'] / 1e3:9.0f} kB  {name}")


if __name__ == "__main__":
    main(*map(Path, sys.argv[1:5]))
