"""Edit the riding jacket in Blender, then bake the two rest meshes in millimetres.

    blender -b --factory-startup --python-exit-code 2 -P tools/winter/shell.py -- \
        --source tools/winter/shell.json --save "$OUT/jacket.blend" --check "$RUST"
    blender -b --disable-autoexec "$OUT/jacket.blend" --python-exit-code 2 -P tools/winter/shell.py -- \
        --write-source tools/winter/shell.json --rust "$RUST"

Set RUST to the pattern module in the athlete's tailor directory. In Edit Mode
move vertices on Jacket and Sleeve, keeping the loop order and object origins.
The other arm is a mirror preview. The runtime supplies the gloves, hood, pack,
fabric and pose. The hip is at zero, +X right, +Y forward, +Z up.
"""

import argparse
import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector


PARTS = {
    "body": ("Jacket", 10, ("Gaiter", "Hem", "Hip", "Waist", "Chest", "Shoulder", "Yoke", "Neck")),
    "sleeve": ("Sleeve", 8, ("Root", "Clavicle", "Deltoid", "Bicep", "Upper elbow", "Elbow", "Lower elbow", "Wrist")),
}
STATIONS = (98, 166, 240, 312, 403, 495, 587, 646)


def validate(pattern):
    if not isinstance(pattern, dict) or pattern.keys() != PARTS.keys():
        raise ValueError("Expected exactly the two pieces body and sleeve")
    for key, (name, size, loops) in PARTS.items():
        rings = pattern[key]
        if not isinstance(rings, list) or len(rings) != len(loops):
            raise ValueError(f"{name} needs {len(loops)} rings")
        for row, ring in enumerate(rings):
            label = f"{name} {loops[row]}"
            if not isinstance(ring, list) or len(ring) != size:
                raise ValueError(f"{label} needs {size} points")
            cross_section = []
            for i, xyz in enumerate(ring):
                if not (isinstance(xyz, list) and len(xyz) == 3 and
                        all(type(v) is int and -32768 <= v <= 32767 for v in xyz)):
                    raise ValueError(f"{label} point {i} needs three signed 16-bit integer millimetres")
                x, y, z = xyz
                if key == "sleeve":
                    if abs(x - STATIONS[row]) > 17:
                        raise ValueError(f"{label} point {i} must stay within 17 mm of X = {STATIONS[row]} mm")
                    cross_section.append((y, z - 470))
                else:
                    if row and z <= rings[row - 1][i][2]:
                        raise ValueError(f"{label} point {i} must sit above the previous ring")
                    cross_section.append((x, y))
            # The first column starts at +X on the body, +Y on the arm.
            # Winding alone would accept a loop twice around the axis.
            angles = [math.atan2(v, u) for u, v in cross_section]
            if abs(angles[0]) >= math.pi / size:
                raise ValueError(f"{label} starts on the wrong seam")
            for i, (u, v) in enumerate(cross_section):
                a, b = cross_section[(i + 1) % size]
                if u * b <= v * a or (i and (angles[i] - angles[0]) % math.tau <=
                                      (angles[i - 1] - angles[0]) % math.tau):
                    raise ValueError(f"{label} folds back at point {i}")


def faces(size):
    for row in range(7):
        for i in range(size):
            a = row * size + i
            b = row * size + (i + 1) % size
            yield (a, b, b + size, a + size)


def cloth(name, rgb):
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*rgb, 1.)
    if bpy.app.version < (5, 0, 0):
        mat.use_nodes = True
    bsdf = mat.node_tree.nodes.get("Principled BSDF")
    bsdf.inputs["Base Color"].default_value = mat.diffuse_color
    bsdf.inputs["Roughness"].default_value = .72
    return mat


def build(pattern):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.name = "Alyeska · jacket rest pattern"
    scene.unit_settings.system = "METRIC"
    scene.unit_settings.length_unit = "MILLIMETERS"
    scene.world = bpy.data.worlds.new("Studio")
    scene.world.color = (.21, .23, .26)
    dyes = (cloth("Shell", (.027, .183, .397)), cloth("Yoke", (.022, .071, .126)),
            cloth("Stripe", (.91, .374, .038)), cloth("Side", (.018, .050, .081)))

    def add(name, data):
        obj = bpy.data.objects.new(name, data)
        scene.collection.objects.link(obj)
        return obj

    for key, (name, size, loops) in PARTS.items():
        mesh = bpy.data.meshes.new(name)
        verts = [tuple(v / 1000 for v in p) for ring in pattern[key] for p in ring]
        mesh.from_pydata(verts, [], list(faces(size)))
        mesh.update()
        obj = add(name, mesh)
        for row, label in enumerate(loops):
            group = obj.vertex_groups.new(name=f"{row} · {label}")
            group.add(list(range(row * size, (row + 1) * size)), 1., "REPLACE")
        if key == "sleeve":
            obj.modifiers.new("Other sleeve", "MIRROR").use_mirror_merge = False
        for mat in dyes:
            mesh.materials.append(mat)
        for face in mesh.polygons:
            band, i = divmod(face.index, size)
            if key == "body":
                side = i in (0, 4, 5, 9)
                if i == 2 or (band == 4 and side):
                    face.material_index = 2
                elif band == 0 or (band <= 3 and side):
                    face.material_index = 3
                else:
                    face.material_index = int(band >= 4)
            else:
                stripe = band in (3, 4) and i in (0, 4)
                face.material_index = 2 if stripe else int(band < 3)
            face.use_smooth = True

    target = Vector((0., 0., .23))
    for name, position, watts in (("Key", (1.4, 1.8, 2.1), 175), ("Fill", (-1.8, .8, 1.), 100),
                                  ("Rim", (0., -1.6, 1.6), 140)):
        lamp = add(name, bpy.data.lights.new(name, "AREA"))
        lamp.data.energy = watts
        lamp.data.size = 1.4
        lamp.location = position
        lamp.rotation_euler = (target - lamp.location).to_track_quat("-Z", "Y").to_euler()
    camera = add("Front", bpy.data.cameras.new("Front"))
    camera.location = (0., 3., .62)
    camera.rotation_euler = (target - camera.location).to_track_quat("-Z", "Y").to_euler()
    camera.data.type = "ORTHO"
    camera.data.ortho_scale = 1.6
    scene.camera = camera
    for screen in bpy.data.screens:
        for area in screen.areas:
            if area.type == "VIEW_3D":
                space = area.spaces.active
                space.overlay.show_extras = False
                space.shading.color_type = "MATERIAL"
                space.region_3d.view_location = target
                space.region_3d.view_distance = 1.3
                space.region_3d.view_rotation = camera.rotation_euler.to_quaternion()
                space.region_3d.view_perspective = "ORTHO"
    sleeve = scene.objects["Sleeve"]
    sleeve.select_set(True)
    bpy.context.view_layer.objects.active = sleeve


