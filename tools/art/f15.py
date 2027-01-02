"""Original Eagle exterior. Run with Python, NumPy and Pillow; `paint` alone makes the pictures. Metres, right/up/ahead."""
import json
import struct
import sys
from pathlib import Path
import numpy as np

OUT = Path(__file__).resolve().parents[2] / 'core/assets/models'
MIRROR = np.array([-1,1,1])
PALETTE = dict(black=(24,29,32), steel=(151,151,145), rubber=(34,33,32), ivory=(207,205,192),
               green=(76,83,59), visor=(23,43,53), strip=(203,213,147), red=(153,38,33),
               jade=(40,125,94), bronze=(121,109,98), hot=(48,39,35), glass=(116,154,166), burnt=(74,72,72))
# How rough each of them is, and how much of it is bare metal. What is not here is painted.
ROUGH = dict(black=.6, steel=.36, rubber=.9, ivory=.5, green=.75, visor=.1, strip=.4, red=.2, jade=.2, bronze=.4, hot=.6, glass=.08, burnt=.45)
METAL = dict(steel=.7, bronze=.9, hot=.8, burnt=.8)
MATERIAL = dict(glass='canopy_glass', visor='visor', hot='nozzle_hot', bronze='nozzle_metal',
                rubber='tyre', strip='light_white', red='light_red', jade='light_green')

# Two-seat three-view, scaled to 63.8 ft excluding probe. Art estimates in metres.
# z, crown (under glass), belly, half breadth. The inlet starts at 4.74,
# shoulder at 3.1, wing root at 1.0, boom at -3.1. Sill runs 7.24 to 2.55.
BODY = [
    (10.45,-.21,-.21,0),(10.25,-.11,-.26,.19),(10,.02,-.32,.30),
    (9.75,.12,-.39,.38),(9.5,.21,-.44,.43),(9.25,.29,-.48,.48),
    (9,.36,-.52,.52),(8.75,.43,-.55,.55),(8.5,.49,-.57,.58),
    (8.25,.55,-.59,.60),(8,.60,-.60,.62),(7.75,.65,-.61,.64),
    (7.5,.69,-.61,.66),(7.24,.74,-.62,.67),(7,.68,-.62,.68),
    (6.75,.63,-.62,.69),(6.5,.59,-.63,.70),(6.25,.59,-.63,.71),
    (6,.59,-.64,.72),(5.75,.59,-.64,.73),(5.5,.60,-.64,.73),
    (5.25,.61,-.65,.74),(5,.62,-.65,.74),(4.74,.65,-.65,.75),
    (4.4,.70,-.66,.75),(4,.75,-.66,.76),(3.5,.82,-.67,.77),
    (3.1,.89,-.68,.78),(2.8,1.02,-.68,.79),(2.55,1.22,-.69,.80),
    (2.3,1.20,-.92,1.70),(2,1.17,-.92,1.77),(1.6,1.14,-.92,1.80),
    (1.2,1.09,-.92,1.83),(.8,1.03,-.92,1.86),(.4,.97,-.92,1.89),
    (0,.91,-.92,1.93),(-.4,.84,-.92,1.96),(-.8,.77,-.92,2.01),
    (-1.2,.69,-.92,2.01),(-1.6,.63,-.92,2.01),(-2,.63,-.92,2.01),
    (-2.5,.63,-.92,2.01),(-3.1,.63,-.92,2.01),(-3.6,.63,-.92,2.01),
    (-4,.63,-.92,2.01),(-4.5,.63,-.92,2.01),(-4.8,.63,-.92,2.01),
    (-5.2,.63,-.92,2.11),(-5.6,.63,-.81,2.10),(-6,.63,-.80,2.08),
    (-6.5,.61,-.79,2.05),(-7,.57,-.77,2.01),(-7.3,.54,-.74,1.98),
    (-7.5,.51,-.71,1.52),(-8,.45,-.67,1.49),(-8.5,.41,-.61,1.46),
]
# span, leading and trailing edges
WING = [(1.90,1.06,-4.75),(4.10,-1.14,-4.75),(5.88,-2.92,-5.24),
        (6.0,-3.04,-5.24),(6.65,-3.69,-4.08)]
STAB = [(1.82,-5.65,-8.87),(2.08,-5.81,-8.91),(2.85,-6.76,-8.97),
        (3,-6.51,-8.99),(3.84,-7.59,-9.0),(4.10,-7.90,-9.0),
        (4.42,-8.32,-8.32)]
# Fin height, leading and trailing edges
FIN = [(.56,-5.38,-8.27),(1,-5.72,-8.29),(2,-6.57,-8.39),(3.52,-7.78,-8.50)]
# z, sill, crown, half breadth
CANOPY = [(7.24,.74,.74,.01),(6.95,.68,.96,.32),(6.5,.63,1.2,.48),
          (6,.59,1.39,.55),(5.5,.60,1.49,.59),(5,.62,1.50,.63),
          (4.5,.64,1.50,.64),(4,.69,1.50,.62),(3.5,.77,1.50,.61),
          (3,.85,1.39,.56),(2.55,.97,1.22,.39)]
# Side (z,y) and front (x,y) of one intake.
LIP = [(4.74,.59),(4.18,-.47),(3.69,-.62),(2.53,-.92)]
MOUTH = [(.75,.59),(1.48,.59),(1.48,-.78),(.75,-.78)]

