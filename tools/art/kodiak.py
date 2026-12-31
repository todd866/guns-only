"""Build the editable Kodiak tail assembly or bake an edited scene.

blender -b --factory-startup -t 1 --python-exit-code 1 -P tools/art/kodiak.py -- build /tmp/kodiak.blend
blender -b /tmp/kodiak.blend -t 1 --python-exit-code 1 -P tools/art/kodiak.py -- bake
"""
import sys
import struct
from pathlib import Path
import bpy

# Linear RGB, game surface and fraction of the owner's paint.
inks = {
    'Pacific': ((1,1,1),10,1), 'Recess': ((.39,.39,.39),10,1),
    'Graphite': ((.035,.042,.052),0,0), 'Rubber': ((.009,.012,.016),1,0),
    'Satin': ((.64,.72,.78),11,0), 'Backup': ((.35,.40,.44),13,0),
    'Lens': ((.13,.004,.007),0,0), 'Stop': ((.52,.012,.008),4,0),
    'Amber': ((.98,.25,.015),14,0), 'Recovery': ((.86,.065,.009),0,0),
    'Plate': ((.95,.53,.045),1,0), 'Ink': ((.012,.04,.09),1,0),
}

def panel(name, contour, y, depth, finish, radius=0):
    # Designer looks towards the front axle, with Z up. Thickness runs into the page.
    n = len(contour)
    verts = [(x, yy, z) for yy in [y, y+depth] for x,z in contour]
    sides = [(i, n+i, n+(i+1)%n, (i+1)%n) for i in range(n)]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], [tuple(range(n)), tuple(reversed(range(n,2*n))), *sides])
    mesh.update()
    import bmesh
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm,faces=list(bm.faces))
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name,mesh)
    group.objects.link(obj)
    mesh.materials.append(bpy.data.materials[finish])
    if radius:
        mod = obj.modifiers.new('Rolled edge','BEVEL')
        mod.width = radius
        mod.segments = 2
        mod.harden_normals = True
        mod = obj.modifiers.new('Panel normals','WEIGHTED_NORMAL')
        mod.keep_sharp = True

def rect(name,x,z,w,h,y,d,mat,r=0):
    panel(name,[(x+i*w/2,z+j*h/2) for i,j in [(-1,-1),(1,-1),(1,1),(-1,1)]],y,d,mat,r)