def read_meshes():
    pattern = {}
    bpy.context.view_layer.update()
    for key, (name, size, loops) in PARTS.items():
        obj = bpy.context.scene.objects.get(name)
        if not obj or obj.type != "MESH":
            raise ValueError(f"Missing rest mesh {name}. Use --source to open the pattern")
        if obj.parent or obj.constraints or obj.matrix_world != Matrix.Identity(4):
            raise ValueError(f"{name} has an object transform. Move its vertices in Edit Mode")
        mesh = obj.data
        if mesh.is_editmode:
            obj.update_from_editmode()
        if mesh.shape_keys or any(key != "sleeve" or m.type != "MIRROR" for m in obj.modifiers):
            raise ValueError(f"{name} must be a rest mesh. Only the sleeve mirror preview is supported")
        if (len(mesh.vertices) != size * len(loops) or len(mesh.edges) != size * (2 * len(loops) - 1)
                or [tuple(p.vertices) for p in mesh.polygons] != list(faces(size))):
            raise ValueError(f"{name} topology changed. Restore the original loop and face order")
        points = []
        for v in mesh.vertices:
            if not all(map(math.isfinite, v.co)):
                raise ValueError(f"{name} vertex {v.index} is not finite")
            points.append([round(c * 1000) for c in v.co])
        pattern[key] = [points[i:i + size] for i in range(0, len(points), size)]
    validate(pattern)
    return pattern


def encode(pattern, rust):
    pieces = []
    for key, (_, size, loops) in PARTS.items():
        rows = [json.dumps(row, separators=(",", ":")) for row in pattern[key]]
        if rust:
            header = f"pub(super) const {key.upper()}:[[[i16;3];{size}];{len(loops)}]=["
            pieces.append(header + "\n    " + ",\n    ".join(rows) + ",\n];")
        else:
            pieces.append(f'  "{key}": [\n    ' + ",\n    ".join(rows) + "\n  ]")
    if rust:
        return "// Generated by tools/winter/shell.py from tools/winter/shell.json.\n" + "\n".join(pieces) + "\n"
    return "{\n" + ",\n".join(pieces) + "\n}\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, help="Start a new scene from this rest pattern")
    parser.add_argument("--save", type=Path, help="Save the editable Blender scene")
    parser.add_argument("--write-source", type=Path, help="Write the edited rest pattern")
    parser.add_argument("--rust", type=Path, help="Write the game module")
    parser.add_argument("--check", type=Path, help="Check an existing game module for drift")
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    if not bpy.app.background:
        parser.error("Use background Blender")
    if args.source:
        pattern = json.loads(args.source.read_text(encoding="utf-8"))
        validate(pattern)
        build(pattern)
    baked = read_meshes()
    if args.source and baked != pattern:
        raise ValueError("Rest vertices changed on import")
    rust = encode(baked, True)
    if args.check and args.check.read_bytes() != rust.encode("utf-8"):
        raise ValueError(f"{args.check} differs from the Blender pattern")
    outputs = [path.resolve() for path in (args.save, args.write_source, args.rust) if path]
    if len(set(outputs)) != len(outputs):
        parser.error("Use a separate path for each output")
    if args.save and args.save.suffix.lower() != ".blend":
        parser.error("Use a .blend file for --save")
    if args.source and args.source.resolve() in outputs:
        parser.error("Use separate source and output files when building the scene")
    if bpy.data.filepath and Path(bpy.data.filepath).resolve() in outputs:
        parser.error("Save changes to a new file, separate from the open scene")
    for path in outputs:
        path.parent.mkdir(parents=True, exist_ok=True)
    if args.write_source:
        args.write_source.write_text(encode(baked, False), encoding="utf-8")
    if args.rust:
        args.rust.write_text(rust, encoding="utf-8")
    if args.save:
        bpy.ops.wm.save_as_mainfile(filepath=str(args.save.resolve()), compress=True)
    print("Jacket and sleeve validated from 144 rest vertices")


if __name__ == "__main__":
    main()
