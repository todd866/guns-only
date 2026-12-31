"""Blender background review of real game seats. See docs/game/vehicle-art.md."""
import json
import math
import sys
from pathlib import Path

import bpy
from mathutils import Matrix, Vector
from mathutils.bvhtree import BVHTree


def camera(scene, eye, forward, angle, near):
    lens = bpy.data.cameras.new("Driver lens")
    lens.sensor_fit = 'VERTICAL'
    lens.lens = lens.sensor_height / (2 * math.tan(angle / 2))
    lens.clip_start = near
    obj = bpy.data.objects.new("At the controls", lens)
    scene.collection.objects.link(obj)
    obj.location = eye
    obj.rotation_euler = Vector(forward).to_track_quat('-Z', 'Y').to_euler()
    scene.camera = obj
    scene.unit_settings.system = 'METRIC'
    scene.render.resolution_x, scene.render.resolution_y = 1920, 1080
    scene.render.resolution_percentage = 100
    scene.render.engine = 'BLENDER_WORKBENCH'
    scene.display.shading.color_type = 'VERTEX'
    scene.display.shading.show_cavity = True


def car(scene, src):
    with src.open() as f:
        eye, forward, angle, near, chassis = json.loads(next(f))
        camera(scene, eye, forward, angle, near)
        count = 0
        for line in f:
            name, pivot, points, colors, indices = json.loads(line)
            # Rust's right/up/forward to Blender's right/forward/up reflects winding.
            faces = [(i, k, j) for i, j, k in zip(*[iter(indices)] * 3, strict=True)]
            mesh = bpy.data.meshes.new(name)
            obj = bpy.data.objects.new(name, mesh)
            scene.collection.objects.link(obj)
            obj.location = pivot
            mesh.from_pydata([Vector(p) - Vector(pivot) for p in points], [], faces)
            mesh.update()
            attr = mesh.color_attributes.new(name="Paint", type='FLOAT_COLOR', domain='POINT')
            attr.data.foreach_set("color", [v for c in colors for v in (*c, 1.0)])
            count += len(faces)
            tree = BVHTree.FromPolygons(points, faces, all_triangles=True)
            for x in [-0.06, 0, 0.06]:
                for slope in [0.0, -eye[2] / 25]:
                    if tree.ray_cast(Vector(eye), Vector((x, 1, slope)), 25)[0] is not None:
                        raise ValueError(f"{src.stem}: {name} blocks the road at {x}, {slope}")
        for label, value in zip(("front axle", "rear axle", "track", "tire radius"), chassis, strict=True):
            scene[label] = value
        print(f"{src.stem}  {count} triangles, clear ahead", flush=True)
        return eye, forward, angle, near, chassis


def cockpit(scene, src, down):
    # Cockpit GLBs are relative to loc_eye and authored nose along +Z.
    # glTF import maps +Z to -Y. Reflect the full hierarchy once.
    bpy.context.window.scene = scene
    bpy.ops.import_scene.gltf(filepath=str(src))
    root = bpy.data.objects.new("Game axes", None)
    scene.collection.objects.link(root)
    for obj in list(scene.objects):
        if obj != root and obj.parent is None:
            obj.parent = root
    root.matrix_world = Matrix.Diagonal((1, -1, 1, 1))
    camera(scene, (0, 0, 0), (0, 1, -math.tan(math.radians(down))), math.radians(64 if down else 60), 0.02)


def main():
    folder, dest = map(Path, sys.argv[sys.argv.index("--") + 1:])
    if dest.exists():
        raise FileExistsError(dest)
    if not bpy.app.background:
        raise RuntimeError("Run in a fresh background Blender")
    bpy.ops.wm.read_factory_settings(use_empty=True)
    for name in ("truck", "tourer", "rally", "tug", "coupe", "buggy"):
        rigs = []
        for tier in ("tv", "mac"):
            tag = f"{name}-{tier}"
            scene = bpy.context.scene if tag == "truck-tv" else bpy.data.scenes.new(tag)
            scene.name = tag
            rigs.append(car(scene, folder / (tag + ".jsonl")))
        if rigs[0] != rigs[1]:
            raise ValueError(f"{name}: physical rig differs between tiers")
    assets = Path(__file__).resolve().parents[2] / "core/assets/models"
    for name, file, down in [("F22", "cockpit.glb", 0), ("Swift", "swift_cockpit.glb", 7)]:
        cockpit(bpy.data.scenes.new(name), assets / file, down)
    bpy.context.window.scene = bpy.data.scenes["truck-mac"]
    bpy.ops.wm.save_as_mainfile(filepath=str(dest.resolve()), compress=True)


main()