def plates(x,z):
    """How much of a joint between two plates lies on each point, and how much lighter or darker its own plate is.
    The left half of the picture is seen from above, in metres from the middle; the right half from the side, in metres of height."""
    rng = np.random.default_rng(15)
    above = x<1024
    span,high = abs(x-512)/73,(x-1536)/73
    joint,shade = np.zeros_like(z),np.zeros_like(z)
    def line(where,away,much):
        # `away` in metres. A joint is one point wide, and never harder than the picture can hold.
        joint[:] = np.maximum(joint,where*much*np.clip(1.5-abs(away)*90,0,1))
    def plate(where):
        shade[where] = rng.uniform(-1,1)
    def deck(where,across,frames,rows,much=.5):
        """Bays between `frames`, each with a few of the `rows` of its own, so that no joint runs on for ever."""
        for a,b in zip(frames,frames[1:]):
            bay = where&(z<a)&(z>=b)
            cuts = [-9,*sorted(rng.choice(rows,rng.integers(1,len(rows)),replace=False)),9]
            for low,top in zip(cuts,cuts[1:]):
                plate(bay&(across>=low)&(across<top))
                line(bay,across-top,much*.8)
            line(where,z-a,much)
    # The back and the belly, between the wings.
    middle = above&(span<1.86)
    deck(middle,span,[2.55,2.02,1.22,.31,-.62,-1.48,-2.44,-3.1,-4.02,-5.05,-6.2,-7.02,-9],[.33,.64,1.02,1.31,1.63])
    line(middle,z+3.1,.9)
    line(middle,z+7.02,1)
    # A wing: spars along its sweep, ribs that stop at them, and the hinges of what moves.
    lead,trail = 2.96-span,-4.75-.28*np.maximum(0,span-4.1)
    chord = (z-trail)/np.maximum(.1,lead-trail)
    wing = above&(span>2.0)&(span<6.65)&(z<lead)&(z>trail)
    hinge = z-trail-.55
    spars = [0,.31,.49,.68,.87,1.01]
    for low,top in zip(spars,spars[1:]):
        strip = wing&(chord>=low)&(chord<top)&(hinge>0)
        ribs = [2,*np.sort(rng.uniform(2.3,5.9,rng.integers(2,5))),7]
        for a,b in zip(ribs,ribs[1:]):
            plate(strip&(span>=a)&(span<b))
            line(strip,span-b,.4)
        line(wing&(hinge>0)&(span<6),(chord-top)*(lead-trail),.5)
    line(wing&(span<5.9),hinge,1)
    line(wing&(hinge<0),span-4.1,1)
    line(wing&(hinge<0),span-5.9,1)
    line(wing,span-6.02,.7)
    # The tailplanes turn in one piece.
    s,front,rear = np.array(STAB).T
    tail = above&(span>2.0)&(span<4.42)&(z<-5.65)&(z>-9.1)
    fore = np.interp(span,s,front)-z
    plate(tail)
    line(tail,fore-.2,.6)
    line(tail&(fore>.2),span-3.05,.45)
    line(tail&(fore>.2),fore-1.15,.4)
    # The nose: one smooth radome, then the bays of the instruments and the crew.
    nose = ~above&(z>2.4)&(z<7.75)
    deck(nose,high,[7.75,7.12,6.28,5.46,4.74,3.86,3.1,2.4],[-.42,-.12,.18,.4])
    line(~above,z-7.75,1)
    deck(~above&(z<=2.4)&(z>-5.3),high,[2.4,1.3,.2,-1.2,-2.6,-4.1,-5.3],[-.5,-.1,.3])
    # The fins, with their rudders.
    s,front,rear = np.array(FIN).T
    fin = ~above&(high>.5)&(z<-5.3)
    fore,aft = np.interp(high,s,front)-z,z-np.interp(high,s,rear)
    for a,b in zip([.5,1.34,2.2,2.95],[1.34,2.2,2.95,4]):
        plate(fin&(high>=a)&(high<b))
        line(fin&(aft>.62),high-b,.5)
    line(fin,fore-.2,.6)
    line(fin&(high<3.1),aft-.62,1)
    line(fin&(aft<.62),high-3.1,1)
    # Doors with round corners: middle and half size in metres.
    for side,across,ahead,wide,long in [(1,.0,1.72,.21,.17),(1,1.17,-.12,.13,.26),(1,1.47,-2.02,.1,.2),(1,.8,-3.62,.15,.27),(1,.17,-4.6,.1,.16),
            (1,2.65,-1.23,.2,.31),(1,3.52,-2.4,.13,.19),(1,1.1,-5.7,.2,.24),(0,.02,6.68,.17,.3),(0,-.3,5.86,.1,.16),(0,.14,4.2,.12,.19),(0,-.28,3.45,.14,.12)]:
        half = above==bool(side)
        u,v = abs((span if side else high)-across)-wide+.045,abs(z-ahead)-long+.045
        edge = np.hypot(np.maximum(u,0),np.maximum(v,0))+np.minimum(np.maximum(u,v),0)-.045
        plate(half&(edge<0))
        joint[half&(edge<-.015)] = 0
        line(half,edge,.75)
    return joint,shade

