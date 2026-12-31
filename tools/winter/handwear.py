"""Build a close-up winter handwear reference for the Alyeska rider.

Run from the repository root with Blender, for example

    blender --background --factory-startup --python tools/winter/handwear.py -- OUT

The output directory receives an editable alyeska-handwear.blend and a
rendered alyeska-handwear.png. The two studies share a wrist datum, finger
lengths and grip axis with the in-game model.
"""

from __future__ import annotations

import argparse
import math
import sys
from pathlib import Path

import bpy
from mathutils import Vector


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("directory", type=Path)
OUT = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []).directory.resolve()
OUT.mkdir(parents=True, exist_ok=True)


def material(name, colour, roughness=0.5, metallic=0.0, sheen=0.0, noise=0.0):
    mat = bpy.data.materials.new(name)
    mat.diffuse_color = (*colour, 1.0)
    if bpy.app.version < (5, 0, 0):
        mat.use_nodes = True
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    nodes.clear()
    out = nodes.new("ShaderNodeOutputMaterial")
    shader = nodes.new("ShaderNodeBsdfPrincipled")
    shader.inputs["Base Color"].default_value = (*colour, 1.0)
    shader.inputs["Roughness"].default_value = roughness
    shader.inputs["Metallic"].default_value = metallic
    if "Sheen Weight" in shader.inputs:
        shader.inputs["Sheen Weight"].default_value = sheen
    if "Coat Weight" in shader.inputs:
        shader.inputs["Coat Weight"].default_value = 0 if metallic < 0.1 else 0.32
    links.new(shader.outputs["BSDF"], out.inputs["Surface"])
    if noise:
        tex = nodes.new("ShaderNodeTexNoise")
        # Use object space in metres so leather grain is the same scale on
        # a narrow fingertip as on the broad palm.
        coord = nodes.new("ShaderNodeTexCoord")
        links.new(coord.outputs["Object"], tex.inputs["Vector"])
        tex.inputs["Scale"].default_value = 11 * noise
        tex.inputs["Detail"].default_value = 3.0
        bump = nodes.new("ShaderNodeBump")
        bump.inputs["Strength"].default_value = 0.38
        bump.inputs["Distance"].default_value = 0.0006
        tint = nodes.new("ShaderNodeValToRGB")
        for endpoint, strength in zip(tint.color_ramp.elements, (.46, 1.5)):
            endpoint.color = (*(c * strength for c in colour), 1)
        links.new(tex.outputs["Fac"], tint.inputs["Fac"])
        links.new(tint.outputs["Color"], shader.inputs["Base Color"])
        links.new(tex.outputs["Fac"], bump.inputs["Height"])
        links.new(bump.outputs["Normal"], shader.inputs["Normal"])
    return mat


SHELL = material("Technical shell · cobalt weave", (0.015, 0.083, 0.36), 0.60, 0.0, 0.12, 45)
SHELL_DARK = material("Shell shadow panels", (0.012, 0.022, 0.052), 0.47, 0.0, 0.15, 44)
GRAPHITE = material("Graphite glove shell", (0.022, 0.028, 0.037), 0.63, 0.0, 0.11, 56)
LEATHER = material("Warm leather palm", (0.20, 0.085, 0.032), 0.60, 0.0, 0.05, 30)
SUEDE = material("Brushed suede grip", (0.12, 0.045, 0.022), 0.76, 0.0, 0.01, 55)
YELLOW = material("Resort yellow trim", (0.86, 0.43, 0.018), 0.38, 0.05, 0.14, 20)
STITCH = material("Pale stitch thread", (0.24, 0.28, 0.31), 0.66, 0.05, 0.1, 12)
RUBBER = material("Cuff rubber", (0.012, 0.016, 0.018), 0.7, 0.0, 0.0, 25)
POLE = material("Anodised pole", (0.18, 0.21, 0.23), 0.26, 0.72, 0.08, 8)
POLE_GRIP = material("Pole grip rubber", (0.015, 0.021, 0.022), 0.71, 0.0, 0.0, 35)
BACKDROP = material("Studio slate", (0.018, 0.027, 0.038), 0.8)


