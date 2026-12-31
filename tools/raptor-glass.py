"""Rebuild the cockpit combiner and its mounting in the project's F-22 model.

Run with Python, passing the destination GLB. All dimensions are design choices
in metres relative to loc_eye. Only hud_frame and hud_glass are rebuilt. Keep
the existing atlas, moving controls, panel screens, locators and rig untouched.
"""
import json
import math
from pathlib import Path
import struct
import sys

MODEL = Path(__file__).resolve().parents[1] / "core/assets/models/cockpit.glb"
# Rectangles inside the 2048px atlas. Each patch includes its finish, relief
# and skylight visibility. Keep the front faces out of baked contact shadows.
PAINT = (200,1492,28,140)
METAL = (1104,1468,28,140)
RUBBER = (704,16,12,12)
STEEL = (1260,524,12,12)


def surface(points, patch):
    # Use a single texel density for both axes. Stretching the whole
    # rectangle across a small bevel samples unrelated atlas patches at
    # grazing angles as the texture filter widens.
    x,y,w,h = patch
    axes = list(zip(*points))
    n = normal(*points[:3])
    axes.pop(max(range(3),key=lambda i:abs(n[i])))
    u,v = sorted(axes,key=lambda a:max(a)-min(a))
    scale = min(440,(w-6)/(max(u)-min(u)),(h-6)/(max(v)-min(v)))
    # On the narrow returns even a small normal-map ripple can turn a
    # glancing reflection into a row of sparks. Keep the tangent basis,
    # sampling the centre of a single texel on these faces.
    if abs(n[2]) < 0.7 or max(v)-min(v) < 0.032:
        scale = 0.08/(max(v)-min(v))
    cx = x+w/2+0.5 - scale*(min(u)+max(u))/2
    cy = y+h/2+0.5 - scale*(min(v)+max(v))/2
    return [((cx+i*scale)/2048,(cy+j*scale)/2048) for i,j in zip(u,v)]


def plane(y):
    return .575 - (y + .05275) * .283


def normal(a, b, c):
    x, y, z = (v-u for u, v in zip(a, b))
    i, j, k = (v-u for u, v in zip(a, c))
    n = (y*k-z*j, z*i-x*k, x*j-y*i)
    return tuple(v/math.hypot(*n) for v in n)


class Part:
    def __init__(self):
        self.p, self.n, self.uv, self.indices = [], [], [], []

    def face(self, points, patch):
        start = len(self.p)
        self.p.extend(points)
        self.n.extend([normal(*points[:3])] * len(points))
        if patch:
            self.uv.extend(surface(points, patch))
        else:
            self.uv.extend([(.5-x/.37, (.168-y)/.353) for x, y, z in points])
        for i in range(1, len(points)-1):
            self.indices.extend([start, start+i, start+i+1])

    def rail(self, outline, front, back, finish, slope=True, bevel=0):
        # A convex section in the pilot's picture, extruded along the sight line.
        area = sum(a*d-b*c for (a,b),(c,d) in zip(outline,outline[1:]+outline[:1]))
        if area < 0:
            outline = outline[::-1]
        def ring(at):
            return [(x,y,at + (plane(y) if slope else 0)) for x,y in outline]
        a, b = ring(front), ring(back)
        if bevel:
            # Intersect the inward offset edge lines to form a constant
            # width chamfer around the pilot-facing rim.
            def inward(p,q):
                dx,dy = q[0]-p[0],q[1]-p[1]
                length = math.hypot(dx,dy)
                return -dy/length,dx/length
            cap = []
            for i,(x,y) in enumerate(outline):
                u,v = inward(outline[i-1],outline[i])
                l,m = inward(outline[i],outline[(i+1)%len(a)])
                step = bevel / (1+u*l+v*m)
                x,y = x+step*(u+l),y+step*(v+m)
                cap.append((x,y,front+(plane(y) if slope else 0)))
            a = ring(front+bevel)
            for i in range(len(a)):
                self.face([cap[i-1],cap[i],a[i],a[i-1]],finish)
            self.face(cap[::-1], finish)
        else:
            self.face(a[::-1], finish)
        self.face(b, finish)
        for i in range(len(a)):
            self.face([a[i-1],a[i],b[i],b[i-1]], finish)

    def arrays(self):
        # A collapsed UV triangle has no tangent frame for the normal map.
        # Check the smoothed normals against the actual triangle winding too.
        for i in range(0,len(self.indices),3):
            tri = self.indices[i:i+3]
            (x,y),(u,v),(a,b) = (self.uv[j] for j in tri)
            assert abs((u-x)*(b-y)-(v-y)*(a-x)) > 1e-14
            direction = normal(*(self.p[j] for j in tri))
            assert all(sum(x*y for x,y in zip(direction,self.n[j]))>0 for j in tri)
        # Share vertices only when the normal and finish also match.
        lookup = {}
        ids = [lookup.setdefault(row,len(lookup)) for row in zip(self.p,self.n,self.uv)]
        p,n,uv = zip(*lookup)
        return dict(POSITION=p, NORMAL=n, TEXCOORD_0=uv, indices=[(ids[i],) for i in self.indices])