def paint():
    from PIL import Image
    size = 2048
    rng = np.random.default_rng(42)
    y,x = np.indices((size,size),dtype=np.float32)
    z = 10.24-y/100
    span = abs(x%1024-512)/73
    # Fields follow the wing sweep, leaving a light band along the leading edge.
    lead = 2.96-span
    trail = -4.75-.28*np.maximum(0,span-4.1)
    field = np.minimum(lead-z-.26,z-trail-.55)
    field = np.minimum(field,6.32-span)
    field += .13*np.sin(3*span+.8*z)+.08*np.sin(4*z+span)
    spine = .95-span+.16*np.sin(2*z)
    spine = np.minimum(spine,z+4.4)
    field = np.maximum(field,spine)
    field = np.where(x>=1024,.28-span+.16*np.sin(z*1.7),field)
    field += .12*np.sin(2.4*z-3.1*span)+.08*np.cos(1.7*z+4*span)
    tone = np.clip(.5+field*3,0,1)
    tone = np.where(z>7.75,0,tone)
    wear = rng.normal(0,1.8,z.shape)
    wear += 12*(z>7.75)
    wear -= 4*((span>1.82)&(span<2.1)&(z<.8)&(z>-4.7)&(x<1024))
    wear -= 29*np.exp(-((span-1.6)/.22)**2)*np.clip(1-abs(z-2.8)/1.5,0,1)*(x>512)*(x<1024)
    wear -= 5*((span>1.3)&(span<1.53)&(z<2.6)&(z>-.8))
    wear -= 20*np.clip((-z-5)/2,0,1)
    wear -= 11*np.exp(-((span-1.6)/.13)**2)*np.clip(1-abs(z+1.3)/1.4,0,1)
    wear += 4*np.sin(z*1.35+span*.85)
    joint,shade = plates(x,z)
    wear += 1.7*shade-8*joint
    # Rain and hands draw the dirt out of the joints, straight back.
    streak = Image.fromarray(rng.normal(0,1,(30,420)).astype(np.float32)).resize((size,size),Image.Resampling.BICUBIC)
    wear += 2.1*np.asarray(streak)*(z<7.7)
    # The two slopes of a bump, how open to the sky it lies, and the share of metal.
    detail = np.full((size,size,4),128,np.uint8)
    detail[:,:,0] = np.round(128+5*np.gradient(joint,axis=1))
    detail[:,:,1] = np.round(128+5*np.gradient(joint,axis=0))
    detail[:,:,2] = np.round(240-46*joint)
    detail[:,:,3] = 0
    # Flat paint, a little smoother where air and hands polish it, and duller where it is walked on and where the engines blow.
    rough = .58+.05*np.sin(3.1*z+2.3*span)*np.sin(1.7*z-2.9*span)
    rough += .14*((span>1.3)&(span<2.1)&(z<2.6)&(z>-4.7)&(x<1024))
    rough += .16*np.clip((-z-5)/2,0,1)-.08*(z>7.75)+.1*joint+.02*shade
    glare = (x>=1024)&(y<340)&(z>7.15)&(z<8.15)&((x-1536)/73>.37+.19*(z-7.15))
    rough[glare] = .82
    for i,name in enumerate(PALETTE):
        rough[:48,i*48:i*48+48] = ROUGH[name]
        detail[:48,i*48:i*48+48] = [128,128,255,round(255*METAL.get(name,0))]
    # In steps of a fiftieth, which nobody sees and which pack small.
    rough = np.clip(np.round(rough*50)*5.1,0,255).astype(np.uint8)
    def write(name,data):
        # Exact, or the encoder throws away whatever lies where the fourth value is nothing.
        Image.fromarray(data,'RGBA').save(OUT/f'f15_{name}.webp','WEBP',quality=90,method=6,alpha_quality=100,exact=True)
    write('detail',detail)
    for name,base,delta in [('color',[175,181,185],[34,30,26]),('blue_color',[102,124,143],[39,34,32])]:
        rgb = np.clip(np.array(base)-tone[...,None]*delta+wear[...,None],0,255).astype(np.uint8)
        rgb[glare] = [32,35,38]
        rgb[abs(z-7.75)<.012] = [80,87,91]
        strips = (x>1024)&(abs(span-.17)<.027)&(z>5.85)&(z<6.65)
        rgb[strips] = PALETTE['strip']
        for i,col in enumerate(PALETTE.values()):
            rgb[:48,i*48:i*48+48] = col
        write(name,np.dstack([rgb,rough]))

def part(name,pivot=(0,0,0),axis=None,angle=0):
    global node
    node = dict(name=name,translation=list(pivot))
    if axis:
        node['extras'] = dict(axis=axis,min_deg=-angle if name.startswith(('stab','rudder','aileron','flaperon')) else 0,max_deg=angle)
    nodes.append(node)
    groups.append({})

def mesh(points,faces,color='skin',smooth=False):
    p = np.array(points,float)
    triangles = np.array(faces)
    a,b,c = p[triangles].transpose(1,0,2)
    normals = np.cross(b-a,c-a)
    if smooth:
        n = np.zeros_like(p)
        np.add.at(n,triangles,normals[:,None,:])
    else:
        p = p[triangles].reshape(-1,3)
        n = np.repeat(normals,3,axis=0)
        triangles = np.arange(len(p)).reshape(-1,3)
    n /= np.maximum(1e-10,np.linalg.norm(n,axis=1,keepdims=True))
    uv = np.column_stack((512+p[:,0]*73,1024-p[:,2]*100))
    if color in PALETTE:
        uv[:] = [list(PALETTE).index(color)*48+24,24]
    elif color=='side':
        uv[:,0] = 1536+p[:,1]*73
    mat = MATERIAL.get(color,'skin' if color in ('skin','side') else 'plain')
    groups[-1].setdefault(mat,[]).append(((p-node['translation'])*MIRROR,n*MIRROR,uv/2048,triangles[:,::-1]))

def grid(rings,color='skin',close=True,smooth=True):
    rows,count = len(rings),len(rings[0])
    faces = []
    for i in range(rows-1):
        for j in range(count if close else count-1):
            a,b = i*count+j,i*count+(j+1)%count
            faces.extend([(a,b,b+count),(a,b+count,a+count)])
    mesh(np.reshape(rings,(-1,3)),faces,color,smooth)

def loft(stations,count,color='skin',half=False):
    angles = np.linspace(0,np.pi if half else 2*np.pi,count,endpoint=half)
    rings = [[(x+w*np.cos(t),y+h*np.sin(t),z) for t in angles] for z,x,y,w,h in stations]
    grid(rings[::-1],color,not half)

def tube(a,b,r,color='steel',count=None,end=None):
    a,b = np.array(a),np.array(b)
    d = (b-a)/np.linalg.norm(b-a)
    u = np.cross(d,np.eye(3)[np.argmin(abs(d))])
    u /= np.linalg.norm(u)
    v = np.cross(d,u)
    ring = [u*np.cos(t)+v*np.sin(t) for t in np.arange(count or sides)*2*np.pi/(count or sides)]
    grid([[a+q*r for q in ring],[b+q*(end or r) for q in ring]],color)
    for center,radius,sign in [(a,r,-1),(b,end or r,1)]:
        m = len(ring)
        mesh([center]+[center+q*radius for q in ring],[(0,1+i,1+(i+sign)%m) for i in range(m)],color)

