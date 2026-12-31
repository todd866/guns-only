"""Street grids and individual stops on the graded coast. Coordinates here are metres."""
from collections import Counter
import struct

import numpy as np
from scipy import ndimage as nd
from scipy.spatial import cKDTree

from fetch import root

out = root / "out"
main = np.load(out / "main.npz")
route = main["xy"] * 1000
field = np.load(out / "field.npz")
middle = field["middle"] * 1000
rng = np.random.default_rng(42)
streets, buildings, lots, views = [], [], [], []
approaches = []
height = np.load(out / "heights.npy")
a, b, c, d = height[:-1,:-1], height[:-1,1:], height[1:,:-1], height[1:,1:]
# Both triangles of a terrain cell, with allowance for the packed height steps.
slope = np.maximum(np.hypot(a-b, a-c), np.hypot(d-b, d-c))
dry = np.minimum.reduce([a,b,c,d]) > 0.5

shore = nd.distance_transform_edt(height > 0)[:-1,:-1] * 30
beach = (shore < 145) & (np.minimum.reduce([a,b,c,d]) < 12.5)
usable = dry & ~beach & (np.load(root / "dunes.npy")[:-1,:-1] <= .3)


flat = usable & (slope < 2.85)
hills = usable & (slope < 5.75)

def samples(p, q, step=2):
    return np.linspace(p, q, 1 + int(np.ceil(np.linalg.norm(q-p)/step)))


def highway():
    for name in ("main", "inland", "south"):
        line = np.load(out / f"{name}.npz")["xy"] * 1000
        for p, q in zip(line, line[1:]):
            yield samples(p, q)
    yield samples(*field["drive"] * 1000)


roads = cKDTree(np.concatenate(list(highway())))


def cells(points):
    return tuple(np.floor((points[:,::-1]+61440)/30).astype(int).T)


def clear(points, margin, terrain=flat):
    return (terrain[cells(points)].all() and
            np.linalg.norm(np.maximum(abs(points-middle)-[30,80],0),axis=1).min() > 262 and
            roads.query(points, distance_upper_bound=margin)[0].min() >= margin)


def snapped(p):
    return np.rint(p*4)/4


def direction(p):
    return np.degrees(np.arctan2(*p))


def view(name, p, toward, pitch=2):
    views.append((name,*p,direction(toward-p),pitch))


def box(p, along, length, width, tall, kind, lot=False, terrain=flat):
    p = snapped(p)
    side = np.array([-along[1],along[0]])
    corners = np.array([p+along*x*length/2+side*y*width/2 for x,y in
                        [(-1,-1),(1,-1),(1,1),(-1,1)]])
    edge = np.concatenate([samples(q,r) for q,r in zip(corners,np.roll(corners,1,axis=0))])
    if not clear(np.vstack([edge,p]),16,terrain):
        return False
    if lot:
        lots.append((p, corners[[0,1,2,0,2,3]]))
    else:
        buildings.append((p, direction(along), length, width, tall, kind))
    return True


def near(p, along, length, width, tall, kind, reach=300):
    """The same, at the closest place to p that is dry, flat, off the roads and clear of its neighbours."""
    steps = np.arange(-reach, reach+1, 10)
    offsets = np.stack(np.meshgrid(steps, steps), -1).reshape(-1,2)
    centres = np.array([b[0] for b in buildings])
    radii = np.array([np.hypot(b[2],b[3]) for b in buildings])
    for offset in offsets[np.argsort(np.hypot(*offsets.T), kind="stable")]:
        q = np.array(p)+offset
        apart = (np.linalg.norm(centres-q,axis=1)-(radii+np.hypot(length,width))/2).min()
        if apart > 2 and box(q,along,length,width,tall,kind):
            print("near", p, "moved", np.hypot(*offset).round(), "m")
            return
    raise ValueError(f"no room near {p}")


def park(p, along, length, width):
    return box(p,along,length,width,1,1,True)


