"""Blender -b --factory-startup --python-exit-code 1 -P tools/art/check_explorer.py"""
from pathlib import Path
import sys
import tempfile

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
import explorer
from garment_code import decode, sample


def check(folder):
    explorer.OUT = folder / "explorer.mesh"
    signature = folder / "explorer/winter.gar"
    signature.parent.mkdir()
    source = folder / "editable.blend"
    explorer.build(str(source), explorer.winter)
    explorer.bake()
    original = signature.read_bytes(), explorer.OUT.read_bytes()
    bpy.ops.wm.open_mainfile(filepath=str(source))
    explorer.bake()
    assert (signature.read_bytes(), explorer.OUT.read_bytes()) == original

    # Move a single point on the left elbow by nine millimetres. The right
    # sleeve must retain the same shape after re-fitting the edited garment.
    vertex = bpy.data.objects["Left sleeve"].data.vertices[80]
    vertex.co.x -= 0.009
    target = vertex.co.x * 1000
    explorer.bake()
    sleeves = {}

    def record(name, n, rows, shape, arm):
        if arm:
            sleeves[arm] = sample(rows[8], shape, 8, 0)[0]

    decode(signature.read_bytes(), record)
    assert abs(sleeves[-1] - target) < 0.5
    assert abs(sleeves[1] - 303) < 0.5
    print("Reopened both assets, left elbow error mm", abs(sleeves[-1] - target),
          "right elbow mm", sleeves[1])


with tempfile.TemporaryDirectory() as tmp:
    check(Path(tmp))