def build():
    mount, pane = Part(), Part()
    # Laminated, shallow crown. The upper edge is exposed between the clamps.
    def edge(x):
        return .113 - .031*(x/.182)**2
    def glass(x, y, dz=0):
        return x, y+.05275, plane(y)-.575+dz
    top = [glass(x,edge(x)) for x in [.182*(1-i/16) for i in range(33)]]
    pane.face([glass(-.152,-.182),*top[::-1],glass(.152,-.182)], None)
    def lip(u, dy, rear=False):
        return u, edge(u)+dy, plane(edge(u)+dy)+(.009 if rear else -.0004)
    for a, b in zip(top,top[1:]):
        x,y,z = a
        u,v,w = b
        pane.face([a,b,(u,v+.0015,w+.009),(x,y+.0015,z+.009)],None)

        # At grazing angles the polished top edge disappears. Give the
        # bonding layer beneath it a continuous dark edge on both sides.
        mount.face([lip(x,-.0022),lip(u,-.0022),lip(u,0),lip(x,0)],METAL)
        mount.face([lip(x,0,True),lip(u,0,True),lip(u,-.0022,True),lip(x,-.0022,True)],METAL)

    # Keep the laminate between two constant-width channels. The thicker
    # shoe and its gusset sit low, behind the pilot-facing flange.
    for sign in (-1,1):
        def post(profile, front, back, finish=PAINT, bevel=0):
            mount.rail([(sign*x,y) for x,y in profile],front,back,finish,bevel=bevel)

        def strip(bottom,top,left,right,front,back,finish,bevel=0):
            def edge_at(y):
                return .152 + (y+.182)*.030/.264
            lo,hi=edge_at(bottom),edge_at(top)
            post([(lo+left,bottom),(hi+left,top),(hi+right,top),(lo+right,bottom)],
                 front,back,finish,bevel)
        strip(-.198,.080,-.008,.010,-.010,.016,PAINT,.0014)
        strip(-.170,.056,-.005,.007,-.0115,-.010,RUBBER,.0005)
        strip(-.157,.047,-.003,.005,-.012,-.011,PAINT)
        strip(-.145,.041,.005,.0057,-.0123,-.011,METAL)
        strip(.053,.081,-.009,.011,-.014,.018,PAINT,.0017)
        strip(.051,.054,-.009,.011,-.0145,.016,RUBBER)
        strip(-.033,-.002,-.009,.011,-.014,.022,PAINT,.0015)
        post([(.142,-.199),(.148,-.126),(.165,-.117),(.180,-.175),(.176,-.204)],
             -.023,.009,PAINT,.002)
        post([(.148,-.182),(.153,-.138),(.161,-.134),(.171,-.178)],-.024,-.022,RUBBER)
        post([(.164,-.175),(.172,-.030),(.177,-.039),(.185,-.175)],.009,.038)
        for y,depth,r in [(.067,-.014,.004),(-.017,-.014,.004),(-.153,-.024,.005)]:
            x=.153+(y+.182)*.030/.264
            def bolt(rad,count):
                return [(x+rad*math.cos(i*math.tau/count),y+rad*math.sin(i*math.tau/count)) for i in range(count)]
            post(bolt(r*1.36,16),depth-.0006,depth,RUBBER)
            post(bolt(r,16),depth-.0016,depth-.0006,STEEL,.00035)
            mount.face([(sign*x,y,plane(y)+depth-.0018) for x,y in bolt(r*.48,6)[::-sign]],RUBBER)
        mount.rail([(sign*x,y) for x,y in [(.129,-.179),(.139,-.159),(.177,-.159),(.185,-.191)]],
                   .579,.647,RUBBER,False,.003)

    # Recessed optical bench, sloping shoulder and eyeline rail. The space
    # above this sill is the clear field used by the projection code.
    mount.rail([(-.148,-.201),(-.14,-.181),(.14,-.181),(.148,-.201)],.563,.647,RUBBER,False)
    mount.rail([(-.125,-.185),(-.112,-.167),(.112,-.167),(.125,-.185)],.515,.543,PAINT,False)
    mount.rail([(-.091,-.169),(-.084,-.157),(.084,-.157),(.091,-.169)],.485,.54,RUBBER,False)
    mount.rail([(-.076,-.158),(-.072,-.156),(.072,-.156),(.076,-.158)],.487,.527,METAL,False)

    return dict(hud_frame=mount, hud_glass=pane)