def stop(i, name, kind):
    k = main["stops"][i]
    if name == 'cliff':
        # The lip of the bluff is beyond the graded shoulder here.
        j = k+19
        along = route[j-1]-route[j+1]
        along /= np.linalg.norm(along)
        sea = np.array([-along[1],along[0]])
        p = route[j]+sea*46
        if not box(p,along,20,17,6,kind):
            raise ValueError(name)
        streets.append((snapped(route[j]),snapped(p-sea*14),6))
        view(name+'-street',route[j]-along*26,p,1)
        view(name+'-skyline',p+sea*49+along*23,p,-20)
        view(name+'-dusk',p+sea*23-along*12,p,-3)
        return
    for j in sorted(range(k-25,k+26),key=lambda j: abs(j-k)):
        along = route[j+1]-route[j-1]
        along /= np.linalg.norm(along)
        for side in [1,-1]:
            across = np.array([-along[1],along[0]])*side
            p = route[j]+across*24
            if park(p,along,24,12):
                if box(p+along*23,along,16,11,7,kind):
                    view(name+"-street",route[j-1],p,1)
                    view(name+"-skyline",route[j-60],p,0)
                    return
                lots.pop()
    raise ValueError(name)


def district(i, name, offset, depth):
    """Connect successive cross streets to the surveyed road, keeping its bends and stops."""
    k = main["stops"][i]+offset
    vegas = i == 12
    hill = i == 9
    terrain = hills if hill or i in (5,6,11) else flat
    small = i in (4,13)
    blocks = 10 if vegas else 13
    approaches.append(route[k-55:k+56])
    if small:
        # A village: no two gardens alike, a gap here and there, and the houses by the water on piles.
        for j in range(k-15,k+16):
            along = route[j+1]-route[j-1]
            along /= np.linalg.norm(along)
            side = np.array([-along[1],along[0]])
            for hand in (-1,1):
                for u in (-11,11):
                    for back in (0,38):
                        if rng.random() < (.14 if back==0 else .45):
                            continue
                        p = route[j]+along*(u+rng.uniform(-3,3))+side*hand*(22+back+rng.uniform(0,9))
                        turn = rng.normal(0,.10)+(np.pi/2 if rng.random()<.3 else 0)
                        facing = along*np.cos(turn)+side*np.sin(turn)
                        wet = i==4 and shore[cells(p[None,:])][0] < 170
                        box(p,facing,rng.uniform(10,15),rng.uniform(8,11),6 if wet else rng.choice([5,5,6,7]),5 if wet else 0)
        view(name+'-street',route[k],route[k+2],1)
        view(name+'-skyline',route[k-51],route[k],1)
        return
    start = len(buildings)
    towers = 0
    climbs = []
    for hand in (-1,1):
        rows = {}
        for n in range(-blocks,blocks+1):
            j = k+n*3
            p = route[j]
            along = route[j+1]-route[j-1]
            along /= np.linalg.norm(along)
            side = hand*np.array([-along[1],along[0]])
            nodes = [snapped(p)]
            for r in range(1,depth+1):
                q = snapped(p+side*r*100)
                line = samples(nodes[-1],q)
                if not clear(line[8:] if r==1 else line,14,terrain):
                    break
                if hill and n > -blocks:
                    # At a bend two spokes can converge and leave no room for a frontage.
                    previous = rows[n-1]
                    if len(previous)>r and min(np.linalg.norm(q-previous[r]),np.linalg.norm(nodes[-1]-previous[r-1])) < 52:
                        break
                streets.append((nodes[-1],q,7))
                if hill:
                    ends = np.array([nodes[-1],q])
                    elevations = nd.map_coordinates(height,((ends[:,::-1]+61440)/30).T,order=1)
                    if elevations[0] > elevations[1]:
                        ends = ends[::-1]
                    climbs.append((abs(np.diff(elevations)[0]),ends))
                    # Face the climb on both sides, leaving the corners for the other street.
                    for sign in (-1,1):
                        block = n if sign==hand else n-1
                        if hand == 1 and r in (2,3) and -5 <= block < 0:
                            continue
                        axis = (q-nodes[-1])/np.linalg.norm(q-nodes[-1])
                        inward = sign*np.array([axis[1],-axis[0]])
                        for d in range(52 if r==1 and abs(block+.5)<5 else 20,84,8):
                            pos = nodes[-1]+axis*d+inward*15
                            box(pos,axis*sign,7.5,14,9,0,terrain=hills)
                nodes.append(q)
            rows[n] = nodes
        for n in range(-blocks,blocks):
            left,right = rows[n],rows[n+1]
            for r in range(max(1,min(len(left),len(right))-1)):
                p,q = left[r],right[r]
                if len(left)>r+1 and len(right)>r+1:
                    a,b = left[r+1],right[r+1]
                    if clear(samples(a,b),14,terrain):
                        # Behind the hotels it is wide, with cars along the kerbs.
                        streets.append((a,b,18 if vegas and r==0 else 7))
                    elif r:
                        continue
                along = q-p
                length = np.linalg.norm(along)
                along /= length
                side = hand*np.array([-along[1],along[0]])
                centre = (p+q)*.5
                core = abs(n+.5)<5
                if r==0:
                    for u in (-.27,.0,.27):
                        pole = centre+along*u*length+side*(11 if vegas else 6)
                        if (flat[cells(pole[None,:])].all() and roads.query(pole)[0] > (10 if vegas else 5)
                                and np.linalg.norm(np.maximum(abs(pole-middle)-[30,80],0)) > 262):
                            kind = 10 if i in (11,12) and u==0 else 9
                            buildings.append((snapped(pole),direction(along),.5,.5,8,kind))
                if vegas and r==0 and abs(n+.5)<4:
                    if n == 2 and hand == -1:
                        box(centre+side*55,along,74,16,82,8)
                        continue
                    if box(centre+side*54,along,78,62,4*rng.integers(10,24),7):
                        park(centre+side*18,along,64,3)
                    continue
                if hill and hand == 1 and r in (1,2) and -5 <= n < 0:
                    for u in (-20,20):
                        for v in (28,72):
                            towers += box(centre+along*u+side*v,along,25,24,rng.integers(45,115),4)
                    continue
                if not hill and not vegas and r in (1,2) and abs(n+.5)<4 and (i!=11 or hand==1) and towers<48:
                    for u in (-21,21):
                        for v in (28,72):
                            tall = min(122, 42+int(70/(1+abs(n+.5)))+rng.integers(-9,10))
                            kind = 8 if i in (6,9) and n==0 and r==1 and u==21 and v==28 and hand==1 else 4
                            if towers>=48: continue
                            towers += box(centre+along*u+side*v,along,rng.integers(21,32),rng.integers(21,33),tall,kind)
                    continue
                if i in (5,6,11) and r == 0 and len(left) == 1 and len(right) == 1:
                    for offset in (125,225,325,425):
                        for u in (-26,0,26):
                            box(centre+along*u+side*offset,along,21,19,12,1)
                for v in (24,76):
                    shop = r==0 and v==24 and core and not small
                    if shop:
                        park(centre+side*50,along,74,20)
                    elif v==76 and r==0 and core and not hill and i not in (5,6,11):
                        continue
                    if r==0 and v==24 and abs(n+.5)==7.5:
                        box(centre+side*29,along,33,18,5,2)
                        park(centre+side*52,along,66,15)
                        continue
                    if hill and not shop:
                        count = int((length-52)//8)
                        for u in range(count):
                            pos = centre+along*((u+.5-count/2)*8)+side*v
                            front = -side if v==24 else side
                            axis = along if front[0]*along[1]-front[1]*along[0]>0 else -along
                            box(pos,axis,7.5,14,9,0,terrain=hills)
                        continue
                    count = 7
                    pitch = (length-24)/count
                    if pitch<7:
                        continue
                    for u in range(count):
                        if not core and rng.random()<max(0,(abs(n+.5)-7)/7):
                            continue
                        width = pitch-.5 if shop or i==9 else pitch-3
                        floors = rng.integers(2,6) if shop or (core and r<3 and i!=11) else rng.integers(1,3)
                        if shop and u in (1,4,6):
                            floors = rng.integers(6,11)
                        kind = 1 if shop or floors>2 else 5 if i==4 else 0
                        # A house is measured to its ridge: less than five metres is a roof lying on the grass.
                        tall = 5+(floors-1)*2 if kind==0 else 3*floors
                        box(centre+along*((u+.5-count/2)*pitch)+side*v,along,width,14,tall,kind)
    if i == 5:
        inland = np.load(out / "inland.npz")["xy"]*1000
        near_city = np.flatnonzero(np.linalg.norm(inland-route[k],axis=1)<750)
        for j in near_city[1:-1:3]:
            axis = inland[j+1]-inland[j-1]
            axis /= np.linalg.norm(axis)
            side = np.array([-axis[1],axis[0]])
            for hand in (-1,1):
                origin = snapped(inland[j])
                for v in range(100,401,100):
                    end = snapped(inland[j]+side*v*hand)
                    if not clear(samples(origin,end)[8:] if v==100 else samples(origin,end),14,hills):
                        break
                    streets.append((origin,end,7))
                    origin = end
        for j in near_city[1:-1]:
            axis = inland[j+1]-inland[j-1]
            axis /= np.linalg.norm(axis)
            side = np.array([-axis[1],axis[0]])
            for hand in (-1,1):
                for v in (30,60,90,120,150,180,210,240,270,300,330,360):
                    box(inland[j]+side*v*hand,axis,24,18,12,1)
    print(name,len(buildings)-start,towers)
    for suffix,j in [('street',k),('in',k-blocks*3-10),('skyline',k-51),('above',k-6)]:
        if hill and suffix == 'street':
            _, (p,q) = max(climbs,key=lambda climb: climb[0])
            view(name+'-street',p+(q-p)*.08,q,7)
            continue
        if hill and suffix == 'above':
            view(name+'-above',route[k-15],route[k-14],-44)
            continue
        view(name+'-'+suffix,route[j],route[j+2] if suffix=='street' else route[k],-38 if suffix=='above' else 1)


def stations():
    """A pull-through lane and a separate solid for each piece at road level."""
    for index,leg in enumerate((0,1,5,8,10,12),1):
        first,last = main['stops'][leg:leg+2]
        candidates = sorted(range(first+90,last-90),key=lambda j: abs(j-(first+last)/2))
        for j in candidates:
            if any(a-4 <= j <= b+4 for a,b in main['bridges']):
                continue
            p = route[j]
            along = route[j+1]-route[j-1]
            along /= np.linalg.norm(along)
            if np.linalg.norm(route[j+1]+route[j-1]-2*p)>1:
                continue
            for sign in (-1,1):
                side = sign*np.array([-along[1],along[0]])
                lane = p+side*24
                island = p+side*30
                shop = p+side*44
                ends = snapped(lane+np.array([-18,18])[:,None]*along)
                back = snapped(ends+side*12)
                points = np.vstack([samples(back[0],back[1]),samples(ends[0],ends[1]),samples(ends[0],route[j-1]),
                                    samples(ends[1],route[j+1]),shop,shop+along*6,shop-along*6,
                                    island+along*8,island-along*8])
                if not flat[cells(points)].all() or slope[cells(points)].max()>1.4:
                    continue
                if roads.query(np.array([*ends,shop,island]))[0].min()<20:
                    continue
                if np.linalg.norm(np.array([b[0] for b in buildings])-p,axis=1).min()<250:
                    continue
                start = len(buildings)
                if (box(shop,along,12,6,4,2) and
                    all(box(island+along*u,along,0.5,0.5,5,2) for u in (-7,7)) and
                    all(box(island+along*u,along,2,1.5,2.5,2) for u in (-2,2))):
                    streets.extend([(snapped(route[j-1]),ends[0],7),(ends[0],ends[1],7),
                                    (snapped(route[j+1]),ends[1],7),(ends[0],back[0],7),
                                    (back[0],back[1],7),(ends[1],back[1],7)])
                    view(f'station-{index}',lane-along*16,island,3)
                    break
                del buildings[start:]
            else:
                continue
            break
        else:
            raise ValueError(f'no station on leg {leg}')


def layout():
    for i,name,kind in [(1,'hatcher',5),(7,'dunes',8),(8,'redwood',0),(10,'cliff',3)]:
        stop(i,name,kind)
    for args in [(2,"anchorage",-54,15),(4,"passage",-9,1),(5,"vancouver",-8,6),
                 (6,"seattle",-11,7),(9,"francisco",-19,8),(11,"angeles",32,7),
                 (12,"vegas",-24,5),(13,"baja",-16,1)]:
        district(*args)
    stations()
    # The docks: each as near as the shore of the day allows to where it is meant to be.
    for p, along in [([-36405,36075],-1),([-18735,20685],1)]:
        near(p,np.array([along,0]),4,4,1,13)
    for p in [[-36370,36060],[-36370,36090]]:
        near(p,np.array([1,0]),18,18,12,6)


def setbacks():
    """Reject intersections at bends, including cross streets that turn back towards a block."""
    lines = np.concatenate([samples(p,q,1) for p,q,_ in streets])
    spare = np.concatenate([np.full(len(samples(p,q,1)),max(4,width/2+1)) for p,q,width in streets])
    street = cKDTree(lines)
    accepted = []
    bins = {}
    for row in buildings:
        p,heading,length,width,_,_ = row
        angle = np.radians(heading)
        along = np.array([np.sin(angle),np.cos(angle)])
        axes = np.array([along,[-along[1],along[0]]])
        half = np.array([length,width])/2
        radius = np.linalg.norm(half)
        near = street.query_ball_point(p,radius+11)
        if near and np.any(np.all(abs((lines[near]-p)@axes.T)<half+spare[near][:,None],axis=1)):
            continue
        key = np.floor(p/100).astype(int)
        nearby = [other for x in range(key[0]-1,key[0]+2) for y in range(key[1]-1,key[1]+2)
                  for other in bins.get((x,y),())]
        for q,other_axes,other_half in nearby:
            if np.linalg.norm(p-q)>radius+np.linalg.norm(other_half):
                continue
            directions = np.vstack([axes,other_axes])
            extent = abs(directions@axes.T)@half + abs(directions@other_axes.T)@other_half
            if np.all(abs(directions@(p-q))<extent+.25):
                break
        else:
            accepted.append(row)
            bins.setdefault(tuple(key),[]).append((p,axes,half))
    buildings[:] = accepted


def halves(values):
    words = np.asarray(values).astype('<u2')
    return (words & 255).astype('u1').tobytes() + (words >> 8).astype('u1').tobytes()


def write(pack, compress):
    setbacks()
    def square(row):
        x,y = ((row[0]+61440)//3840).astype(int)
        return x+y*32
    buildings.sort(key=square)
    counts = Counter(map(square,buildings))
    body = np.array([counts[i] for i in range(1024)],'<u4').tobytes()
    positions = np.array([((row[0]+61440)%3840)*16 for row in buildings])
    columns = np.array([row[1:] for row in buildings]).T
    body += halves(positions[:,0])+halves(positions[:,1])
    body += halves(np.rint(columns[0]*65536/180)%65536)
    body += halves(columns[1]*4)+halves(columns[2]*4)
    body += (columns[3]*2).astype('u1').tobytes()+columns[4].astype('u1').tobytes()
    body += bytes(len(lots))+np.full(len(lots),2,'<u2').tobytes()
    body += np.array([p*4 for p,_ in lots],'<i4').T.tobytes()
    corners = np.concatenate([np.rint((q-p)*4) for p,q in lots])
    body += halves(corners[:,0])+halves(corners[:,1])
    header = struct.pack('<8s7I',b'GOTOWNS1',1,len(buildings),len(lots),len(corners),0,len(body),0)
    (pack/'pacific.gwt').write_bytes(header+compress(body))


if __name__ == '__main__':
    layout()
    for name,x,z,heading,pitch in views:
        eye = "280." if name == "francisco-above" else "300." if name.endswith("-above") else "1.6"
        print(f'    view("pacific-{name}", Time::Noon, ({x:.2f}, {z:.2f}, Ground({eye})), {heading:.2f}, {pitch:.1f}, 0.0),')
