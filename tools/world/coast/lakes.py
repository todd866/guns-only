"""Fill two closed hollows up to just below their spillways."""
import numpy as np
from scipy import ndimage as nd

# Survey seed, east and north in metres, and depth at the seed.
HOLLOWS = ((-39060, 43710, 2), (1140, 1680, 1.8))


def pools(height):
    for east, north, depth in HOLLOWS:
        x, y = (np.array([east, north]) + 61440) // 30
        patch = np.s_[y-18:y+19, x-18:x+19]
        ground = height[patch]
        level = ground[18,18] + depth
        parts, _ = nd.label(ground < level, np.ones((3,3)))
        wet = parts == parts[18,18]
        assert wet.any() and not wet[[0,-1]].any() and not wet[:,[0,-1]].any()
        yield patch, wet, level


def lakes(height, cover):
    for patch, wet, level in pools(height):
        height[patch][wet] = level
        cover[patch][wet] = 5
        print('lake', wet.sum(), 'cells at', level)


def skyline(height, east, north):
    """The 64 slopes used by ground.wgsl, clockwise from north."""
    distance = np.arange(300, 18000, 30)
    angle = np.arange(64)[:,None] * np.pi/32
    y = (north + 61440 + distance*np.cos(angle))/30
    x = (east + 61440 + distance*np.sin(angle))/30
    z = nd.map_coordinates(height, [y, x], order=1)
    origin = height[(north+61440)//30, (east+61440)//30]
    return ((z-origin)/distance).max(axis=1)


if __name__ == '__main__':
    from fetch import root
    height = np.load(root / 'out' / 'heights.npy')
    for east, north, _ in HOLLOWS:
        print(east, north)
        values = skyline(height, east, north)
        for row in values.reshape(-1,8):
            print('  ' + ', '.join(f'{v:.4f}' for v in row) + ',')
