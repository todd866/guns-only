#!/usr/bin/env python3
"""Put one finished part of a .glb in the place of the same part in another that shares its textures.

    python3 tools/workshop/transplant.py FROM.glb INTO.glb PART [PART...]

For a part that loses too much in the lighter model: a wheel's rim that stands against the road shows every corner it has.
Bake the daylight again afterwards (`guns shade INTO.glb --grow 0`), so that the file knows what it was baked for.
"""
import json
import struct
import sys
from pathlib import Path


def read(path: Path) -> tuple[dict, bytes]:
    data = path.read_bytes()
    size = struct.unpack_from("<I", data, 12)[0]
    return json.loads(data[20:20 + size]), data[28 + size:]


def write(path: Path, doc: dict, body: bytes) -> None:
    body += b"\0" * (-len(body) % 4)
    doc["buffers"][0]["byteLength"] = len(body)
    text = json.dumps(doc, separators=(",", ":")).encode()
    text += b" " * (-len(text) % 4)
    whole = struct.pack("<III", 0x46546C67, 2, 28 + len(text) + len(body))
    path.write_bytes(whole + struct.pack("<II", len(text), 0x4E4F534A) + text + struct.pack("<II", len(body), 0x004E4942) + body)


def names(doc: dict, key: str) -> list[str | None]:
    return [m.get("name") for m in doc.get(key, [])]


def main(source: str, target: str, parts: list[str]) -> None:
    there, rich = read(Path(source))
    here, body = read(Path(target))
    used = set()
    for part in parts:
        giver = next(n for n in there["nodes"] if n.get("name") == part)
        taker = next(n for n in here["nodes"] if n.get("name") == part)
        mesh = json.loads(json.dumps(there["meshes"][giver["mesh"]]))
        views: dict[int, int] = {}

        def bring(index: int) -> int:
            nonlocal body
            accessor = dict(there["accessors"][index])
            view = accessor["bufferView"]
            if view not in views:
                old = dict(there["bufferViews"][view])
                start = old.get("byteOffset", 0)
                body += b"\0" * (-len(body) % 4)
                old["byteOffset"] = len(body)
                body += rich[start:start + old["byteLength"]]
                here["bufferViews"].append(old)
                views[view] = len(here["bufferViews"]) - 1
            accessor["bufferView"] = views[view]
            here["accessors"].append(accessor)
            return len(here["accessors"]) - 1

        for primitive in mesh["primitives"]:
            primitive["attributes"] = {k: bring(v) for k, v in primitive["attributes"].items()}
            primitive["indices"] = bring(primitive["indices"])
            if "material" in primitive:
                primitive["material"] = names(here, "materials").index(there["materials"][primitive["material"]].get("name"))
        here["meshes"][taker["mesh"]] = mesh
        for key in ("extras", "translation", "rotation", "scale", "matrix"):
            taker.pop(key, None)
            if key in giver:
                taker[key] = giver[key]
        used.add(part)
    # Leave out what nothing points to any more.
    keep = sorted({i for m in here["meshes"] for p in m["primitives"] for i in [*p["attributes"].values(), p["indices"]]})
    number = {old: new for new, old in enumerate(keep)}
    for m in here["meshes"]:
        for p in m["primitives"]:
            p["attributes"] = {k: number[v] for k, v in p["attributes"].items()}
            p["indices"] = number[p["indices"]]
    here["accessors"] = [here["accessors"][i] for i in keep]
    wanted = {a["bufferView"] for a in here["accessors"]} | {i["bufferView"] for i in here.get("images", []) if "bufferView" in i}
    fresh, where, packed = [], {}, b""
    for i, view in enumerate(here["bufferViews"]):
        if i not in wanted:
            continue
        start = view.get("byteOffset", 0)
        packed += b"\0" * (-len(packed) % 4)
        where[i] = len(fresh)
        fresh.append({**view, "byteOffset": len(packed)})
        packed += body[start:start + view["byteLength"]]
    for a in [*here["accessors"], *here.get("images", [])]:
        if "bufferView" in a:
            a["bufferView"] = where[a["bufferView"]]
    here["bufferViews"] = fresh
    write(Path(target), here, packed)
    print(f"{target}: {', '.join(sorted(used))} from {source}, {len(packed) / 1e3:.0f} kB")


if __name__ == "__main__":
    if len(sys.argv) < 4:
        raise SystemExit(__doc__)
    main(sys.argv[1], sys.argv[2], sys.argv[3:])
