"""Editable winter shell. Run with Blender -b -P tools/art/explorer.py -- build FILE.blend or bake.

Build and bake update both the game signature and the reference mesh for
tests. Sculpt the existing vertices, retaining ring topology and one fabric
per band. Reconstruct writes a separate preview without changing game assets.
"""
import math
from pathlib import Path
import struct
import sys


PALETTE = ("Shell", "Storm", "Navy", "Tape", "Canvas", "Webbing")
OUT = Path(__file__).resolve().parents[2] / "core/crates/guns-models/src/living/explorer.mesh"


def garment(name, n, sections, shape, arm=0):
    import bpy
    # Horizontal stations in millimetres. The last number selects the cloth above.
    vertices, faces, fabrics = [], [], []
    for j, (height, x, y, width, depth, fabric) in enumerate(sections):
        for i in range(n):
            a = math.tau * i / n
            u, v = math.sin(a), math.cos(a)
            p = shape(j, u, v, x + width*u, y + depth*v, height)
            vertices.append(tuple(t / 1000 for t in p))
            if j:
                k, l = (j-1)*n+i, (j-1)*n+(i+1)%n
                faces.append((k, k+n, l+n, l))
                fabrics.append(sections[j-1][-1])
    faces.extend((tuple(range(n)), tuple(reversed(range(len(vertices)-n, len(vertices))))))
    fabrics.extend((sections[0][-1], sections[-1][-1]))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    mesh.update()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj["arm"] = arm
    for mat in PALETTE:
        mesh.materials.append(bpy.data.materials[mat])
    for f, ink in zip(mesh.polygons, fabrics):
        f.use_smooth = f.index < len(fabrics)-2
        f.material_index = ink


def build(path, pattern):
    import bpy
    bpy.ops.wm.read_factory_settings(use_empty=True)
    for name in PALETTE:
        bpy.data.materials.new(name).diffuse_color = (0.46, 0.43, 0.38, 1)

    pattern(garment)
    bpy.ops.wm.save_as_mainfile(filepath=path)


def winter(garment):
    def shell(j, u, v, x, y, z):
        # Low rear hem, diagonal waist folds and cloth displaced by the straps.
        if j < 3:
            z -= (1-v)*12 + 5*u
        if 3 <= j <= 7:
            z += (22*u + 10*v) * (1 if j < 6 else -0.5)
            x += u * (7 if j in (3, 6) else -5) * (1-v*v)
        if j >= 8:
            z -= (j-8)*9*u*u
            if v < 0:
                y -= 23*abs(u*v)
            else:
                y -= 12*math.exp(-((abs(u)-0.58)/0.15)**2)
        return x, y, z

    garment("Storm shell", 16, [
        (784,0,0,227,164,2),(803,0,0,239,173,1),(850,0,0,235,170,0),
        (932,0,0,213,158,0),(971,0,0,201,152,0),(998,0,0,210,151,0),
        (1042,0,0,198,142,0),(1075,0,0,204,147,0),(1223,0,14,227,166,0),
        (1330,0,8,243,157,2),(1418,0,0,239,134,2),(1466,0,0,142,116,2)], shell)
    for side in (-1, 1):
        def sleeve(j, u, v, x, y, z, side=side):
            # Compression at the inner elbow, tension across the raised shoulder.
            if 4 <= j <= 9:
                z += (10*u - 14*v)*side + (j-7)*6*v
                y += v*max(0, v)*(8 if j in (5, 8) else -7)
            if j >= 11:
                z -= 24*u*side
            return x, y, z
        stations = [
            (917,307,-3,55,61,2),(947,310,-6,65,69,2),(962,311,-9,75,74,1),
            (981,312,-13,73,81,0),(1032,314,-22,78,85,0),(1084,312,-31,74,83,0),
            (1112,310,-42,69,75,0),(1140,308,-40,78,94,0),(1165,303,-36,75,83,0),
            (1217,292,-21,82,89,0),(1288,271,-7,89,100,3),(1301,268,-6,90,102,0),
            (1355,251,-3,94,108,2),(1410,223,0,87,101,2),(1446,198,0,56,69,2)]
        garment("Right sleeve" if side > 0 else "Left sleeve", 10,
                [(z, side*x, y, w, d, mat) for z,x,y,w,d,mat in stations], sleeve, side)

    def hood(j, u, v, x, y, z):
        return x, y - 16*u*u, z - (1-v)*(34-7*j) + 8*u
    garment("Folded hood", 16, [
        (1360,0,-123,145,107,1),(1418,0,-87,186,179,0),(1460,0,-69,178,167,0),
        (1495,0,-61,185,176,1),(1516,0,-44,137,139,2)], hood)

    def pack(j, u, v, x, y, z):
        # Full lower corners, pinched under the top webbing.
        x *= 1 + 0.22*v*v
        z += (u*9 - 18*(1-u*u)) if j < 3 else (8*u - 7*v*v)
        return x, y, z
    garment("Dry bag", 14, [
        (871,0,-183,146,105,2),(915,0,-210,181,141,2),(969,0,-214,187,145,4),
        (1080,0,-216,174,141,4),(1198,0,-203,169,135,5),(1218,0,-203,181,144,1),
        (1300,0,-198,171,134,0),(1357,0,-178,150,117,5)], pack)