def loft(parent, name, profile, materials, panel, across=(1, 0, 0), gather=0):
    """Loft smooth, editable rings in millimetres. The local +Y axis is forward."""
    centres = [Vector(row[:3]) for row in profile]
    points, faces, slots = [], [], []
    sides = 32
    for i, (centre, (_, _, _, width, depth)) in enumerate(zip(centres, profile)):
        axis = (centres[min(i + 1, len(profile) - 1)] - centres[max(0, i - 1)]).normalized()
        up = Vector(across).cross(axis).normalized()
        right = axis.cross(up)
        for j in range(sides):
            a = math.tau * j / sides
            offset = right * (width * math.cos(a)) + up * (depth * math.sin(a))
            # Break symmetry along the bias of the compressed fabric.
            ripple = gather * math.sin(a * 3 + 1.76 * i) * math.sin(math.pi * i / (len(profile) - 1))
            points.append((centre + offset * (1 + ripple * .045) + axis * (ripple * 5)) * .001)
            if i:
                lo, hi = (i - 1) * sides, i * sides
                k = (j + 1) % sides
                faces.append((lo + j, hi + j, hi + k, lo + k))
                slots.append(panel(i, j))
    end = (len(profile) - 1) * sides
    faces.extend([tuple(range(sides)), tuple(reversed(range(end, end + sides)))])
    slots.extend([0, 0])
    data = bpy.data.meshes.new(name)
    data.from_pydata(points, [], faces)
    for mat in materials:
        data.materials.append(mat)
    for face, slot in zip(data.polygons, slots):
        face.material_index = slot
        face.use_smooth = True
    data.update()
    obj = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(obj)
    obj.parent = parent
    smooth = obj.modifiers.new("Panel roundover", "SUBSURF")
    smooth.levels = 1
    smooth.render_levels = 2
    return obj


def bands(parent, name, sections, materials):
    # Two support rings at each change of material keep the seam sharp.
    return loft(parent, name, [(0, y, 0, r, r) for y, r, _ in sections], materials,
                lambda i, j: sections[i][2])


def thread(parent, y, radius):
    data = bpy.data.curves.new("Lock stitch", "CURVE")
    data.dimensions = "3D"
    data.bevel_depth = .00038
    data.bevel_resolution = 2
    data.materials.append(STITCH)
    for i in range(66):
        dash = data.splines.new("POLY")
        dash.points.add(3)
        for p, t, height in zip(dash.points, (0, .12, .54, .66), (-1.8, 0, 0, -1.8)):
            a = math.tau * (i + t) / 66
            r = (radius + height) / 1000
            p.co = (r * math.cos(a), y / 1000, r * math.sin(a), 1)
    obj = bpy.data.objects.new("Webbing • thread", data)
    bpy.context.collection.objects.link(obj)
    obj.parent = parent


def shell(parent):
    sections = [(-340, 65), (-302, 64), (-286, 66), (-267, 60), (-253, 67),
                (-231, 66), (-204, 60), (-182, 58), (-155, 58), (-143, 55),
                (-132, 50), (-121, 57), (-106, 54), (-99, 45)]
    loft(parent, "Shell • elbow compression",
         [(0, y, max(0, -260 - y) * .43, r, r * 1.035) for y, r in sections],
         [SHELL, SHELL_DARK], lambda i, j: int(j < 4 or j > 12), gather=1.5)
    bands(parent, "Gauntlet • bound hem", [
        (-127, 44, 0), (-119, 62, 0), (-118, 64, 0), (-115, 64, 1), (-113, 64, 1),
        (-109, 63, 0), (-87, 59, 2), (-77, 57, 2), (-73, 56, 0), (-46, 51, 2),
        (-30, 50, 0), (-25, 45, 0)], [RUBBER, YELLOW, GRAPHITE])
    bands(parent, "Webbing • double stitched", [
        (-84, 56, 0), (-83, 59, 0), (-81, 60, 0), (-80, 60, 1), (-79, 60, 0),
        (-59, 56, 0), (-58, 56, 1), (-57, 56, 0), (-54, 55, 0), (-53, 49, 0)], [SHELL_DARK, RUBBER])
    thread(parent, -79, 59.9)
    thread(parent, -59, 56.5)
    bands(parent, "Wrist • cinch", [
        (-44, 36, 0), (-35, 56, 0), (-33, 56, 0), (-29, 55, 1), (-17, 48, 1),
        (-13, 46, 0), (-6, 41, 0), (0, 37, 0)], [RUBBER, GRAPHITE])


