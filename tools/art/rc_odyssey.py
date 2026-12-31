"""Bake the shipped RC Odyssey buggy into the native packed vehicle format."""
import json
import struct
from pathlib import Path

root = Path(__file__).resolve().parents[2]
out = root / 'core/crates/guns-models/src/living'
data = (root / 'web/wwwroot/rc/assets/buggy.glb').read_bytes()
end = 20 + struct.unpack_from('<I', data, 12)[0]
scene = json.loads(data[20:end])
nodes = {node['name']: node for node in scene['nodes']}


def read(i):
    a = scene['accessors'][i]
    view = scene['bufferViews'][a['bufferView']]
    start = end + 8 + view.get('byteOffset', 0) + a.get('byteOffset', 0)
    fmt = struct.Struct({5126: '<3f', 5123: '<H', 5125: '<I'}[a['componentType']])
    return [fmt.unpack_from(data, start + k * view.get('byteStride', fmt.size)) for k in range(a['count'])]


def bake(name, file, wheel):
    vertices, indices = bytearray(), []
    palette = bytearray()
    for mat in scene['materials']:
        # Stuff in living/shape.rs. Shell colour comes from the player.
        stuff = dict(alloy=11, copper=11, graphite=1, ivory=9, shell=10, glass=2, rubber=1)[mat['name']]
        rgb = mat['pbrMetallicRoughness']['baseColorFactor'][:3]
        own = mat['name'] == 'shell'
        palette.extend([255 if own else round(255 * c ** .5) for c in rgb] + [stuff, 255 if own else 0])
    for child in nodes[name]['children']:
        n = scene['nodes'][child]
        assert 'scale' not in n and 'matrix' not in n
        if 'rotation' in n:
            assert [round(x, 3) for x in n['rotation']] == [0, 0, -.707, .707]
        def rotate(v):
            x, y, z = v
            return (y, -x, z) if 'rotation' in n else v
        for prim in scene['meshes'][n['mesh']]['primitives']:
            base = len(vertices) // 10
            for (k,) in read(prim['indices']):
                indices.append(k + base)
            a = prim['attributes']
            for pos, normal in zip(read(a['POSITION']), read(a['NORMAL']), strict=True):
                x, y, z = [v+t for v, t in zip(rotate(pos), n.get('translation', [0]*3))]
                # The original faces -Z. Turn it about Y to preserve winding.
                # Tyres use unit radius, the body uses the stylised 0.84 m envelope.
                point = (-x/.156, y/.156, -z/.156) if wheel else (-x*.79, .18+y*.78, -z*.96)
                u, v, w = rotate(normal)
                vertices.extend(struct.pack('<3h3bB', *(round(c*2000) for c in point),
                                            *(round(c*127) for c in (-u, v, -w)), prim['material']))
    header = struct.pack('<HH', len(palette)//5, len(vertices)//10)
    (out / file).write_bytes(header + palette + vertices + struct.pack(f'<{len(indices)}H', *indices))


bake('Body', 'odyssey.mesh', False)
bake('Wheel_FL', 'odyssey-wheel.mesh', True)

# Run with blender -b --factory-startup -P tools/art/rc_odyssey.py for both tiers.
# Weld the split normals before decimation so the bevels can collapse cleanly.
if __name__ == '__main__':
    import bpy
    import bmesh
    for part in ['odyssey', 'odyssey-wheel']:
        raw = (out / (part + '.mesh')).read_bytes()
        inks, count = struct.unpack_from('<HH', raw)
        start = 4 + inks * 5
        vertices = list(struct.iter_unpack('<3h3bB', raw[start:start + count*10]))
        triangles = list(struct.iter_unpack('<3H', raw[start + count*10:]))
        mesh = bpy.data.meshes.new(part)
        mesh.from_pydata([v[:3] for v in vertices], [], triangles)
        for i in range(inks):
            mesh.materials.append(bpy.data.materials.new(str(i)))
        for face in mesh.polygons:
            face.material_index = vertices[face.vertices[0]][6]
        bm = bmesh.new()
        bm.from_mesh(mesh)
        bmesh.ops.remove_doubles(bm, verts=list(bm.verts), dist=1.0)
        bm.to_mesh(mesh)
        bm.free()
        obj = bpy.data.objects.new(part, mesh)
        bpy.context.collection.objects.link(obj)
        dec = obj.modifiers.new('Distant outline', 'DECIMATE')
        dec.ratio = min(1., 635 / len(mesh.polygons))
        graph = bpy.context.evaluated_depsgraph_get()
        low = obj.evaluated_get(graph).data
        low.calc_loop_triangles()
        packed, order = {}, []
        for tri in low.loop_triangles:
            normal = [round(c*127) for c in tri.normal]
            for i in tri.vertices:
                xyz = [round(v) for v in low.vertices[i].co]
                item = struct.pack('<3h3bB', *xyz, *normal, tri.material_index)
                order.append(packed.setdefault(item, len(packed)))
        assert 0 < len(order) <= 700 * 3
        header = struct.pack('<HH', inks, len(packed)) + raw[4:start]
        (out / (part + '-low.mesh')).write_bytes(header + b''.join(packed) + struct.pack(f'<{len(order)}H', *order))
