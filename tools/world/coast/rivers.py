"""Drain the Pacific survey from the sea inwards, before the highway is cut."""
from heapq import heapify, heappop, heappush

import numpy as np
from scipy import ndimage as nd
from scipy.spatial import cKDTree

from fetch import root

out = root / 'out'


def drainage(height):
    """Priority flood. Each cell drains into the first neighbour to reach it.
    A slight rise breaks ties on flats and carries water over a basin's spillway.
    """
    side = len(height)
    sea = height == 0
    coast = sea & nd.binary_dilation(~sea)
    seen = sea.ravel().copy()
    parent = np.full(height.size, -1, dtype=np.int32)
    order = []
    queue = [(0., i) for i in np.flatnonzero(coast).tolist()]
    heapify(queue)
    z = height.ravel().tolist()
    while queue:
        level, i = heappop(queue)
        order.append(i)
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                j = i + dy*side + dx
                if not 0 <= j < len(z) or (i % side) + dx not in range(side) or seen[j]:
                    continue
                seen[j] = True
                parent[j] = i
                heappush(queue, (max(z[j], level + .1), j))
    area = np.ones(len(z), dtype=np.int32)
    for i in reversed(order):
        if parent[i] >= 0:
            area[parent[i]] += area[i]
    return parent, area


def streams():
    # 120 m catchments, with the low ground in each square deciding the course.
    raw = np.load(root / 'raw.npy')
    low = raw.reshape(1024, 4, 1024, 4).min((1, 3))
    parent, area = drainage(low)
    main = np.load(out / 'main.npz')
    road = cKDTree(main['xy'])
    # The largest tributary at each confluence.
    branch = np.full_like(parent, -1)
    children = np.flatnonzero(parent >= 0)
    children = children[np.argsort(area[children])]
    branch[parent[children]] = children
    for mouth in np.argsort(-area):
        if area[mouth] < 500:
            break
        if parent[mouth] != -1:
            continue
        path = [mouth]
        while branch[path[-1]] >= 0:
            path.append(branch[path[-1]])
        xy = (np.array(np.unravel_index(path, low.shape)).T[:, ::-1] + .375)*.12 - 61.44
        distance, nearest = road.query(xy)
        if distance.min() < .4:
            yield int(mouth), xy, area[mouth]



# Outlets on the 120 m grid. Keep the larger basins near the highway
# with room for a channel outside the districts and the desert.
OUTLETS = (853208, 525875, 789693, 400991, 386833, 206663)


def course(xy, height):
    """Follow the thalweg from the sea, smoothing the stair steps of the survey."""
    xy = xy * 1000
    start = np.rint((xy[0, ::-1] + 61440)/30).astype(int)
    y, x = start
    sea = np.argwhere(height[y-6:y+7, x-6:x+7] == 0) + start - 6
    xy[0] = sea[np.linalg.norm(sea-start, axis=1).argmin(), ::-1]*30 - 61440
    distance = np.r_[0, np.cumsum(np.linalg.norm(np.diff(xy, axis=0), axis=1))]
    along = np.linspace(0, distance[-1], int(distance[-1]/10)+1)
    line = np.stack([np.interp(along, distance, axis) for axis in xy.T], axis=1)
    line = nd.gaussian_filter1d(line, 4, axis=0)
    line[0] = xy[0]
    land = nd.map_coordinates(height, ((line[:, ::-1]+61440)/30).T, order=1)
    # A running minimum towards the mouth prevents a road embankment or
    # a ridge across a flat from damming the water upstream.
    fall = .001 * along
    level = np.minimum.accumulate((nd.gaussian_filter1d(land, 5)-fall-5)[::-1])[::-1]
    level = np.maximum(0, level) + fall
    level[0] = 0
    width = 60 - 50 * (along / along[-1])**.6
    assert np.all(np.diff(level) > 0) and level[0] == 0
    return line, level, width


# Main road indices of the dry abutments. The two crossings on the
# dunes leg share a catchment. These are survey indices, not new points.
SPANS = ((1120, 1128), (1362, 1370), (3082, 3097), (3175, 3182),
         (3436, 3446), (3986, 3994), (4619, 4628))


def paint(height, cover, green, climate, line, level, width, road):
    """Lay the channel on the same triangles that carry the car."""
    tree = cKDTree(line)
    low = np.maximum(0, np.floor((line.min(0)+61440-150)/30).astype(int))
    high = np.minimum(4096, np.ceil((line.max(0)+61440+150)/30).astype(int))
    x, y = np.meshgrid(*[np.arange(a,b) for a,b in zip(low,high)])
    points = np.stack((x,y), axis=-1)*30 - 61440
    distance, index = tree.query(points)
    half = width[index]/2
    # Keep every terrain triangle touched by the approach intact.
    protected = road.query(points)[0] < 52
    bed = level[index]
    bank = np.maximum(0, distance-half)
    land = height[y,x]
    # The low strip is level across the flow. Blend the two banks back
    # into the survey, keeping the sea at its original height.
    edge = np.clip((bank-20)/100, 0, 1)
    dry = (land > 0) & ~protected
    target = bed + np.maximum(0, bank-20)*.16
    height[y,x] = np.where(dry, target*(1-edge)+land*edge, land)
    strip = (bank < 55) & dry
    north = climate[y,x] < 1.5
    hills = climate[y,x] > 3.5
    cover[y[strip],x[strip]] = np.where(north[strip], 4, np.where(hills[strip], 2, 0))
    green[y[strip & hills],x[strip & hills]] = 14
    wet = (distance < half+15) & dry
    cover[y[wet],x[wet]] = 5


def channels(height):
    main = np.load(out / 'main.npz')
    xy_road = main['xy'] * 1000
    keep = np.ones(len(xy_road), dtype=bool)
    for a,b in SPANS:
        keep[a+1:b] = False
    road = cKDTree(xy_road[keep])
    for mouth, xy, area in streams():
        if mouth in OUTLETS:
            line, level, width = course(xy, height)
            # Leave headroom even at the lower end of a sloping crossing.
            distance, at = cKDTree(line).query(xy_road)
            for a,b in SPANS:
                if distance[a:b+1].min() < 45:
                    end = at[a:b+1].max()
                    limit = min(main['deck'][a], main['deck'][b]) - 6
                    level[:end+1] = np.minimum(level[:end+1], limit - .01*np.arange(end,-1,-1))
            yield mouth, line, level, width, road


def rivers(height, cover, green, climate):
    for mouth, line, level, width, road in channels(height):
        print('river', mouth, 'length', round(len(line)*10), 'rise', round(level[-1]))
        paint(height, cover, green, climate, line, level, width, road)