def replace(source, dest):
    data = source.read_bytes()
    length = struct.unpack_from('<I',data,12)[0]
    scene = json.loads(data[20:20+length])
    body = data[28+length:]
    changes = {}
    parts = build()
    for node in scene['nodes']:
        if node['name'] not in parts:
            continue
        mesh, = scene['meshes'][node['mesh']]['primitives']
        if node['name']=='hud_glass':
            node['extras']['size_m']=[.364, .307]
        for key, rows in parts[node['name']].arrays().items():
            index = mesh['indices'] if key=='indices' else mesh['attributes'][key]
            ac = scene['accessors'][index]
            ac['count'] = len(rows)
            if key=='POSITION':
                for field,fn in [('max',max),('min',min)]:
                    ac[field] = [round(fn(col),7) for col in zip(*rows)]
            pack = struct.Struct('<'+('H' if key=='indices' else 'f')*len(rows[0])).pack
            changes[ac['bufferView']] = b''.join(pack(*row) for row in rows)
        # The engine builds tangents from the UVs. The new parts have flat paint.
        if 'TANGENT' in mesh['attributes']:
            mesh['attributes'].pop('TANGENT')
    assert len(changes)==8
    # Repack referenced attributes, without disturbing the other meshes or their indices.
    out,accessors,views = bytearray(),[],[]
    def copy(old):
        ac = scene['accessors'][old].copy()
        n = ac['bufferView']
        view = scene['bufferViews'][n].copy()
        offset = view.get('byteOffset',0)
        block = changes.get(n,body[offset:offset+view['byteLength']])
        ac['bufferView'] = len(views)
        view.update(byteOffset=len(out),byteLength=len(block))
        out.extend(block)
        out.extend(bytes(-len(out)%4))
        views.append(view)
        accessors.append(ac)
        return len(accessors)-1
    for mesh in scene['meshes']:
        for p in mesh['primitives']:
            p['attributes']={name:copy(old) for name,old in p['attributes'].items()}
            p['indices']=copy(p['indices'])
    scene.update(bufferViews=views,accessors=accessors,buffers=[dict(byteLength=len(out))])
    meta=json.dumps(scene,separators=(',',':')).encode()
    meta+=b' '*(-len(meta)%4)
    result=struct.pack('<4sIII4s',b'glTF',2,28+len(meta)+len(out),len(meta),b'JSON')+meta
    result+=struct.pack('<I4s',len(out),b'BIN\0')+out
    assert len(result)<=2_249_200, len(result)
    dest.write_bytes(result)


if __name__=='__main__':
    replace(MODEL,Path(sys.argv[1]))
