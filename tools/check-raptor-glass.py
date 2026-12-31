"""Trace the projected strokes through the cockpit mesh in a packed flight scene.

blender -b flight.blend -t 1 -noaudio --python-exit-code 1 -P tools/check-raptor-glass.py
"""
from math import atan, degrees, ceil, cos, sin, tan, tau

import bpy
from mathutils import Vector
from mathutils.bvhtree import BVHTree


def surface(name):
    # Use the triangles shared with the game, before the Blender bevel.
    obj = bpy.data.objects['Pilot / '+name]
    points = [obj.matrix_world @ v.co for v in obj.data.vertices]
    return BVHTree.FromPolygons(points, [p.vertices[:] for p in obj.data.polygons])


def check(view, pane, frame):
    bpy.context.window.scene = view
    bpy.context.view_layer.update()
    camera = view.camera
    eye = camera.matrix_world.translation
    axes = camera.matrix_world.to_3x3()
    # Screen-space stroke coverage. Sample the centre and eight directions
    # on the rim of the pen, including the round caps on decimal points.
    pen = [Vector()] + [axes @ Vector((cos(i*tau/8), sin(i*tau/8), 0)) for i in range(8)]
    slope = 2*tan(camera.data.angle_y/2)/view.render.resolution_y
    count = rays = 0
    for obj in view.objects:
        if not obj.name.startswith('HUD / '):
            continue
        for line in obj.data.splines:
            a,b = [obj.matrix_world @ p.co.xyz - eye for p in line.points]
            radius = obj.data.bevel_depth * line.points[0].radius
            pixel = slope * min(a.dot(-axes.col[2]), b.dot(-axes.col[2]))
            steps = max(1, ceil((b-a).length/pixel))
            for j in range(steps+1):
                centre = a.lerp(b, j/steps)
                for offset in pen:
                    ray = (centre + offset*radius).normalized()
                    if pane.ray_cast(eye,ray)[0] is None or frame.ray_cast(eye,ray)[0] is not None:
                        raise ValueError(f'{view.name}, stroke {count}, sample {j}/{steps} outside clear glass at {ray}')
                    rays += 1
            count += 1
    if not count:
        raise ValueError(f'{view.name} has no projected strokes')
    print(f'{view.name}   {count} strokes   {rays} clear rays')
    return rays


glass, mount = surface('hud_glass'), surface('hud_frame')
views = [v for v in bpy.data.scenes if v.camera and v.camera.name.startswith('Eye / ')]
if not views:
    raise ValueError('Export the pilot views with the projector folder first')
total = sum(check(v,glass,mount) for v in views)
print(f'Checked {total} rays through the combiner in {len(views)} pilot views')

def indices(view):
    """Recover the two pointer tips without using any projector constants."""
    bpy.context.window.scene = view
    bpy.context.view_layer.update()
    eye = view.camera.matrix_world.translation
    tips = []
    for obj in view.objects:
        if not obj.name.startswith('HUD / '):
            continue
        edges = []
        for line in obj.data.splines:
            # Blender looks along -Y with +Z up. Use slopes in the aircraft
            # axes, so the result is independent of the pilot camera.
            a,b = [obj.matrix_world @ p.co.xyz - eye for p in line.points]
            edges.append((a/-a.y,b/-b.y))
        for i in range(len(edges)-4):
            pentagon = edges[i:i+5]
            if any((edge[1]-pentagon[(j+1)%5][0]).length>1e-5 for j,edge in enumerate(pentagon)):
                continue
            tip,corner = pentagon[0]
            if abs(tip.x)>0.075 and abs(corner.x)-abs(tip.x)>0.006 and corner.z-tip.z>0.01:
                tips.append((degrees(atan(-tip.x)),degrees(atan(tip.z))))
    if len(tips)!=2 or tips[0][0]*tips[1][0]>=0:
        raise ValueError(f'{view.name} expected both inward pointers, found {tips}')
    return sorted(tips)


# The downward panel check deliberately sees only a strip of the glass.
forward = [v for v in views if not v.name.endswith('Instrument check')]
if len(forward)>1:
    measurements = [indices(v) for v in forward]
    for side,label in enumerate(('Airspeed','Altitude')):
        x,y = zip(*(pair[side] for pair in measurements))
        spread = max(max(x)-min(x),max(y)-min(y))
        print(f'{label} index across {len(forward)} views   largest angular spread {spread:.6f} degrees')
        if spread>0.001:
            raise ValueError(f'{label} index moved relative to the aircraft')