def plate(points,offset,color='skin'):
    p = np.array(points)
    m = len(p)
    if np.dot(np.cross(p,np.roll(p,-1,axis=0)).sum(axis=0),offset)<0:
        p = p[::-1]
    faces = [(0,i,i+1) for i in range(1,m-1)]
    if m == 6:
        faces = [(0,1,5),(1,2,5),(2,3,4),(2,4,5)]
    mesh(p+offset,faces,color)
    mesh(p-offset,[(a,c,b) for a,b,c in faces],color)
    grid([p-offset,p+offset],color,smooth=False)

def box(x,y,z,w,h,d,color='skin'):
    plate([(x-w,y,z-d),(x+w,y,z-d),(x+w,y,z+d),(x-w,y,z+d)],(0,h,0),color)

def subdivide(rows):
    # Uniform cubic subdivision of a rectangular quad cage, with fixed boundaries.
    cage = np.array(rows)
    for axis in (0,1):
        a = np.swapaxes(cage,0,axis)
        b = np.empty((len(a)*2-1,*a.shape[1:]))
        b[::2] = a
        b[1::2] = (a[1:]+a[:-1])/2
        b[2:-2:2] = (a[:-2]+6*a[1:-1]+a[2:])/8
        cage = np.swapaxes(b,0,axis)
    return cage

