"""Make an editable four-pose Alyeska fitting study from the game's chase meshes.

    blender --background --factory-startup --python-exit-code 2 --python tools/winter/chase.py -- INPUT OUT

INPUT contains neutral.obj, heel.obj, ski.obj and wing.obj. Each o record
names a garment or equipment section, v carries xyz and linear RGB, and f
uses three positive file-wide indices. The two board poses share a viewing
angle. The pilot faces the camera for a check of the shoulder straps, liner
and goggles. Mesh, balance and pack position come from the simulation.
Studio lighting and inferred normals are for inspection only. Add --jump
for the two Indy and two compression exports from the same test. The
second sheet looks down over the rider's shoulders and along the pack.
"""

from __future__ import annotations

import argparse
import math
import sys
from collections import defaultdict
from pathlib import Path

import bmesh
import bpy
from mathutils import Matrix, Vector


def read_sections(path):
    """Rotate right, up, downhill to Blender X, Z, −Y. One unit is a metre."""
    vertices = []
    parts = defaultdict(list)
    section = None
    with path.open(encoding="utf-8") as stream:
        for line_no, raw in enumerate(stream, 1):
            fields = raw.partition("#")[0].split()
            if not fields:
                continue
            op, values = fields[0], fields[1:]
            if op == "o" and values:
                section = " ".join(values)
            elif op == "v" and len(values) == 6:
                x, y, z, r, g, b = map(float, values)
                if not all(map(math.isfinite, (x, y, z, r, g, b))):
                    raise ValueError(f"{path}:{line_no} non-finite position or dye")
                vertices.append(((x, -z, y), (r, g, b, 1.0)))
            elif op == "f" and section and len(values) == 3:
                indices = tuple(map(int, values))
                if min(indices) < 1 or max(indices) > len(vertices):
                    raise ValueError(f"{path}:{line_no} invalid triangle {indices}")
                parts[section].append(tuple(vertices[i - 1] for i in indices))
            else:
                raise ValueError(f"{path}:{line_no} unexpected record {raw!r}")
    if not parts:
        raise ValueError(f"{path} contains no rider sections")
    return parts


def material(name, roughness, base=None):
    mat = bpy.data.materials.new(name)
    if bpy.app.version < (5, 0, 0):
        mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    nodes.clear()
    output = nodes.new("ShaderNodeOutputMaterial")
    shader = nodes.new("ShaderNodeBsdfPrincipled")
    shader.location = (-300, 0)
    shader.inputs["Roughness"].default_value = roughness
    if base is None:
        dye = nodes.new("ShaderNodeVertexColor")
        dye.layer_name = "Resort dye"
        dye.location = (-580, 0)
        links.new(dye.outputs["Color"], shader.inputs["Base Color"])
    else:
        shader.inputs["Base Color"].default_value = (*base, 1)
    links.new(shader.outputs["BSDF"], output.inputs["Surface"])
    return mat


def link(collection, name, data):
    obj = bpy.data.objects.new(name, data)
    collection.objects.link(obj)
    return obj


def garment(collection, root, name, triangles, materials):
    # The GPU streams separate vertices for each triangle. Weld within one
    # pattern piece only, and retain different dyes on either side of a seam.
    table, faces, colours = {}, [], []
    for tri in triangles:
        face = tuple(table.setdefault(p, len(table)) for p, _ in tri)
        if len(set(face)) == 3:
            faces.append(face)
            colours.extend(channel for _, rgba in tri for channel in rgba)
    if not faces:
        raise ValueError(f"{name} has no usable faces")
    data = bpy.data.meshes.new(name)
    data.from_pydata(list(table), [], faces)
    data.update()
    colour = data.color_attributes.new(name="Resort dye", type="FLOAT_COLOR", domain="CORNER")
    colour.data.foreach_set("color", colours)
    hard = any(k in name.lower() for k in ("helmet", "boot", "toggle", "pole", "ski", "board"))
    data.materials.append(materials[hard])
    # Cloth rings have soft shoulders. Keep edges on hardware and avoid
    # smoothing across the two sides of an overlapping cuff.
    bm = bmesh.new()
    try:
        bm.from_mesh(data)
        bmesh.ops.recalc_face_normals(bm, faces=list(bm.faces))
        bm.normal_update()
        for face in bm.faces:
            face.smooth = True
        limit = math.radians(38 if hard else 65)
        for edge in bm.edges:
            edge.smooth = edge.is_manifold and edge.calc_face_angle(math.pi) < limit
        bm.to_mesh(data)
    finally:
        bm.free()
    data.update()
    obj = link(collection, f"{root.name} · {name}", data)
    obj.parent = root
    obj["exported_triangles"] = len(triangles)
    obj["collapsed_triangles"] = len(triangles) - len(faces)
    return list(table)


# The sheet and detail cameras share a parallel projection. Lay the rows
# out in depth on the same studio floor, without stretching either rider.
EYE = Vector((0, 1, .32)).normalized()
UP = Vector((0, -EYE.z, EYE.y))


def camera(studio, name, target, width, eye=EYE):
    cam = link(studio, name, bpy.data.cameras.new(name))
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = width
    cam.data.sensor_fit = "HORIZONTAL"
    cam.data.display_size = .16
    cam.location = target + eye * 18
    cam.rotation_euler = (-eye).to_track_quat("-Z", "Y").to_euler()
    return cam