def make():
    for mat,(rgb,_,_) in inks.items():
        bpy.data.materials.new(mat).diffuse_color = (*((.016,.104,.178) if mat=='Pacific' else rgb),1)
    rect('Tub',0,.856,1.966,.587,-3.052,.093,'Recess',.031)
    rect('Tailgate seal',0,.87,1.684,.568,-3.063,.038,'Rubber',.014)
    panel('Pressed tailgate',[(-.817,1.145),(.817,1.145),(.817,.697),(.776,.602),(-.776,.602),(-.817,.697)],-3.079,.041,'Pacific',.018)
    rect('Bed cap',0,1.151,1.955,.046,-3.091,.12,'Graphite',.012)
    panel('Lower crease',[(-.741,.784),(.741,.784),(.677,.69),(-.677,.69)],-3.083,.009,'Recess')
    panel('Bright sill',[(-.723,.782),(.723,.782),(.708,.767),(-.708,.767)],-3.085,.005,'Satin')
    rect('Latch well',0,1.051,.357,.101,-3.095,.025,'Rubber',.012)
    rect('Release',0,1.073,.304,.034,-3.107,.023,'Satin',.007)
    # Six original die-cut letters share a cap line and a shallow return.
    glyphs = [
        [[(0,0),(0,1),(.19,1),(.19,.57),(.56,1),(.81,1),(.38,.5),(.82,0),(.56,0),(.19,.42),(.19,0)]],
        [[(0,.13),(0,.87),(.13,1),(.69,1),(.82,.87),(.82,.13),(.69,0),(.13,0)]],
        [[(0,0),(0,1),(.58,1),(.82,.78),(.82,.22),(.58,0)]],
        [[(.3,0),(.3,1),(.52,1),(.52,0)]],
        [[(-.04,0),(.29,1),(.53,1),(.86,0),(.65,0),(.58,.23),(.24,.23),(.17,0)]],
    ]
    for i,contours in enumerate(glyphs + [glyphs[0]]):
        def glyph(points,y,ink):
            panel('Die '+str(i), [((i-2.5)*.196+(x-.41)*.14,.838+z*.106) for x,z in points],y,.004,ink)
        glyph(contours[0],-3.084,'Satin')
        if i in [1,2]:
            glyph([(.2,.18),(.2,.82),(.53,.82),(.62,.74),(.62,.26),(.53,.18)],-3.086,'Pacific')
        if i==4:
            glyph([(.30,.4),(.41,.76),(.52,.4)],-3.086,'Pacific')
    panel('Step bumper',[(-.985,.591),(.985,.591),(.946,.431),(.74,.363),(-.74,.363),(-.946,.431)],-3.147,.173,'Graphite',.033)
    panel('Skid',[(-.486,.43),(.486,.43),(.404,.327),(-.404,.327)],-3.16,.071,'Satin',.016)
    rect('Receiver',0,.339,.136,.119,-3.2,.218,'Graphite',.01)
    rect('Socket',0,.34,.085,.074,-3.203,.009,'Rubber')
    rect('Registration',0,.517,.321,.148,-3.164,.022,'Plate',.006)
    # Stamped fleet number. Flat ink rides just proud of the reflective backing.
    def stamp(name,points):
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata([(x,-3.166,z) for x,z in points],[],[tuple(range(len(points)))])
        mesh.update()
        if mesh.polygons[0].normal.y > 0: mesh.flip_normals()
        group.objects.link(bpy.data.objects.new(name,mesh))
        mesh.materials.append(bpy.data.materials['Ink'])
    for i,letter in enumerate([4,0]):
        stamp('District', [(-.131+i*.047+.043*x,.478+.068*y) for x,y in glyphs[letter][0]])
    stamp('Range',[(-.041,.507),(-.024,.532),(-.019,.525),(-.008,.543),(.003,.507)])
    for i,segments in enumerate(['abcdfg','abcdef','abc']):
        x = .029+.046*i
        for tag,dx,dz,w,h in [('a',0,.03,.035,.01),('b',.013,.015,.01,.03),('c',.013,-.015,.01,.03),
                             ('d',0,-.03,.035,.01),('e',-.013,-.015,.01,.03),('f',-.013,.015,.01,.03),
                             ('g',0,0,.035,.01)]:
            if tag in segments:
                stamp('Fleet',[(x+dx+a*w/2,.512+dz+b*h/2) for a,b in [(-1,-1),(1,-1),(1,1),(-1,1)]])
    for hand in [-1,1]:
        def wing(name,points,y,d,ink,r=0):
            panel(name,[(x*hand,z) for x,z in points],y,d,ink,r)
        wing('Lamp housing',[(.826,1.131),(.981,1.131),(1.003,1.069),(.989,.669),(.916,.613),(.845,.65)],-3.098,.155,'Lens',.017)
        wing('Light pipe',[(.849,1.102),(.971,1.102),(.964,.699),(.928,.667),(.855,.701),(.855,.75),(.924,.731),(.932,1.047),(.849,1.047)],-3.109,.018,'Stop',.005)
        for i in range(3):
            rect('Brake fin',hand*.885,.906+i*.045,.066,.023,-3.11,.014,'Stop')
        rect('Reverse',hand*.885,.821,.068,.068,-3.112,.014,'Backup')
        rect('Marker',hand*.885,.768,.068,.023,-3.112,.014,'Amber')
        wing('Corner step',[(.305,.53),(.82,.53),(.887,.467),(.764,.42),(.357,.42)],-3.159,.025,'Rubber',.01)
        wing('Bumper brow',[(.287,.59),(.948,.59),(.924,.544),(.341,.544)],-3.158,.154,'Satin',.01)
        rect('Shackle',hand*.587,.417,.125,.107,-3.176,.084,'Recovery',.018)
        rect('Eye',hand*.587,.417,.066,.048,-3.18,.008,'Rubber')
        rect('Mud flap',hand*.81,.332,.34,.288,-2.582,.03,'Rubber')
        rect('Reflector',hand*.81,.255,.22,.028,-2.587,.011,'Satin')

def export():
    graph = bpy.context.evaluated_depsgraph_get()
    vertices, indices = {}, []
    for obj in sorted(group.objects,key=lambda o:o.name):
        if obj.type!='MESH': continue
        ev = obj.evaluated_get(graph)
        mesh = ev.data
        mat = ev.matrix_world
        normal = mat.to_3x3().inverted().transposed()
        for tri in mesh.loop_triangles:
            # X,Z,Y swaps handedness. Retain outward winding after mirroring.
            loops = tri.loops if mat.to_3x3().determinant()<0 else reversed(tri.loops)
            for j in loops:
                p = mat @ mesh.vertices[mesh.loops[j].vertex_index].co
                n = (normal @ mesh.corner_normals[j].vector).normalized()
                ink = list(inks).index(mesh.materials[tri.material_index].name)
                key = struct.pack('<3h3bB', *[round(p[i]*2000) for i in (0,2,1)],
                                  *[round(n[i]*127) for i in (0,2,1)],ink)
                indices.append(vertices.setdefault(key,len(vertices)))
    assert vertices and len(vertices)<65536
    palette = b''.join(bytes([*(round(v**.5*255) for v in rgb),s,own*255]) for rgb,s,own in inks.values())
    path = Path(__file__).resolve().parents[2]/'core/crates/guns-models/src/living/kodiak.mesh'
    path.write_bytes(struct.pack('<HH',len(inks),len(vertices))+palette+b''.join(vertices)+struct.pack(f'<{len(indices)}H',*indices))
    print(path, len(indices)//3, 'triangles', len(vertices),'corners')

args = sys.argv[sys.argv.index('--')+1:]
if args[0]=='build':
    bpy.ops.wm.read_factory_settings(use_empty=True)
    group = bpy.data.collections.new('Kodiak')
    bpy.context.scene.collection.children.link(group)
    make()
    bpy.ops.wm.save_as_mainfile(filepath=str(Path(args[1]).resolve()))
else:
    assert args==['bake']
    group = bpy.data.collections['Kodiak']
export()