def hull():
    part('body')
    count = [16,16,8][level]
    angles = np.linspace(0,2*np.pi,count+1)
    rows = []
    for z,top,base,w in BODY[:30]:
        if level==2 and z not in (10.45,9.5,8,7.24,5.25,4,2.55):
            continue
        if level==1 and len(rows) and z>7.24 and z<10 and z%0.5:
            continue
        t = np.clip((7.5-z)/1.3,0,1)
        w *= 1.03
        # The centre body narrows between the ducts, behind the splitter.
        w = min(w,np.interp(z,[2.55,3.1,3.6,4.2,4.7],[.61,.68,.72,.76,.8]))
        h = (top-base)*.5
        for_ring = []
        for a in angles:
            x = w*np.sin(a)
            y = base+h*(1+np.cos(a))
            y -= t*.095*max(0,np.cos(a))**4
            for_ring.append((x,y,z))
        rows.append(for_ring)
    if level==0:
        rows = subdivide(subdivide(rows))
        # A quadratic start in distance from the tip rounds the apex.
        t = np.linspace(0,1,18)
        cap = []
        for u in t[:-1]:
            ring = rows[4].copy()
            ring[:,0] *= u
            ring[:,1] = -.21+(ring[:,1]+.185)*u+.025*u*u
            ring[:,2] = 10.45-.2*u*u
            cap.append(ring)
        rows = np.concatenate((cap,rows[4:]))
    grid(rows,'side',False)
    if level==0:
        pos,norm,uv,faces = groups[-1]['skin'][-1]
        norm[:len(rows[0])] = [0,0,1]
        norm[::len(rows[0])] = norm[len(rows[0])-1::len(rows[0])] = (
            norm[::len(rows[0])]+norm[len(rows[0])-1::len(rows[0])])*.5
        for _ in range(32):
            field = norm.reshape(rows.shape)
            field[1:-1] = (field[:-2]+2*field[1:-1]+field[2:])*.25
            field /= np.linalg.norm(field,axis=2,keepdims=True)
    # From the canopy hinge aft, the upper deck flows into two crowned
    # engine bays. The last columns turn under the outboard shoulder.
    part('back')
    # Centre keel between the two intake floors.
    for side in (-1,1):
        keel = [[(.0,y,z),(.46,y+.07,z),(w,y+.15,z),(w+.11,y+.21,z)] for z,y,w in [
            (3.55,-.61,.71),(3.1,-.66,.76),(2.55,-.72,.79),(2.3,-.76,.81),(1.6,-.78,.83)]]
        grid(np.asarray(keel)[::-side]*[side,1,1],close=False)

    rows = []
    for z,top,base,w in BODY[30:]:
        if level==2 and z not in (2.3,1.2,-1.6,-4.8,-7.3):
            continue
        if z < -7.3:
            break
        base = max(base,-.80)
        rise = np.clip((1.8-z)/4,0,1)
        shoulder = .67-.12*rise
        valley = top-.32*rise
        row = [(0,valley,z),(.32,top-.04*rise,z),(.62,top-.21*rise,z),
               (.84,.685,z),(1.04,.69,z),(1.28,.68,z),
               (1.51,.64-.09*rise,z),(w-.13,shoulder-.06,z),
               (w,shoulder-.22,z),(w,.14,z),(w-.04,-.16,z),
               (w-.15,-.17,z),(1.47,-.25,z),(1.49,base+.17,z),
               (1.28,base+.12,z),(.99,base+.12,z),(.64,base+.13,z),(.31,base+.06,z),(0,base+.05,z)]
        if level==2:
            row = row[::3]
        rows.append(row)
    if level==0:
        rows = subdivide(rows)
    # The upper deck and belly wrap around the duct, leaving its bore clear.
    for row in rows:
        for i,(x,y,z) in enumerate(row):
            if z > -.6 and .48 < x < 1.58:
                row[i] = (x,max(y,.52) if i<len(row)//2 else min(y,-.72),z)
    for s in (-1,1):
        grid(np.asarray(rows)[::s]*[s,1,1],close=False)
        if level==0:
            normals = groups[-1]['skin'][-1][1].reshape(np.shape(rows))
            for _ in range(6):
                normals[1:-1] = (normals[:-2]+2*normals[1:-1]+normals[2:])*.25
                normals[:,1:-1] = (normals[:,:-2]+2*normals[:,1:-1]+normals[:,2:])*.25
            normals[:,0,0] = 0
            normals[:,-1,0] = 0
            normals /= np.maximum(1e-10,np.linalg.norm(normals,axis=2,keepdims=True))
    # Bridge the hinge to the centre of the first engine section.
    loft([(2.56,0,.26,.61,.96),(2.28,0,.22,.62,.98),
          (1.65,0,.21,.65,.91)],[48,16,8][level],'side')

def glazing():
    part('canopy',(0,.68,1.38),(1,0,0),38)
    roof = np.array(CANOPY)
    if level==2:
        roof = roof[[0,2,5,8,10]]
    angles = np.linspace(0,np.pi,[40,13,6][level])
    rows = []
    for z,y,top,w in roof:
        rows.append([(w*np.cos(a),y+(top-y)*np.sin(a),z) for a in angles])
    if level==0:
        rows = subdivide(rows)
    grid(rows[::-1],'glass',False)
    if level==2:
        return
    for edge in (0,-1):
        rail = np.array(rows)[:,edge]
        # Close the cockpit side down to the curved fuselage.
        sidewall = rail.copy()
        sidewall[:,0] *= .62
        sidewall[:,1] -= .34
        grid([sidewall,rail][::1 if edge==0 else -1],'side',False)
        grid([rail+[0,-.14,0],rail,rail+[0,.035,0],rail*[.93,1,1]+[0,.045,0]][::1 if edge==0 else -1],
             'steel',False)
        if level==0:
            # Inward-facing rail trim and seal lip so inside views never see backfaces.
            inward = [rail*[.93,1,1]+[0,.045,0],rail*[.89,1,1]+[0,.015,0],sidewall*[.94,1,1]+[0,.02,0]]
            grid(inward[::1 if edge==0 else -1],'black',False)
    for i in [3] if level==1 else [6]:
        bow = np.array(rows)[i]
        outer = bow.copy()
        outer[:,0] *= 1.035
        outer[:,1] += .027*np.sin(np.linspace(0,np.pi,len(bow)))
        grid([bow+[0,0,.035],outer+[0,0,.035],outer-[0,0,.035],bow-[0,0,.035]],'steel',False)
        if level==0:
            inner = bow.copy()
            inner[:,0] *= .965
            inner[:,1] -= .022*np.sin(np.linspace(0,np.pi,len(bow)))
            grid([bow-[0,0,.035],inner-[0,0,.032],inner+[0,0,.032],bow+[0,0,.035]][::-1],'black',False)
    part('cockpit_tub')
    grid([[(-w,y,z),(w,y,z)] for z,y,_,w in roof],'black',False)
    grid([[(-w,y,z),(w,y,z)] for z,y,w in [(3.2,.86,.37),(2.85,1.03,.36),
          (2.55,1.17,.35),(2.33,1.18,.32)]],close=False)
    for z in [5.32,3.85]:
        box(0,.82,z,.36,.19,.17,'black')
        box(0,.9,z-.18,.27,.11,.015,'visor')
    plate([(-.19,1,5.32),(.19,1,5.32),(.19,1.21,5.32),(-.19,1.21,5.32)],(0,0,.002),'visor')
    for i,z in enumerate([4.6,3.32]):
        part('seat' if not i else 'rear_seat')
        box(0,.94,z-.16,.26,.29,.09,'green')
        box(0,1.16,z-.09,.19,.085,.085,'black')
        part('front_crew' if not i else 'rear_crew')
        z += .06 if i else 0
        box(0,.94,z,.23,.23,.14,'green')
        loft([(z+.14,0,1.24,.05,.06),(z+.09,0,1.24,.125,.14),
              (z,0,1.24,.14,.15),(z-.1,0,1.24,.1,.12)],sides,'ivory')
        tube((0,1.23,z+.09),(0,1.23,z+.16),.108,'visor')
        for x in [-.19,.19]:
            tube((x,1.02,z),(x,.85,z+.29),.076,'green')
            tube((x,.85,z+.29),(x,.86,z+.39),.057,'black')

def body():
    hull()
    glazing()
    part('airbrake',(0,.86,.55),(1,0,0),-55)
    grid([[(-w,y,z),(w,y,z)] for z,y,w in [(.55,.95,.51),(0,.88,.57),(-.6,.76,.61),
          (-1.2,.65,.64),(-2.14,.55,.65)]],close=False)
    if level<2:
        part('parked')
        for x,z in [(0,5.25),(-1.62,-.82),(1.62,-.82)]:
            for dz in [-.4,.4]:
                box(x,-1.92,z+dz,.21,.06,.073,'steel')
        for x in [-.82,-1.19]:
            tube((x,-1.98,3.98),(x*.61,.65,3.98),.029,'ivory')
        for y in np.linspace(-1.8,.51,9):
            tube((-.82+.15*(y+1.98),y,3.98),(-1.19+.18*(y+1.98),y,3.98),.025,'steel')
        for sign in (-1,1):
            plate([(sign*.84,.51,4.66),(sign*1.44,.51,4.66),(sign*1.44,-.72,3.79),
                   (sign*.84,-.72,3.79)],(0,0,.026),'red')
    part('loc_eye',(0,1.16,3.05))
    part('loc_gun',(1.58,.65,2.82))
    part('loc_light_white',(0,.42,-7.65))
    part('loc_seat_front',(0,.8,4.01))
    part('loc_seat_rear',(0,.8,2.64))

def side(s):
    suffix = '_l' if s<0 else '_r'
    def p(x,y,z):
        return (s*x,y,z)
    part('engine'+suffix)
    # Start on the outside of the fairing, roll over the lip and
    # continue down the duct. The upper ramp moves with the flap.
    def mouth(z,inner,outer,top,bottom,rake,radius):
        ring = []
        for j,(x,y) in enumerate([(outer,top),(inner,top),(inner,bottom),(outer,bottom)]):
            for a in np.linspace(j*np.pi/2,(j+1)*np.pi/2,[6,3,2][level]):
                u = x+radius*(np.cos(a)-np.sign(x-(inner+outer)/2))
                v = y+radius*(np.sin(a)-np.sign(y-(top+bottom)/2))
                ring.append(p(u,v,z+rake*(v-bottom)/(top-bottom)))
        return ring
    # Carry the outer wall back inside the shoulder. Keep the lower
    # corner tight until the belly takes over.
    outside = [
        mouth(1.25,.48,1.84,.72,-.79,0,.40),
        mouth(2.15,.62,1.77,.73,-.79,0,.26),
        mouth(2.53,.71,1.76,.72,-.79,0,.16),
        mouth(3.35,.81,1.59,.61,-.81,.30,.09),
        mouth(3.75,.84,1.50,.56,-.77,.96,.06)]
    lip = mouth(3.76,.87,1.47,.53,-.75,.94,.045)
    if level==0:
        # Keep the seam on a straight run, away from the lower chine.
        cage = np.array([r[3:]+r[:4] for r in outside])
        skin = subdivide(subdivide(cage))
        # Close the subdivided rim against the original lip.
        grid(skin[::s],'skin',False)
        grid(np.asarray([skin[-1,::4],cage[-1]])[::s],'skin',False)
        grid(np.asarray([outside[-1],lip])[::s],'steel',smooth=False)
    else:
        grid(np.asarray(outside[::2] if level==2 else outside)[::s])
    duct = [lip,
        mouth(3.45,.86,1.49,.42,-.75,.75,.07),
        mouth(2.65,.85,1.51,.30,-.71,.22,.13),
        mouth(1.65,.94,1.54,.29,-.68,0,.24),
        mouth(.5,.72,1.51,.42,-.59,0,.39),
        mouth(-.5,.51,1.51,.44,-.56,0,.48)]
    if level==2:
        grid(np.asarray(duct[::5])[::s],'black')
    else:
        grid(np.asarray(duct[:2])[::s],'steel')
        grid(np.asarray(duct[1:])[::s],'black')
    if level<2:
        tube(p(1.01,-.06,-.72),p(1.01,-.06,-.55),.53,'black')
        if level==0:
            for a in np.arange(28)*np.pi/14:
                u,v = np.cos(a),np.sin(a)
                plate([p(1.01+.12*u,-.06+.12*v,-.56),p(1.01+.49*u,-.06+.49*v,-.47),
                       p(1.01+.49*u-.055*v,-.06+.49*v+.055*u,-.54)],(0,0,.003),'black')
            tube(p(1.01,-.06,-.56),p(1.01,-.06,-.48),.09,'black',end=.025)
        plate([p(.83,.56,4.7),p(.83,-.76,3.75),p(.83,-.7,2.55),p(.83,.65,2.55)],(.018,0,0),'side')
    part('flap_le'+suffix,p(1.2,.65,2.55),(1,0,0),22)
    if level<2:
        grid([[p(.84,.57,4.73),p(1.5,.57,4.73)],[p(.84,.60,3.57),p(1.6,.60,3.57)],
              [p(.72,.68,2.55),p(1.7,.68,2.55)]][::s],close=False)
        plate([p(.87,.51,4.67),p(1.48,.51,4.67),p(1.51,.33,3.36),p(.86,.33,3.36)],(0,.012,0),'steel')
    part('wing'+suffix)
    if s>0 and level<2:
        # Recess and rim on the starboard shoulder.
        tube(p(1.58,.65,2.54),p(1.58,.65,2.82),.092,'steel')
        tube(p(1.58,.65,2.81),p(1.58,.65,2.83),.071,'black')
    if level<2:
        # The shoulder carries the inlet roof into the leading edge.
        shoulder = [
            [(1.48,.57,4.26),(1.54,.56,4.12),(1.55,.47,4.1)],
            [(1.54,.62,3.5),(1.62,.60,3.5),(1.65,.43,3.45)],
            [(1.55,.69,2.55),(1.76,.63,2.55),(1.82,.38,2.55)],
            [(1.52,.68,1.7),(1.79,.61,1.7),(1.9,.4,1.7)],
            [(1.55,.64,1.06),(1.82,.57,1.06),(1.96,.38,1.06)],
            [(1.56,.60,.48),(1.84,.56,.48),(2.12,.42,.48)],
            [(1.56,.55,-1.7),(1.83,.53,-1.7),(2.12,.45,-1.7)],
            [(1.56,.51,-4.75),(1.82,.46,-4.75),(2.02,.37,-4.75)]]
        if level==0:
            shoulder = subdivide(subdivide(shoulder))
        grid(np.asarray(shoulder)[::s]*[s,1,1],close=False)
    def section(table,span,lo,hi,kind):
        count = [22,6,2][level]
        angles = np.linspace(0,np.pi,count+1)
        f = lo+(hi-lo)*(.5-.5*np.cos(angles))
        rows = []
        for x in span:
            lead,trail = [np.interp(x,*np.array(table).T[[0,j]]) for j in (1,2)]
            chord = lead-trail
            thick = {'wing':.026,'fin':.033,'stab':.018}[kind]*chord
            if kind=='fin':
                thick = .095*(1-(x-.56)/3.2)
            if kind=='wing':
                thick = .23*np.clip((6.65-x)/4.75,.13,1)
            profile = thick*np.sqrt(f)*(1-f)*2.6+.004
            ring = []
            for sign in (1,-1):
                for t,h in zip(f[::sign],profile[::sign]):
                    z = lead-chord*t
                    if kind=='fin':
                        ring.append(p(1.64+sign*h,x,z))
                    else:
                        y = .33-.01745*(x-1.9) if kind=='wing' else -.075
                        ring.append(p(x,y+sign*h,z))
            rows.append(ring)
        grid(rows[::s if kind=='fin' else -s],'side' if kind=='fin' else 'skin')
    for name,x0,x1,lo,hi in [('wing',1.9,6.65,0,.79),('flaperon',1.9,4.1,.79,1),
                             ('aileron',4.1,6.65,.79,1)]:
        if name!='wing':
            part(name+suffix,p(x0,.34,-3.55 if x0<2 else -4),(s,0,-.415),24)
        span = [x0]+[x for x,_,_ in WING if x0<x<x1]+[x1]
        if level==0 and x0<2:
            span[1:1] = [1.97,2.1,2.3,2.6,3.1]
        section(WING,span,lo,hi,'wing')
    part('boom'+suffix)
    if level<2:
        loft([(z,s*1.72,y,w,h) for z,y,w,h in [(-3,.26,.12,.17),(-4.8,.27,.25,.36),
              (-5.6,.27,.25,.36),(-7,.24,.21,.34),(-8.2,.14,.15,.25),(-8.9,.05,.07,.07)]],sides)
    section(FIN,[.56,1,2,3.52],0,.76,'fin')
    if s<0:
        loft([(z,-1.65,3.52,r,r) for z,r in [(-7.43,.018),(-7.51,.074),(-8.46,.074),
              (-8.53,.03)]],sides,'steel')
    else:
        box(1.65,3.52,-8.01,.066,.032,.47,'steel')
    part('rudder'+suffix,p(1.65,1,-7.37),(0,1,.18),28)
    section(FIN,[.56,1,2,3.52],.76,1,'fin')
    part('stab'+suffix,p(2.12,.1,-6.55),(1,0,0),25)
    section(STAB,[x for x,_,_ in STAB],0,1,'stab')
    part('tip'+suffix)
    if level<2:
        grid([[p(x,y,z) for x,y,z in row] for row in [
              [(1.45,.19,-7.2),(1.77,.25,-7.2),(2,.12,-7.2)],
              [(1.45,.14,-8.44),(1.75,.16,-8.44),(1.95,.1,-8.44)],
              [(1.79,.02,-8.88),(1.84,.06,-8.88),(1.95,.02,-8.88)] ]][::s],close=False)

    if level==0:
        for x in [5.66,5.92]:
            y = .33-.01745*(x-1.9)
            tube(p(x,y,-5.13),p(x,y,-5.31),.009,'black',5)
        tube(p(1.65,3.51,-7.51),p(1.65,3.51,-7.75),.014,'black',5)
    lens = 'red' if s<0 else 'jade'
    tube(p(6.51,.25,-3.85),p(6.51,.25,-4.15),.049,lens)
    part('loc_light_'+('red' if s<0 else 'green'),p(6.51,.25,-3.86))
    part('loc_vortex'+suffix,p(6.03,.25,-5.26))
    part('loc_ab'+suffix,p(1.01,0,-8.53))
    part('exhaust'+suffix)
    grid([[p(x,y,z) for x,y,z in row] for row in [
          [(.0,.31,-7.23),(.25,.42,-7.23),(.48,.5,-7.23)],
          [(.0,.16,-7.65),(.16,.30,-7.65),(.36,.44,-7.65)],
          [(.0,.06,-8.47),(.12,.14,-8.47),(.23,.21,-8.47)] ]][::s],close=False)
    # Fixed throat and a separate, inward-facing liner. The moving
    # skirts overlap the throat even at full travel.
    if level<2:
        loft([(z,s*1.01,0,r,r) for z,r in [(-6.97,.59),(-7.3,.65),(-7.48,.63),(-7.62,.61)]],sides*2,'steel')
        tube(p(1.01,0,-7.08),p(1.01,0,-7.04),.47,'hot')
    if level<2:
        # A continuous inner wall behind the moving leaves.
        loft([(z,s*1.01,0,r,r) for z,r in [(-7.12,.46),(-7.48,.47),(-8.43,.45)]][::-1],
             sides*2,'hot')
    count = [20,12,8][level]
    for i in range(count):
        a = i*2*np.pi/count
        def radial(r,z,t=0):
            return (s*1.01+r*np.cos(a+t),r*np.sin(a+t),z)
        part('petal'+suffix+'_'+str(i),radial(.63,-7.42),(-np.sin(a),np.cos(a),0),-8)
        t = np.pi/count
        if level==0:
            # Outer leaf with a rolled crown and a recessed margin.
            rim = [(-1.52,-.003),(-.86,.006),(-.68,.027),(-.37,.037),
                   (.37,.037),(.68,.027),(.86,.006),(1.52,-.003)]
            grid([[radial(r+h*scale,z,u*t) for u,h in rim] for z,r,scale in
                  [(-7.4,.65,1),(-7.55,.65,1),(-7.62,.64,.95),(-8.22,.57,.65),
                   (-8.48,.54,.34),(-8.53,.54,.25),(-8.53,.49,.25)]][::-1],'bronze',False)
            grid([[radial(r,z,u*t) for u in (-.38,0,.38)] for z,r in
                  [(-7.41,.67),(-7.59,.69),(-8.46,.562)]][::-1],'burnt',False)
        else:
            grid([[radial(r,z,-1.25*t),radial(r,z,1.25*t)] for z,r in
                  [(-8.53,.54),(-7.42,.65)]],'bronze',False)
        if level<2:
            # The second row spans the joints of the outer leaves.
            grid([[radial(r,z,u*t) for u in (.15,1,1.85)] for z,r in
                  [(-8.53,.529),(-8.22,.56),(-7.62,.625),(-7.42,.64)]],'burnt',False)
            grid([[radial(r,z,u*t) for u in (-1.65,0,1.65)] for z,r in
                  [(-7.12,.46),(-7.54,.48),(-8.53,.51)]],'hot',False)
    if level<2:
        part('trim'+suffix)
        box(s*1.68,2.63,-7.55,.009,.041,.29,'strip')
        tube(p(1.87,.07,-8.8),p(1.87,.06,-8.99),.057,'steel')

    gear(s*1.62,-.82,.38,'main'+suffix)

def gear(x,z,r,name):
    pivot = (x,-.65,z)
    part('gear_'+name,pivot,(1,0,0),-88)
    y = -1.992+r
    tube(pivot,(x,-1.23,z),.088,'ivory')
    if level==0:
        tube((x,-.75,z),(x,-1.28,z),.104,'steel')
        tube((x,-1.15,z),(x,-1.26,z),.115,'ivory')
        if name=='nose':
            for height,radius in [(-1.29,.078),(-1.44,.093)]:
                tube((x,height,z+.07),(x,height,z+.15),radius,'steel')
                tube((x,height,z+.15),(x,height,z+.155),radius*.86,'ivory')
            for side in (-1,1):
                tube((side*.12,-1.55,z),(side*.12,y,z),.049,'ivory')
                tube((side*.12,-1.55,z),(x,-1.51,z),.05,'ivory')
    if level<2 and name!='nose':
        tube((x,-.85,z),(x,-1.25,z),.118,'ivory')
        tube((x,-1.21,z),(x,-1.32,z),.126,'steel')
        tube((x,-1.32,z),(x,y,z),.091,'ivory')
        tube((x,-1.32,z),(x,-1.27,z-.14),.054,'steel')
        tube((x,-1.27,z-.14),(x,-.86,z-.46),.055,'ivory')
        tube((x,-.85,z),(x,-.94,z+.41),.063,'ivory')
    tube((x,-1.05,z),(x,y,z),.059,'steel')
    tube((x,-.60,z+.47),(x,-1.29,z),.042,'steel')
    if level==0:
        tube((x,-.89,z+.28),(x,-1.24,z+.04),.048,'ivory')
        tube((x-.06,-.89,z+.28),(x+.06,-.89,z+.28),.046,'steel')
        tube((x+.08,-.72,z),(x+.08,-1.25,z),.014,'black')
    if level<2:
        tube((x,-1.06,z),(x,-1.2,z-.18),.034)
        tube((x,-1.2,z-.18),(x,y,z),.034)
    corners = np.arange(sides*2)*np.pi/sides
    tyre = [[(x+width,y+max(-r+.012,radius*np.cos(a)),z+radius*np.sin(a)) for a in corners]
            for width,radius in [(.12,r*.75),(.105,r*.94),(.07,r),(-.07,r),(-.105,r*.94),(-.12,r*.75)]]
    if level<2:
        grid(tyre[::-1],'rubber')
    tube((x-.12,y,z),(x+.12,y,z),r*(.76 if level<2 else 1),'rubber')
    if level<2:
        tube((x-.127,y,z),(x+.127,y,z),r*.62,'ivory')
        tube((x-.133,y,z),(x+.133,y,z),r*.33,'steel')
    if level<2:
        for sign in [-1,1]:
            tube((x+sign*.14,y,z),(x+sign*.15,y,z),r*.16,'black')
        for angle in np.arange(8)*np.pi/4:
            tube((x-.14,y+r*.48*np.cos(angle),z+r*.48*np.sin(angle)),
                 (x+.14,y+r*.48*np.cos(angle),z+r*.48*np.sin(angle)),.019,'black',5)
    part('loc_wheel_'+name,(x,-1.98,z))
    sign = 1 if x>=0 else -1
    height = -.60 if name=='nose' else -.63
    if name!='nose':
        x -= sign*.24
    part('door_'+name,(x-sign*.19,height,z),(0,0,1),-85*sign)
    box(x,height,z,.19,.018,.38)
    if level==0:
        for dz in [-.29,-.10,.10,.29]:
            box(x,height+.025,z+dz,.17,.011,.014,'ivory')
    if name=='nose':
        part('loc_tow',(0,-1.49,z+.14))

def export():
    global nodes,groups,sides
    nodes,groups = [],[]
    sides = [18,9,5][level]
    body()
    for s in [-1,1]:
        side(s)
    gear(0,5.25,.26,'nose')
    write_glb(OUT/f'f15_lod{level}.glb')

def write_glb(path):
    data = bytearray()
    mats = ['skin','plain']+list(MATERIAL.values())
    scene = dict(asset=dict(version='2.0'),scene=0,scenes=[dict(nodes=[i for i in range(len(nodes)) if not any(i in n.get('children',[]) for n in nodes)])],nodes=nodes,
                 materials=[dict(name=m) for m in mats],meshes=[],accessors=[],bufferViews=[])
    def accessor(values,kind):
        values = np.asarray(values,dtype='<u2' if kind=='SCALAR' else '<f4')
        item = dict(bufferView=len(scene['bufferViews']),componentType=5123 if kind=='SCALAR' else 5126,
                    count=len(values),type=kind)
        if kind=='VEC3':
            item.update(min=values.min(0).tolist(),max=values.max(0).tolist())
        scene['bufferViews'].append(dict(buffer=0,byteOffset=len(data),byteLength=values.nbytes))
        data.extend(values.tobytes())
        data.extend(bytes(-len(data)%4))
        scene['accessors'].append(item)
        return len(scene['accessors'])-1
    total = 0
    for n,group in zip(nodes,groups):
        n['translation'][0] *= -1
        if 'extras' in n:
            axis = n['extras']['axis']
            n['extras']['axis'] = [axis[0],-axis[1],-axis[2]]
        if not group:
            continue
        primitives = []
        n['mesh'] = len(scene['meshes'])
        scene['meshes'].append(dict(primitives=primitives))
        for mat,items in group.items():
            pos,norm,uv,faces = zip(*items)
            indices = np.concatenate([f+offset for f,offset in zip(faces,np.cumsum([0]+list(map(len,pos))))]).flatten()
            total += len(indices)//3
            attrs = dict(POSITION=accessor(np.concatenate(pos),'VEC3'),NORMAL=accessor(np.concatenate(norm),'VEC3'),
                         TEXCOORD_0=accessor(np.concatenate(uv),'VEC2'))
            primitives.append(dict(attributes=attrs,indices=accessor(indices,'SCALAR'),material=mats.index(mat)))
    scene['buffers'] = [dict(byteLength=len(data))]
    header = json.dumps(scene,separators=(',',':')).encode()
    header += b' '*(-len(header)%4)
    result = struct.pack('<4sIII4s',b'glTF',2,28+len(header)+len(data),len(header),b'JSON')+header
    result += struct.pack('<I4s',len(data),b'BIN\0')+data
    print(level,total,len(result))
    path.write_bytes(result)

if __name__=='__main__':
    if 'paint' not in sys.argv:
        for level in range(3):
            export()
    paint()