def studio_lights(studio):
    floor = bpy.data.meshes.new("Snow")
    floor.from_pydata([(-30,-30,0), (30,-30,0), (30,30,0), (-30,30,0)], [], [(0,1,2,3)])
    floor.materials.append(material("Snow · overcast", .85, (.49, .59, .72)))
    link(studio, "Snow", floor)
    # Scale the banks to illuminate the two rows evenly.
    for name, position, watts, size, tint in [
        ("Sun", (6, 5, 8), 1650, 4, (1, .84, .68)),
        ("Sky", (-6, 3, 6), 1050, 7, (.56, .74, 1)),
        ("Rim", (1, -7, 6), 1350, 5, (.79, .89, 1)),
    ]:
        light = link(studio, name, bpy.data.lights.new(name, "AREA"))
        light.location = position
        light.rotation_euler = (-light.location).to_track_quat("-Z", "Y").to_euler()
        light.data.shape = "DISK"
        light.data.energy = watts
        light.data.size = size
        light.data.color = tint


def build(source, out, samples, width, jump=False):
    if not bpy.app.background:
        raise RuntimeError("Run in a background Blender process with --factory-startup")
    out.mkdir(parents=True, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.name = "Alyeska · chase fitting"
    scene.unit_settings.system = "METRIC"
    scene.world = bpy.data.worlds.new("Winter sky")
    scene.world.color = (.19, .25, .34)
    studio = bpy.data.collections.new("Studio")
    scene.collection.children.link(studio)
    materials = (material("Shell and webbing", .67), material("Equipment", .36))
    poses = []
    plan = [("neutral", "Board · neutral", -28), ("heel", "Board · heel edge", -28),
            ("ski", "Ski · carve", 36), ("wing", "Speed wing · harness", 154)]
    eye, up = EYE, UP
    if jump:
        plan = [("indy", "Indy · left foot", -20), ("indy-right", "Indy · right foot", 20),
                ("compress", "Touchdown · left foot", 18), ("compress-right", "Touchdown · right foot", -18)]
        eye = Vector((0, 1, 1.08)).normalized()
        up = Vector((0, -eye.z, eye.y))
    for stem, name, yaw in plan:
        collection = bpy.data.collections.new(name)
        scene.collection.children.link(collection)
        origin = link(collection, name, None)
        origin.empty_display_size = .045
        sections = read_sections(source / (stem + ".obj"))
        origin.rotation_euler.z = math.radians(yaw)
        if jump:
            # Face the moving pack, even when a tucked rider looks downhill.
            def centre(part):
                vertices = [Vector(p) for tri in sections[part] for p, _ in tri]
                return sum(vertices, Vector((0, 0, 0))) / len(vertices)
            back = centre("Harness") - centre("Shell")
            origin.rotation_euler.z += math.atan2(back.x, back.y)
        rot = Matrix.Rotation(origin.rotation_euler.z, 3, "Z")
        points = [rot @ Vector(p) for part, tris in sections.items()
                  for p in garment(collection, origin, part, tris, materials)]
        low = min(p.z for p in points)
        across = [p.x for p in points]
        vertical = [p.dot(up) - low * up.z for p in points]
        poses.append((origin, low, min(across), max(across), min(vertical), max(vertical)))
        print(f"{stem}: {len(sections)} sections, {len(points)} editable vertices")
    span = max(b - a for _, _, a, b, _, _ in poses) + .15
    top = max(b for *_, b in poses)
    bottom = min(a for *_, a, _ in poses)
    rise = top - bottom + .18
    mid = (bottom + top) / 2
    for i, (origin, low, x0, x1, _, _) in enumerate(poses):
        x = (.5 - i % 2) * span
        y = (i // 2 - .5) * rise / eye.z
        origin.location = (x - (x0 + x1) / 2, y, -low)
        camera(studio, origin.name, Vector((x, y, mid / up.z)), span, eye)
    studio_lights(studio)
    scene.camera = camera(studio, "Four poses", Vector((0, 0, mid / up.z)), 2 * span, eye)
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.seed = 3
    scene.cycles.use_denoising = True
    scene.render.resolution_x = width
    scene.render.resolution_y = 2 * round(width * rise / span / 2)
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    sheet = "alyeska-jump" if jump else "alyeska-chase"
    scene.render.filepath = str(out / (sheet + ".png"))
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene["review"] = "Real game poses. Select each jacket, pack, boot or sleeve independently. The wing canopy is omitted."
    bpy.ops.wm.save_as_mainfile(filepath=str(out / (sheet + ".blend")), compress=True)
    bpy.ops.render.render(write_still=True, scene=scene.name)


if __name__ == "__main__":
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("source", type=Path)
    args.add_argument("output", type=Path)
    args.add_argument("--samples", type=int, default=16)
    args.add_argument("--width", type=int, default=1600)
    args.add_argument("--jump", action="store_true", help="Inspect the grab and compression in both stances")
    opts = args.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])
    if opts.samples < 1 or opts.width < 16:
        args.error("Use a positive sample count and a width of at least 16 pixels")
    build(opts.source.resolve(), opts.output.resolve(), opts.samples, opts.width, opts.jump)
