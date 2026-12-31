import numpy as np
import rasterio
from scipy import ndimage as nd
from PIL import Image, ImageDraw, ImageFont
from fetch import places, root

out = root / "out"
out.mkdir(exist_ok=True)
axis = np.arange(4096, dtype='f') * .03 - 61.44
stations = np.array([p[4:6] for p in places])
tiles = []
for path in sorted(root.glob("Copernicus*.tif")):
    with rasterio.open(path) as src:
        tiles.append((src.bounds, src.read(1)))

def sample(lat, lon, east, north):
    east, north = np.broadcast_arrays(east,north)
    y = lat + north / 111.2
    x = lon + east / (111.2 * np.cos(np.radians(lat)))
    result = np.zeros(np.broadcast_shapes(x.shape, y.shape), 'f')
    for bounds, data in tiles:
        if bounds.left > x.max() or bounds.right < x.min() or bounds.top < y.min() or bounds.bottom > y.max():
            continue
        row = (bounds.top - y) * 1200 - .5
        col = (x - bounds.left) * data.shape[1] - .5
        valid = (row >= -.5) & (row < 1199.5) & (col >= -.5) & (col < data.shape[1]-.5)
        result[valid] = nd.map_coordinates(data, [row[valid], col[valid]], order=1, mode='nearest')
    return result

def smooth(t):
    t = np.clip(t, 0, 1)
    return t*t*(3-2*t)

def blend(a, b, weight):
    return a + (b-a)*weight

def strip():
    # Alongshore and cross-shore coordinates in km. Keep the central
    # valley open and move the mountains closer to the water in the north.
    s = np.arange(-90, 90.01, .06)
    d = np.arange(-90, 90.01, .06)
    indices = [0,1,2,3,4,5,6,7,8,9,10,11,13]
    sites = stations[indices]
    knots = (sites[:,0]-sites[:,1]) / np.sqrt(2)
    offsets = (sites[:,0]+sites[:,1]) / np.sqrt(2)
    center = np.interp(s, knots, offsets)
    climate = nd.gaussian_filter1d(np.interp(s, knots, [places[i][-1] for i in indices]), 50)
    ground = np.zeros((len(d),len(s)), 'f')
    for j,i in enumerate(indices):
        _,lat,lon,*_ = places[i]
        columns = np.flatnonzero((s >= (knots[j-1] if j else -91)) &
                                 (s <= (knots[j+1] if j+1<len(knots) else 91)))
        along = (s[columns]-knots[j])[None,:]
        across = d[:,None]-center[columns]
        # Rotate the survey into the coastal frame. Sample successive
        # slices of the hinterland for the low relief and the ridges.
        angle = np.radians([90,0,0,90,0,90,0,0,0,0,0,90,0,0][i])
        span = 16*np.tanh(across/18)
        u = span*np.cos(angle) - along*np.sin(angle)
        v = span*np.sin(angle) + along*np.cos(angle)
        # Use an interior swath for the link where a survey ends at a tile edge.
        if i == 0:
            u = 9*np.tanh(u/10)
        if i == 3:
            u -= 9
        if i == 11:
            v += 13
        if i == 13:
            v = np.maximum(v,-15)
        relief = sample(lat,lon,u,v)
        weight = smooth(np.interp(s[columns],knots,np.eye(len(knots))[j]))
        ground[:,columns] += relief*weight
    # How far seaward of a stop the shore runs. San Francisco lies behind it, so that its strait opens on the ocean.
    # South of the city the shore swings out again, or its peninsula would be an island.
    coast = center - np.interp(s, [knots[8],knots[9],knots[9]+6.5,knots[10]], [2,-4,7,2])
    inland = d[:,None]-coast
    low = nd.gaussian_filter(ground, 13)
    ground = blend(low,ground,.8)
    ground += np.clip(inland*17,0,180)
    ground -= 210*np.exp(-((inland-7)/3)**2)
    ground += 300*smooth((inland-14)/15)
    # Back ranges use the next belt of real ridges, with a different
    # orientation and a gradual change of scale toward the horizon.
    back = sample(46.52,-121.55, .46*s[None,:], .48*d[:,None])
    ground = blend(ground,back+200,smooth((inland-12)/16))
    return ground, climate, coast

def noise(wavelength, seed):
    # Smooth and even, between about -1 and 1, over the whole square.
    size = int(122.88/wavelength)+4
    grid = np.random.default_rng(seed).normal(0,.62,(size,size))
    at = np.arange(1024)*.12/wavelength+1
    coarse = nd.map_coordinates(grid,np.meshgrid(at,at,indexing='ij'),order=3).astype('f')
    full = np.arange(4096)/4
    return nd.map_coordinates(coarse,np.meshgrid(full,full,indexing='ij'),order=1,mode='nearest')

def shore_distance(land):
    # Kilometres to the nearest shore, below zero at sea.
    if land.all() or not land.any():
        return np.full(land.shape,6. if land.all() else -6.,'f')
    return ((nd.distance_transform_edt(land)-nd.distance_transform_edt(~land))*.03).astype('f')

