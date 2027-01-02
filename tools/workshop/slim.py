"""Stores a finished model no wider than it needs to be.

    python3 tools/workshop/slim.py core/assets/models/NAME.glb ...

Places and directions go from four bytes a number to two, and places on a picture too: 0.25 mm on a fighter and a thirtieth of
a dot on the largest sheet, which nobody sees. A file with daylight in it keeps its places and directions as they are, because
`guns shade` knows the file again by them. What is narrow already stays. Needs NumPy.
"""

import json
import struct
import sys

import numpy as np

KINDS = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}


def slim(path):
    raw = open(path, "rb").read()
    words = struct.unpack_from("<I", raw, 12)[0]
    scene, body = json.loads(raw[20 : 20 + words]), raw[28 + words :]

    def read(index):
        a = scene["accessors"][index]
        view = scene["bufferViews"][a["bufferView"]]
        kind, wide = KINDS[a["componentType"]], WIDE[a["type"]]
        assert "byteStride" not in view or view["byteStride"] == kind().nbytes * wide, "numbers that are woven together"
        return np.frombuffer(body, kind, a["count"] * wide, view.get("byteOffset", 0) + a.get("byteOffset", 0)).reshape(-1, wide)

    used = {}
    for mesh in scene["meshes"]:
        for part in mesh["primitives"]:
            for name, index in [*part["attributes"].items(), ("INDEX", part.get("indices"))]:
                if index is not None:
                    used[index] = name
    values = {index: read(index) for index in used}
    lit = "shadeFingerprint" in scene.get("extras", {})
    for number, mesh in enumerate(scene["meshes"]):
        nodes = [n for n in scene["nodes"] if n.get("mesh") == number]
        places = [p["attributes"]["POSITION"] for p in mesh["primitives"]]
        wide = [scene["accessors"][i]["componentType"] == 5126 for i in places]
        if all(wide) and not lit and nodes and not any("size" in n.get("extras", {}) for n in nodes):
            # One size for the mesh: every piece of it hangs on the same nodes. Six figures of it say the same in every reader.
            size = float(f"{max(np.abs(values[i]).max() for i in places) * 1.00001:.6g}")
            for i in set(places):
                values[i] = np.rint(values[i].astype(np.float64) / size * 32767).astype(np.int16)
                scene["accessors"][i] = {"componentType": 5122, "normalized": True, "type": "VEC3"}
            for n in nodes:
                n.setdefault("extras", {})["size"] = size
    for index, name in used.items():
        a = scene["accessors"][index]
        if a["componentType"] != 5126:
            continue
        if name == "NORMAL" and not lit:
            long = np.linalg.norm(values[index], axis=1, keepdims=True)
            values[index] = np.rint(values[index] / np.maximum(long, 1e-9) * 32767).astype(np.int16)
            scene["accessors"][index] = {"componentType": 5122, "normalized": True, "type": "VEC3"}
        elif name == "TEXCOORD_0" and values[index].min() >= 0 and values[index].max() <= 1:
            values[index] = np.rint(values[index].astype(np.float64) * 65535).astype(np.uint16)
            scene["accessors"][index] = {"componentType": 5123, "normalized": True, "type": "VEC2"}

    out, views, accessors, place = bytearray(), [], [], {}
    for index in sorted(used):
        data = np.ascontiguousarray(values[index]).tobytes()
        out += bytes(-len(out) % 4)
        old = {k: v for k, v in scene["accessors"][index].items() if k not in ("bufferView", "byteOffset", "min", "max")}
        place[index] = len(accessors)
        accessors.append({**old, "bufferView": len(views), "count": len(values[index])})
        views.append({"buffer": 0, "byteOffset": len(out), "byteLength": len(data)})
        out += data
    out += bytes(-len(out) % 4)
    for mesh in scene["meshes"]:
        for part in mesh["primitives"]:
            part["attributes"] = {k: place[i] for k, i in part["attributes"].items()}
            if "indices" in part:
                part["indices"] = place[part["indices"]]
    scene["accessors"], scene["bufferViews"], scene["buffers"] = accessors, views, [{"byteLength": len(out)}]
    text = json.dumps(scene, separators=(",", ":"), ensure_ascii=False).encode()
    text += b" " * (-len(text) % 4)
    new = struct.pack("<4sIII4s", b"glTF", 2, 28 + len(text) + len(out), len(text), b"JSON") + text + struct.pack("<I4s", len(out), b"BIN\0") + out
    if len(new) < len(raw):
        open(path, "wb").write(new)
    print(f"{path.rsplit('/', 1)[-1]}: {len(raw) // 1000} to {min(len(new), len(raw)) // 1000} kB")


for path in sys.argv[1:]:
    slim(path)
