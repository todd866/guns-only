"""blender -b --factory-startup --python tools/art/ember_models.py
Bake original Camp Ember props as indexed triangles for the existing vertex-colour batch.
One unit per axis, centre origin. Blender Z is up. The authoring helpers take game XYZ.
"""
import json
import math
from pathlib import Path

import bpy

bpy.ops.wm.read_factory_settings(use_empty=True)
models = {}
palette = {"canvas": None, "shade": [.055, .075, .071], "lip": [.53, .43, .26],
           "glass": [.085, .18, .21], "orange": [.98, .15, .018], "linen": [.96, .87, .68]}
materials = []
for key, rgb in palette.items():
    material = bpy.data.materials.new(key)
    material.diffuse_color = (*(rgb or [.32, .36, .2]), 1)
    materials.append(material)


def bake(name, surfaces):
    verts, faces, slots = [], [], []
    for key, points in surfaces:
        face = []
        for x, y, z in points:
            co = (x, -z, y)
            if co not in verts:
                verts.append(co)
            face.append(verts.index(co))
        faces.append(face)
        slots.append(list(palette).index(key))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], faces)
    assert not mesh.validate()
    for material in materials:
        mesh.materials.append(material)
    for poly, slot in zip(mesh.polygons, slots):
        poly.material_index = slot
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.location.x = len(models) * 1.3
    mesh.calc_loop_triangles()
    models[name] = {
        "points": [[round(x, 5), round(z, 5), round(-y, 5)] for x, y, z in (v.co for v in mesh.vertices)],
        "faces": [[t.material_index, *t.vertices] for t in mesh.loop_triangles],
    }


def shelter(name, shoulder, opening):
    # Recessed end walls, shaded entrances, projecting eaves and a raised ridge.
    arch = [(-.46, -.5), (.46, -.5), (.46, shoulder), (0, .5), (-.46, shoulder)]
    surfaces = []
    for side in [1, -1]:
        def panel(key, outline, depth):
            surfaces.append((key, [(x, y, side * depth) for x, y in outline[::side]]))
        panel("canvas", arch, .45)
        panel("shade", [(-opening, -.5), (opening, -.5), (opening, shoulder - .04),
                        (-opening, shoulder - .04)], .454)
        if name == "hangar":
            for x in [-.39, .39]:
                panel("glass", [(x-.04, .01), (x+.04, .01), (x+.04, .12), (x-.04, .12)], .455)
            panel("lip", [(-.45, shoulder), (.45, shoulder), (.35, shoulder+.055), (-.35, shoulder+.055)], .456)
    for i in range(1, 5):
        x, y = arch[i]
        u, v = arch[(i+1) % 5]
        roof = i in (2, 3)
        depth = .5 if roof else .45
        if roof:
            x, u = x * .5/.46, u * .5/.46
        surfaces.append(("lip" if roof and name == "hangar" else "canvas",
                         [(x,y,depth), (x,y,-depth), (u,v,-depth), (u,v,depth)]))
    bake(name, surfaces)


shelter("hangar", .2, .31)
shelter("shelter", -.06, .13)
# Bright alternating cloth bands with a tapered, sagging mouth. Open at each end.
rings = []
for i in range(6):
    t = i / 5
    rings.append([(t-.5, .07-.32*t*t + (.43-.18*t)*math.sin(a*math.pi/4),
                   (.5-.25*t)*math.cos(a*math.pi/4)) for a in range(8)])
bake("sock", [("orange" if i % 2 == 0 else "linen",
               [rings[i][j], rings[i+1][j], rings[i+1][(j+1)%8], rings[i][(j+1)%8]])
              for i in range(5) for j in range(8)])
out = Path(__file__).resolve().parents[2] / "web/wwwroot/render/cobra/ember_models.js"
with out.open("w") as stream:
    stream.write("// Generated in Blender by tools/art/ember_models.py. Null uses the site canvas colour.\n")
    for name, value in [("palette", list(palette.values())), *models.items()]:
        stream.write(f"export const {name} = {json.dumps(value, separators=(',', ':'))};\n")
