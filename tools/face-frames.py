"""Render unmirrored test frames for the two camera adapters without recording a person.

Run in background Blender with an output folder after --. Put the canonical
MediaPipe face mesh there as canonical.obj. See docs/game/hud-optics.md.
"""
from hashlib import sha256
from math import radians
from pathlib import Path
import sys

import bpy
from mathutils import Vector


def material(name, colour, roughness=0.58):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    p = m.node_tree.nodes.get('Principled BSDF')
    p.inputs['Base Color'].default_value = (*colour, 1)
    p.inputs['Roughness'].default_value = roughness
    return m


def oval(surface, at, radius):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=24, ring_count=14, location=at)
    obj = bpy.context.object
    obj.parent = head
    obj.scale = radius
    obj.data.materials.append(surface)
    for p in obj.data.polygons:
        p.use_smooth = True


def trace(surface, points, width):
    line = bpy.data.curves.new('Curve', 'CURVE')
    line.dimensions = '3D'
    line.bevel_depth = width
    line.bevel_resolution = 2
    spline = line.splines.new('BEZIER')
    spline.bezier_points.add(len(points)-1)
    for p, co in zip(spline.bezier_points, points):
        p.co = co
        p.handle_left_type = p.handle_right_type = 'AUTO'
    obj = bpy.data.objects.new('Mark', line)
    scene.collection.objects.link(obj)
    obj.parent = head
    obj.data.materials.append(surface)


root = Path(sys.argv[sys.argv.index('--')+1]).resolve()
source = (root / 'canonical.obj').read_bytes()
if sha256(source).hexdigest() != '8bac80443397e113f41a8b565ea72c59390bc031d9defab289dba7bc0c54e618':
    raise ValueError('Expected the MediaPipe canonical face mesh with the original landmark numbering')

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene
scene.render.engine = 'CYCLES'
scene.cycles.samples = 6
scene.cycles.use_denoising = True
scene.render.resolution_x, scene.render.resolution_y = 640, 480
scene.render.resolution_percentage = 100
scene.world = bpy.data.worlds.new('Neutral')
scene.world.use_nodes = True
scene.world.node_tree.nodes.get('Background').inputs[0].default_value = (.27, .34, .37, 1)
scene.view_settings.look = 'AgX - Medium High Contrast'
head = bpy.data.objects.new('Pose', None)
scene.collection.objects.link(head)
skin = material('skin', (.55, .254, .14))
hair = material('brow', (.041, .022, .015))
lip = material('lip', (.40, .089, .051))
dark = material('mouth', (.05, .011, .006))
iris = material('iris', (.045, .024, .012), .2)
pupil = material('pupil', (.004, .004, .005), .25)
white = material('eye', (.70, .67, .6), .3)

# Keep the reference vertex order for the eyelid landmarks.
obj = source.decode().splitlines()
verts = [tuple(map(float, line.split()[1:])) for line in obj if line.startswith('v ')]
faces = [tuple(int(n.split('/')[0])-1 for n in line.split()[1:]) for line in obj if line.startswith('f ')]
mesh = bpy.data.meshes.new('Surface')
mesh.from_pydata(verts, [], faces)
face = bpy.data.objects.new('Face', mesh)
face.parent = head
scene.collection.objects.link(face)
for colour in (skin, lip, dark):
    mesh.materials.append(colour)
for p in mesh.polygons:
    p.use_smooth = True
    x, y, z = p.center
    if (x/2.52)**2 + ((y+4.35)/1.1)**2 < 1.02:
        p.material_index = 1
    if .54 < abs(x) < 1.3 and -1.9 < y < -1.54 and z > 5:
        p.material_index = 2
smooth = face.modifiers.new('Smooth', 'SUBSURF')
smooth.levels = smooth.render_levels = 2
oval(skin, (0, 1, -3.6), (7.5, 10.1, 5.9))
oval(hair, (0, 4.5, -3.4), (7.81, 6.63, 6.3))
oval(skin, (0, -9, -2.8), (4.35, 6.8, 4.5))
oval(material('shirt', (.022, .035, .063)), (0, -17, -4), (17, 5, 6))
oval(dark, (0, -4.21, 4.58), (2.25, .38, .38))
for side in [-1, 1]:
    oval(skin, (side*7.43, -.5, -2.6), (1, 2.6, 1.3))
    oval(white, (side*3.13, 2.63, 3.05), (1.39, .72, .83))
    oval(iris, (side*3.13, 2.63, 3.77), (.51, .50, .17))
    oval(pupil, (side*3.13, 2.63, 3.90), (.24, .24, .07))
    brow = [(1.39, 4.46, 5.32), (2.77, 4.72, 5.07), (4.04, 4.72, 4.39), (5.3, 4.1, 3.25)]
    trace(hair, [(side*x, y, z) for x, y, z in brow], .24)
    lid = [verts[i] for i in (33, 160, 159, 158, 133)]
    trace(hair, [(side*x, y, z+.065) for x, y, z in lid], .058)

for pos, power in [((-21, 32, 36), 41000), ((35, 14, 10), 13000)]:
    lamp = bpy.data.lights.new('Window', 'AREA')
    lamp.energy, lamp.size = power, 24
    light = bpy.data.objects.new('Window', lamp)
    light.location = pos
    light.rotation_euler = (-Vector(pos)).to_track_quat('-Z', 'Y').to_euler()
    scene.collection.objects.link(light)

cam = bpy.data.cameras.new('Camera')
camera = bpy.data.objects.new('Camera', cam)
scene.collection.objects.link(camera)
camera.location = (0, 0, 52)
cam.lens = 31
scene.camera = camera
# With the camera on +Z a turn to the pilot's right points toward image left.
for name, yaw, pitch in [('ahead', 0, 0), ('right', 20, 0), ('left', -20, 0), ('up', 0, 18), ('down', 0, -18)]:
    head.rotation_euler = (-radians(pitch), -radians(yaw), 0)
    scene.render.filepath = str(root / (name+'.png'))
    bpy.ops.render.render(write_still=True)