def finger(parent, name, centres, radius, thumb=False):
    # Add crown and crease support loops on either side of each joint.
    profile = []
    for i, (a, b) in enumerate(zip(centres, centres[1:])):
        for t, scale in [(0, .94), (.24, 1.05), (.81, 1)]:
            r = radius * scale * (1 - i * .049)
            if thumb:
                r *= (1.36, 1.2, 1, .92)[i]
            if i == 3 and t > .5:
                r *= .71
            profile.append((*a.lerp(b, t), r, r * 1.12))
    profile.append((*centres[-1], 1, 1))

    def cut(i, j):
        if j >= 16 or thumb:
            return 1 if i < 8 else 2
        if j in (2, 13):
            return 3
        return 4 if i in (4, 7) else 0
    loft(parent, name, profile, [GRAPHITE, LEATHER, SUEDE, STITCH, RUBBER], cut)


def glove(parent, grip):
    # The pole axis is 50 mm ahead of the wrist. Move the metacarpals
    # clear of the grip and fold the fingers around it.
    f = int(grip)
    palm = [(-12, 0, 43, 36), (6, f * 8, 44, 33), (38 - 10*f, 3 + 18*f, 48, 29),
            (64 - 20*f, 5 + 21*f, 47, 21), (73 - 20*f, 5 + 21*f, 46, 18)]
    loft(parent, "Palm • leather gusset", [(0, y, z, w, d) for y, z, w, d in palm],
         [GRAPHITE, LEATHER, SUEDE], lambda i, j: 0 if 2 <= j < 14 else (2 if i == 1 else 1))
    for i, (x, length, radius) in enumerate([(-31, .96, 11.3), (-10, 1.03, 11.5), (11, .97, 11), (31, .81, 9.8)]):
        order = i / 3
        fan = (2 * order - 1) * (.0 if grip else .17)
        root = Vector((x, 62 - 18*f, 5 + 22*f))
        centres = [root]
        for span, loose, closed in [(28, .02, .16), (25, .20, 1.22), (19, .41, 2.1), (10, .62, 2.62)]:
            bend = closed if grip else loose + .08 * order
            scale = length + (1 - length) * .65 * f
            along = Vector((math.sin(fan)*math.cos(bend), math.cos(fan)*math.cos(bend), -math.sin(bend)))
            centres.append(centres[-1] + along * span * scale)
        finger(parent, ("Index", "Middle", "Ring", "Little")[i], centres, radius)
        # Lay each pad on the ellipse of the back of the hand. The outer
        # knuckles sit lower than the middle pair as the palm rounds off.
        pad = []
        for across, y, centre, depth, w, d in [
            (.72, 14, 1 + 10*f, 32, 5, 2), (.85, 25, 2 + 16*f, 31, 10, 5),
            (1, 49 - 15*f, 4 + 20*f, 26, 10, 6), (1, 64 - 20*f, 5 + 21*f, 21, 9, 3)
        ]:
            px = x * across
            crown = centre + depth * math.sqrt(1 - (px / 47)**2)
            pad.append((px, y, crown - 1, w, d))
        loft(parent, "Quilted pad", pad, [GRAPHITE, SHELL_DARK], lambda k, j: int(j < 3 or j >= 13))
    thumb = [(-25, 7, 9), (-42, 24, -9), (-38, 40, -25), (-22, 53, -34), (-12, 57, -34)] if grip else [
        (-27, 15, 2), (-45, 37, -4), (-58, 59, -11), (-63, 75, -14), (-63, 85, -18)]
    finger(parent, "Thumb • saddle", list(map(Vector, thumb)), 14.5, True)
    if grip:
        handle = [(-77, 12), (-75, 21), (-69, 22), (-62, 16), (-55, 14), (-47, 15),
                  (43, 14), (55, 19), (60, 20), (65, 15), (70, 8), (260, 7)]
        loft(parent, "Pole • rubber grip and shaft", [(-x, 50, 0, r, r) for x, r in handle],
             [POLE_GRIP, YELLOW, POLE], lambda i, j: 2 if i >= 11 else int(i == 2), across=(0, 1, 0))