def bake():
    import bpy
    from garment_code import encode
    pieces = {}
    vertices, indices = {}, []
    graph = bpy.context.evaluated_depsgraph_get()
    for obj in sorted(bpy.context.scene.objects, key=lambda o: o.name):
        if "arm" not in obj:
            continue
        current = obj.evaluated_get(graph)
        mesh = current.data
        matrix = current.matrix_world
        normal = matrix.to_3x3().inverted().transposed()
        assert matrix.to_3x3().determinant() > 0
        # Two caps follow complete rings of quads. The compact format
        # associates one cloth with each ring and one bone with each piece.
        n = len(mesh.polygons[-1].vertices)
        verts = [tuple(x*1000 for x in matrix @ v.co) for v in mesh.vertices]
        fabrics = []
        for j in range(len(verts)//n - 1):
            for i in range(n):
                face = mesh.polygons[j*n+i]
                a, b = j*n+i, j*n+(i+1)%n
                if tuple(face.vertices) != (a, a+n, b+n, b):
                    raise ValueError(f"{obj.name}: preserve the original ring topology")
                ink = PALETTE.index(mesh.materials[face.material_index].name)
                if i == 0:
                    fabrics.append(ink)
                elif ink != fabrics[-1]:
                    raise ValueError(f"{obj.name}: use one fabric per band")
        if PALETTE.index(mesh.materials[mesh.polygons[-2].material_index].name) != fabrics[0]:
            raise ValueError(f"{obj.name}: match the bottom cap to the first band")
        fabrics.append(PALETTE.index(mesh.materials[mesh.polygons[-1].material_index].name))
        pieces[obj.name] = (verts, fabrics, obj["arm"])
        for tri in mesh.loop_triangles:
            # Swapping forward and up changes winding.
            for loop in reversed(tri.loops):
                p = matrix @ mesh.vertices[mesh.loops[loop].vertex_index].co
                n = (normal @ mesh.corner_normals[loop].vector).normalized()
                ink = PALETTE.index(mesh.materials[tri.material_index].name)
                key = struct.pack("<3h3bBb", *(round(p[i]*2000) for i in (0,2,1)),
                                  *(round(n[i]*127) for i in (0,2,1)), ink, obj["arm"])
                indices.append(vertices.setdefault(key, len(vertices)))
    assert 0 < len(indices) <= 3*1560
    signature = encode(winter, pieces)
    OUT.with_suffix("").joinpath("winter.gar").write_bytes(signature)
    OUT.write_bytes(struct.pack("<H", len(vertices)) + b"".join(vertices)
                    + struct.pack(f"<{len(indices)}H", *indices))
    print(len(indices)//3, "garment triangles")


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    args = sys.argv[sys.argv.index("--")+1:]
    if args[0] == "build":
        build(args[1], winter)
        bake()
    elif args == ["bake"]:
        bake()
    elif args[0] == "reconstruct":
        # Inspect the decoded shell without replacing the game's shipped mesh.
        from garment_code import decode
        build(args[2], lambda emit: decode(Path(args[1]).read_bytes(), emit, int(args[3])))
    else:
        raise ValueError(args)
