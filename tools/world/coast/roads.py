from land import *

def read(h, xy):
    return nd.map_coordinates(h, ((xy[:,::-1]+61.44)/.03).T, order=1)

def corridor(h, a, b, wet):
    # The cheapest way over the ground on a grid of 240 m, in sixteen directions: length, and dearer as it steepens.
    # A bridge costs `wet` times a road.
    from scipy.sparse import coo_matrix
    from scipy.sparse.csgraph import dijkstra
    low = np.floor((np.minimum(a,b)-9+61.44)/.24).astype(int).clip(0,511)
    top = np.ceil((np.maximum(a,b)+9+61.44)/.24).astype(int).clip(0,511)
    z = h[low[1]:top[1],low[0]:top[0]]
    rows,cols = z.shape
    beach = (z > 0) & (nd.minimum_filter(z,3) <= 0)
    index = np.arange(rows*cols).reshape(rows,cols)
    out,into,cost = [],[],[]
    for dn,de in [(0,1),(1,0),(1,1),(1,-1),(1,2),(2,1),(1,-2),(2,-1)]:
        here = np.s_[:rows-dn, max(0,-de):cols-max(0,de)]
        there = np.s_[dn:, max(0,de):cols-max(0,-de)]
        length = np.hypot(dn,de)*.24
        steep = abs(z[there]-z[here])/length/1000
        water = np.minimum(z[here],z[there]) <= 0
        # A road by the sea is worth a detour. A bridge does not start from a cliff.
        price = np.where(water,wet,np.where(beach[here]&beach[there],.6,1))+(steep/.06)**2
        out.append(index[here].ravel()); into.append(index[there].ravel())
        cost.append((length*price).ravel())
    out,into,cost = map(np.concatenate,(out,into,cost))
    graph = coo_matrix((cost,(out,into)),shape=(z.size,z.size)).tocsr()
    first,last = [np.rint((p+61.44)/.24).astype(int)-low for p in (a,b)]
    first,last = index[first[1],first[0]],index[last[1],last[0]]
    _,before = dijkstra(graph,directed=False,indices=first,return_predecessors=True)
    path = [last]
    while path[-1] != first:
        path.append(before[path[-1]])
    path = np.array(path[::-1])
    xy = (np.stack([path%cols,path//cols],-1)+low)*.24-61.44
    xy[0],xy[-1] = a,b
    return xy.astype(float)

def route(h, points, ferry=None, strait=None):
    ground = nd.gaussian_filter(h,9)
    ground[nd.minimum_filter(h,5) <= 0] = 0
    ground = ground[::8,::8]
    path = []
    ends = [0]
    for leg,(a,b) in enumerate(zip(points,points[1:])):
        xy = corridor(ground,a,b,.7 if leg == ferry else 1.1 if leg == strait else 7)
        run = np.r_[0,np.cumsum(np.linalg.norm(np.diff(xy,axis=0),axis=1))]
        even = np.linspace(0,run[-1],int(run[-1]/.04)+1)
        xy = np.stack([np.interp(even,run,v) for v in xy.T],-1)
        # Round the corners of the grid, and leave the ends where they are.
        line = xy[0]+(xy[-1]-xy[0])*(even/run[-1])[:,None]
        xy = line+nd.gaussian_filter1d(np.pad(xy-line,((60,60),(0,0)),'reflect',reflect_type='odd'),9,axis=0)[60:-60]
        path.extend(xy[:-1])
        ends.append(len(path))
    xy = np.array(path+[points[-1]])
    distance = np.r_[0,np.cumsum(np.linalg.norm(np.diff(xy,axis=0),axis=1))]
    z = nd.gaussian_filter1d(read(h,xy),9).astype(float)
    # Bridges, but for the crossing with the ferry: the wider the water, the higher. The ramps take half of it.
    bridges = []
    for a,b in np.flatnonzero(np.diff(np.r_[False,read(h,xy)<=0,False])).reshape(-1,2):
        if ferry is None or not ends[ferry] <= a < ends[ferry+1]:
            z[max(a-3,0):b+3] = np.clip(20+70*(b-a)*.04,20,95)
            bridges.append((max(a-1,0),min(b,len(xy)-1)))
    # Between the highest road under the ground and the lowest over it, neither steeper than 65 m in a kilometre.
    def lower(values):
        left = np.minimum.accumulate(values-65*distance)+65*distance
        right = np.minimum.accumulate((values+65*distance)[::-1])[::-1]-65*distance
        return np.minimum(left,right)
    deck = (lower(z)-lower(-z))/2
    deck = nd.gaussian_filter1d(deck,4)
    for a,b in bridges:
        deck[a:b+1] = np.linspace(deck[a],deck[b],b-a+1)
        print(f'bridge of {(b-a)*40} m, {deck[a]:.0f} to {deck[b]:.0f} m high')
    for i,(a,b) in enumerate(zip(ends,ends[1:])):
        grade = np.max(abs(np.diff(deck[a:b+1])/np.diff(distance[a:b+1])))/10
        off = abs(read(h,xy[a:b])-deck[a:b])
        print(f'leg {i}: {(distance[b]-distance[a])*.75:.1f} min, steepest {grade:.1f} %, off the ground by {off.max():.0f} m, '
              f'over 12 m for {np.sum(off>12)*.04:.1f} km, over water {np.sum(read(h,xy[a:b])<=0)*.04:.1f} km')
    return xy,deck,ends,distance,bridges

def ashore(h, point, seaside=False):
    # The flattest dry spot near a stop, and by the water if it is known for that.
    side = np.arange(-3.6,3.61,.12) if seaside else np.arange(-2.4,2.41,.12)
    e,n = np.meshgrid(side,side)
    spots = point+np.stack([e,n],-1).reshape(-1,2)
    around = np.stack([read(h,spots+[.45*np.cos(t),.45*np.sin(t)]) for t in np.arange(8)*np.pi/4])
    wide = np.stack([read(h,spots+[.8*np.cos(t),.8*np.sin(t)]) for t in np.arange(8)*np.pi/4])
    return spots[np.argmin(around.max(0)-around.min(0)+40*np.hypot(*(spots-point).T)+1e4*(around.min(0)<=0)+300*seaside*(wide.min(0)>0))]

def grade(h,xy,deck):
    # Bend the land to the road: the deeper it would have to cut, the wider the valley or the pass. Near it the
    # ground is level with it. Water under a bridge stays water.
    from scipy.spatial import cKDTree
    tree = cKDTree(xy)
    lift = nd.gaussian_filter1d(deck-read(h,xy),6)
    room = nd.maximum_filter1d(np.clip(abs(lift)/420+.1,.1,1.8),75)
    room = nd.gaussian_filter1d(room,40)
    for start in range(0,len(axis),128):
        rows = axis[start:start+128]
        cols = np.flatnonzero((axis>=xy[:,0].min()-2)&(axis<=xy[:,0].max()+2))
        x,y = np.meshgrid(axis[cols],rows)
        # A mean over the nearest pieces of road, or the land would crease halfway between two bends.
        dist,index = tree.query(np.stack([x,y],axis=-1),k=24,distance_upper_bound=1.9)
        known = np.isfinite(dist)
        index = np.where(known,index,0)
        near = dist[...,0]
        weight = np.where(known,1/(np.where(known,dist,1)+.03)**3,0)
        whole = np.maximum(weight.sum(-1),1e-9)
        block = h[start:start+128,cols]
        mask = known[...,0] & (block>0)
        wide,rise,level = [(weight*v[index]).sum(-1)/whole for v in (room,lift,deck)]
        bent = block+rise*smooth(1-near/wide)
        # Level past the nearest nodes of the ground on both sides, or a wall would cut through the road.
        bent = blend(bent,level,smooth((.12-near)/.065))
        block[mask] = bent[mask]
        h[start:start+128,cols] = block

def settle(h, step=50):
    # Nothing is steeper than 50 m from one node to the next, 30 m on.
    for _ in range(2):
        rise = np.arange(len(h),dtype='f')*step
        for _ in range(2):
            h = np.minimum.accumulate(h-rise[:,None],axis=0)+rise[:,None]
            h = h[::-1]
        h = h.T
    return np.ascontiguousarray(h)

# The field for the small buggies outside Las Vegas, 60 m by 160 m, in km: its middle, and where they start, facing
# north, 55 m south of that. `drive` joins it to the stop.
def field(stop):
    middle = stop+[0,.215]
    return dict(middle=middle,start=middle-[0,.055],drive=np.array([stop,middle-[0,.08]]),half=np.array([.03,.08]))

def level(h, stop, pad, height):
    # Level from the road to the far end and 35 m round it, and then 150 m of shoulder.
    low,top = np.minimum(stop,pad['middle']-pad['half']),pad['middle']+pad['half']
    low[0],top[0] = pad['middle'][0]-pad['half'][0],pad['middle'][0]+pad['half'][0]
    x,y = np.meshgrid(axis,axis)
    out = np.hypot(np.maximum(np.maximum(low[0]-x,x-top[0]),0),np.maximum(np.maximum(low[1]-y,y-top[1]),0))
    return blend(h,height,smooth((.185-out)/.15)).astype('f')

def build():
    h = np.load(root/'raw.npy')
    points = np.array([ashore(h,p,i in (3,10,13)) for i,p in enumerate(stations)])
    main = route(h,points,ferry=4,strait=8)
    south = route(h,points[[11,13]])
    alt = route(h,np.array([points[2],*(ashore(h,np.array(p)) for p in [(-28,41),(-16,37),(-10,29)]),points[5]]))
    xy,deck,ends,_,_ = main
    # Select the longest uninterrupted crossing inside the fjord leg.
    start,stop = ends[4:6]
    wet = read(h,xy[start:stop]) == 0
    bounds = np.flatnonzero(np.diff(np.r_[False,wet,False]))
    spans = bounds.reshape(-1,2)
    a,b = spans[np.argmax(np.diff(spans,axis=1))] + start
    assert b-a > 30
    deck[a:b] = 0
    print('ferry',a,b)
    land = h > 0
    grade(h,xy[:a],deck[:a])
    grade(h,xy[b:],deck[b:])
    grade(h,alt[0],alt[1])
    grade(h,south[0],south[1])
    pad = field(points[12])
    h = level(h,points[12],pad,deck[ends[12]])
    np.savez(out/'field.npz',height=deck[ends[12]],**pad)
    print('field: start at',np.rint(pad['start']*1000),f'm east and north, {deck[ends[12]]:.1f} m high')
    h = settle(h)
    for name,(line,z,stops,dist,bridges) in zip(('main','inland','south'),(main,alt,south)):
        np.savez(out/f'{name}.npz',xy=line,deck=z,stops=stops,km=dist,bridges=np.array(bridges).reshape(-1,2),
                 ferry=[a,b] if name=='main' else [])
    h[land] = np.maximum(h[land],1.5)
    # Beyond the square the land goes on as its own reflection. Too far off for anybody to tell.
    far = np.pad(h[::16,::16],384,'symmetric')[:1024,:1024]
    e,n = np.meshgrid((np.arange(1024)-512)*.48,(np.arange(1024)-512)*.48)
    outside = np.maximum(abs(e),abs(n)) > 61.2
    far = np.where(outside,far*smooth(((e+n)/np.sqrt(2)+16)/8),far).astype('f')
    np.save(out/'far.npy',far)
    assert h.shape == (4096,4096) and np.isfinite(h).all()
    for difference in (np.diff(h,axis=0),np.diff(h,axis=1)):
        worst = np.unravel_index(abs(difference).argmax(),difference.shape)
        print(f'steepest step {abs(difference).max():.0f} m, at {axis[worst[1]]:.1f}, {axis[worst[0]]:.1f} km')
    np.save(out/'heights.npy',h)
    return h,main,alt,south

if __name__ == '__main__':
    build()