def studio(scene):
    bpy.ops.mesh.primitive_plane_add(size=3, location=(0, 0, -.087))
    bpy.context.object.name = "Studio • slate"
    bpy.context.object.data.materials.append(BACKDROP)
    focus = Vector((-.056, 0, 0))
    bpy.ops.object.camera_add(location=(-.025, -.19, .95))
    cam = bpy.context.object
    cam.name = "Handwear • review"
    cam.data.type = "ORTHO"
    cam.data.ortho_scale = .48
    cam.data.clip_start = .005
    cam.rotation_euler = (focus - cam.location).to_track_quat("-Z", "Y").to_euler()
    scene.camera = cam
    for name, position, watts, diameter, colour in [
        ("Softbox", (.21, .26, .41), 6, .32, (1, .82, .66)),
        ("Snow", (-.12, -.42, .31), 4, .36, (.56, .74, 1)),
        ("Rim", (-.17, .23, .16), 1, .23, (.60, .78, 1)),
    ]:
        bpy.ops.object.light_add(type="AREA", location=position)
        lamp = bpy.context.object
        lamp.name = name
        lamp.data.energy = watts
        lamp.data.shape = "DISK"
        lamp.data.size = diameter
        lamp.data.color = colour
        lamp.rotation_euler = (focus - lamp.location).to_track_quat("-Z", "Y").to_euler()


def build():
    # Keep the study self-contained and use the background scene throughout.
    scene = bpy.context.scene
    scene.name = "Alyeska • board and pole"
    for obj in scene.objects:
        obj.hide_render = True
        obj.hide_viewport = True
    scene.world = bpy.data.worlds.new("Slate")
    scene.unit_settings.system = "METRIC"
    for grip in (False, True):
        arm = bpy.data.objects.new("Pole grip" if grip else "Open hand", None)
        scene.collection.objects.link(arm)
        arm.empty_display_size = .015
        arm.location = (-.005, -.088, -.005) if grip else (-.003, .085, -.005)
        arm.rotation_euler = (0, math.radians(163 if grip else -14), -math.pi / 2)
        shell(arm)
        glove(arm, grip)
    studio(scene)
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 20
    scene.cycles.use_denoising = True
    scene.render.resolution_x = 1200
    scene.render.resolution_y = 920
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = "PNG"
    scene.render.filepath = str(OUT / "alyeska-handwear.png")
    scene.render.film_transparent = False
    scene.world.color = (0.008, 0.012, 0.019)
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.render.image_settings.color_mode = "RGBA"
    scene["design_notes"] = "Open balance glove and gripping pole glove. Wrist anchors follow winter athlete glove.rs."
    scene["material_notes"] = "Graphite shell, warm leather palm, suede tips, cobalt technical fabric and yellow trim."
    bpy.ops.wm.save_as_mainfile(filepath=str(OUT / "alyeska-handwear.blend"))
    bpy.ops.render.render(write_still=True, scene=scene.name)


if __name__ == "__main__":
    build()