def terrain():
    strip_height, climates, coast = strip()
    h = np.empty((4096,4096),'f')
    c = np.empty_like(h)
    shore = np.empty_like(h)
    steps = np.arange(len(climates))
    south = steps*.06-90
    # Fjords and islands in the north, a plainer shore in the south.
    rough = np.interp(south,[-75,-45,-25,-8,5,25,60],[.7,1.2,1.8,1.6,.9,.6,.6])
    bank = np.interp(south,[-40,0,20],[1.1,2.4,2.8])
    wide,mid,small,fine,least = noise(11,1),noise(5,2),noise(2.2,3),noise(1,4),noise(.45,5)
    ramp = np.empty_like(h)
    for start in range(0,4096,128):
        y = axis[start:start+128,None]
        x = axis[None,:]
        s = ((x-y)/np.sqrt(2)+90)/.06
        d = (x+y)/np.sqrt(2)
        span = slice(start,start+128)
        h[span] = nd.map_coordinates(strip_height,[(d+90)/.06,s],order=1)
        c[span] = np.interp(s,steps,climates)
        bays = 2.6*wide[span]+1.7*mid[span]+.95*small[span]+.42*fine[span]+.17*least[span]
        shore[span] = np.clip(d-np.interp(s,steps,coast)+bays*np.interp(s,steps,rough),-6,6)
        ramp[span] = np.interp(s,steps,bank)
    # Lay the real places in. Their shores are joined by the distance to them, not by height, so that one runs on
    # into the next. The edge of each wanders, so that nobody can see where it was.
    total = np.zeros_like(h)
    sums = [np.zeros_like(h) for _ in range(3)]
    edge = 1.9*mid+.8*small
    for _,lat,lon,size,e,n,zone in places:
        reach = size/2+6
        rows,cols = np.flatnonzero(abs(axis-n)<reach),np.flatnonzero(abs(axis-e)<reach)
        ix = np.ix_(rows,cols)
        x,y = np.meshgrid(axis[cols]-e,axis[rows]-n)
        r = np.hypot(x,y)
        w = (smooth((size/2+3.6-r-edge[ix])/5.2)*smooth((reach-r)/.8)).astype('f')
        survey = sample(lat,lon,x,y)
        for field,value in zip(sums,(survey,np.clip(shore_distance(survey>.2),-6,6),zone)):
            field[ix] += w*value
        total[ix] += w
    rest = np.clip(1-total,0,1)
    share = total+rest
    shore,c = (sums[1]+rest*shore)/share,(sums[2]+rest*c)/share
    h = (sums[0]+rest*(np.maximum(h,0)+5)*smooth((shore+.15)/ramp))/share
    # The volcano across the lowlands south-east of Seattle.
    x,y = np.meshgrid(axis-12,axis-13)
    r = np.hypot(x,y)
    near = r < 14
    peak = sample(46.852,-121.76,x[near],y[near])
    h[near] = blend(h[near],peak,smooth((11-r[near]-.7*edge[near])/7))
    # No wall by the sea is steeper than a fjord's, and in the north it stands behind a strip of flat shore.
    dry = np.maximum(shore,0)
    flat = .3*smooth((2.7-ramp)/1.2)
    limit = nd.gaussian_filter(2+25*dry+950*np.maximum(dry-flat,0),2.5)
    # Where the limit cuts a mountain down it would leave a plank. The mountain's own ribs and gullies go on over it.
    ribs = np.clip(h-nd.gaussian_filter(h,9),-110,110)*smooth((h-limit)/150)*smooth((limit-40)/220)
    h = np.minimum(h,limit)+.85*ribs
    h = nd.gaussian_filter(h,.9)
    # The Oregon dunes: ridges along the shore, gentle toward the sea and steep behind, some 370 m from one to the next and
    # up to 45 m high. The two sides meet in an edge that winds along the crest.
    _,_,_,_,e,n,_ = places[7]
    x,y = np.meshgrid(axis,axis)
    sand = smooth((5.5-np.hypot(x-e,y-n))/1.5)*smooth((shore-.1)/.12)*smooth((2.3-shore)/.7)
    # Each ridge winds, sinks to saddles and rises to horns, and carries smaller ones on its back.
    def dunes(wide,wind,crest):
        t = ((x+y)/np.sqrt(2)+wind)/wide % 1
        return np.where(t<crest,(t/crest)**1.3,((1-t)/(1-crest))**1.1)
    bend = nd.gaussian_filter(noise(.9,61),2)
    horn = np.clip(.78+.75*nd.gaussian_filter(noise(1.1,62),2)+.3*mid,.22,1.25)
    big = dunes(.40,.30*small+.13*bend,.72)*52*horn
    back = dunes(.16,.13*bend+.05*fine,.66)*9*np.clip(.6+noise(.5,63),0,1.2)
    h = blend(h,4+np.minimum(h,14)*.4+big+back,sand)
    np.save(root/'dunes.npy',sand.astype('f'))
    # Dredged harbour cuts are straight and 150 m wide. With no harbour round them they look like a mistake, so they close.
    _,_,_,_,e,n,_ = places[6]
    spot = np.ix_(abs(axis-n)<6,abs(axis-e)<6)
    disc = np.hypot(*np.ogrid[-4:5,-4:5]) < 4.3
    cut = nd.binary_closing(shore[spot]>0,disc) & (shore[spot]<=0)
    shore[spot] = np.where(cut,.05,shore[spot])
    h[spot] = np.where(cut,2.5,h[spot])
    # A small pool cut off from the sea is low ground. Behind the beach the flattest land lies well over the sea, or
    # the two flicker through each other from far off.
    parts,_ = nd.label(shore <= 0)
    pool = np.bincount(parts.ravel()) < 4000
    return np.where((shore <= 0) & ~pool[parts],0,np.maximum(h,1.5+4*smooth(shore/.7))).astype('f'),c.astype('f')

if __name__ == '__main__':
    heights, climate = terrain()
    np.save(root/'raw.npy',heights)
    np.save(root/'zones.npy',climate)
