"""Step 4. What covers the ground, in cells of 15 m, and its tint: out/cover.npy and out/tint.npy.

Three witnesses are asked: the land cover survey, OpenStreetMap and a satellite photograph. None is right alone. The
survey calls a whole river bed water and every road a town; the map has gaps; half the photographs have snow in them.
"""
import numpy as np
from PIL import Image
from scipy import ndimage

from frame import CELLS, HALF, draw, load, walk
from place import SEAM

FOREST, SHRUB, MEADOW, FIELD, GRAVEL, WATER, WETLAND, ICE, MUD, TOWN = range(10)
PICTURE = [(40, 80, 40), (110, 120, 60), (150, 150, 80), (220, 200, 90), (140, 135, 130), (40, 80, 150), (150, 90, 50), (200, 230, 255), (150, 140, 150), (230, 80, 80)]


def doubled(a):
    return np.repeat(np.repeat(a, 2, 0), 2, 1)


def blurred(a, cells):
    return ndimage.gaussian_filter(a, cells)


def grown(mask, cells):
    return ndimage.binary_dilation(mask, iterations=cells)


def noise(cell, seed):
    """Smooth chance, 0 to 1, in patches of `cell` cells."""
    coarse = np.random.default_rng(seed).random((CELLS // cell + 3,) * 2).astype(np.float32)
    return ndimage.zoom(coarse, cell, order=1)[:CELLS, :CELLS]


ways, areas, _ = load("osm")


def mapped(wanted):
    return draw([ring for area in areas if wanted(area.tags) for ring in area.rings], 15.0, CELLS) > 0


red, green, blue, infrared = np.load("out/photo.npy").astype(np.float32) / 1e4
survey = np.load("out/landcover.npy")
sea = doubled(np.load("out/water.npy")) == 1
height = doubled(np.load("out/surveyed.npy"))
greenness = (infrared - red) / (infrared + red + 1e-6)
brightness = (red + green + blue) / 3
seen = red > 0
snowy = grown((brightness > 0.20) | ~seen, 2)

# --- what the map says --------------------------------------------------------------------------------------------
map_water = mapped(lambda t: t.get("natural") == "water" or t.get("waterway") == "riverbank")
river = mapped(lambda t: t.get("natural") == "water" and t.get("water") in ("river", "stream") or t.get("waterway") == "riverbank")
bog = mapped(lambda t: t.get("natural") == "wetland" and t.get("wetland") != "tidalflat")
tidal_flat = mapped(lambda t: t.get("wetland") == "tidalflat" or t.get("natural") == "mud")
glacier = mapped(lambda t: t.get("natural") == "glacier")
farm = mapped(lambda t: t.get("landuse") in ("farmland", "meadow"))
settled = mapped(lambda t: t.get("landuse") in ("residential", "commercial", "retail", "industrial", "construction") or t.get("amenity") in ("parking", "school"))
lawn = mapped(lambda t: t.get("landuse") in ("grass", "recreation_ground", "cemetery", "religious") or t.get("leisure") in ("pitch", "golf_course"))

# --- the survey, with the seams between its tiles made ragged -----------------------------------------------------
rows, columns = np.mgrid[0:CELLS, 0:CELLS]
west, east, south, north = SEAM
near_seam = (columns > west) & (columns < east) & (rows > south) & (rows < north)
aside, up = (((noise(40, a) - 0.5) * 1.4 + (noise(12, b) - 0.5) * 0.5) * 90 for a, b in ((51, 52), (53, 54)))
moved = survey.copy()
moved[near_seam] = survey[np.clip(rows + up.astype(int), 0, CELLS - 1)[near_seam], np.clip(columns + aside.astype(int), 0, CELLS - 1)[near_seam]]
survey = moved
del rows, columns, aside, up

slope_north, slope_east = np.gradient(blurred(height, 2.0), 15.0)
steep = np.hypot(slope_east, slope_north)
cover = np.full((CELLS, CELLS), MEADOW, np.uint8)
for code, kind in ((10, FOREST), (20, SHRUB), (30, MEADOW), (40, MEADOW), (100, MEADOW), (60, GRAVEL), (90, WETLAND), (70, ICE), (50, TOWN), (80, WATER)):
    cover[survey == code] = kind

# --- water --------------------------------------------------------------------------------------------------------
# A braided river's whole bed is called water. The photograph tells bars from channels: water swallows infrared.
inland = ((cover == WATER) | map_water) & ~sea
cover[map_water & ~sea] = WATER
bars = inland & seen & (infrared > 0.112) & (red > 0.075) & (brightness < 0.4) & (river | (survey != 80) | (height > 1))
cover[bars] = GRAVEL
# Single cells of water that the map does not know are not water.
wide_enough = ndimage.binary_opening((cover == WATER) & ~sea, iterations=1)
cover[~wide_enough] = np.where((cover == WATER) & ~sea & ~map_water, GRAVEL, cover)[~wide_enough]
# Lakes that were frozen in half the photographs.
lake = (cover == ICE) & (steep < 0.05) & seen & (infrared < 0.075) & (brightness < 0.22) & (height < 900)
cover[ndimage.binary_opening(lake, iterations=2)] = WATER
cover[(cover == WATER) & (steep > 0.16) & ~map_water] = GRAVEL
cover[sea] = WATER

# --- mud that the tide leaves bare --------------------------------------------------------------------------------
chance = 0.5 * noise(32, 1) + 0.3 * noise(8, 2) + 0.2 * noise(4, 3)
infrared_about = ndimage.gaussian_filter(np.where(seen, infrared, 0.055), (1.6, 1.6))
cover[sea & ((infrared_about + (chance - 0.5) * 0.012) > 0.0745) & (red > 0.05)] = MUD
cover[tidal_flat & ~(cover == WATER)] = MUD
cover[(cover == GRAVEL) & (height < 9) & ~grown(river, 6) & grown(sea, 170)] = MUD

# --- ice. Snow all year round outside a glacier is only the photograph's year: the game paints its own -------------
cover[glacier & (cover != WATER)] = ICE
cover[(cover == ICE) & ~grown(glacier, 6)] = GRAVEL

# --- towns: built ground, and the gaps between --------------------------------------------------------------------
built = blurred((survey == 50).astype(np.float32), 5)
in_gaps = (settled & (built > 0.10) & (cover != FOREST) & (cover != WATER)) | ((built > 0.35) & np.isin(cover, (SHRUB, MEADOW, GRAVEL)))
cover[((survey == 50) | in_gaps) & ~farm] = TOWN
cover[lawn & (cover != WATER)] = MEADOW
cover[farm & (cover != WATER) & (cover != FOREST)] = FIELD
# What the survey calls built is often only a road and its verge, or the mown grass of an airfield.
near_road = np.zeros((CELLS, CELLS), bool)
for _, _, line, kind, *_ in load("roads"):
    if kind in (6, 7, 10):
        continue
    points, _ = walk(line, 7.0)
    cell = np.clip(((points + HALF) / 15).astype(int), 0, CELLS - 1)
    near_road[cell[:, 1], cell[:, 0]] = True
near_road = grown(near_road, 3)
houses = draw([ring for a in areas if "building" in a.tags or a.tags.get("amenity") == "parking" for ring in a.rings], 15.0, CELLS, True) > 0
houses = grown(houses, 3)
airfield = mapped(lambda t: t.get("aeroway") == "aerodrome")
apron = mapped(lambda t: t.get("aeroway") == "apron")
open_airfield = airfield & ~apron & ~ndimage.binary_erosion(houses, iterations=2)
verge = np.isin(cover, (GRAVEL, TOWN)) & ((near_road & ~houses) | open_airfield) & ~grown(river | (cover == WATER), 5) & (height > 3) & (height < 700)
cover[verge] = MEADOW

# --- bog: wet on the map, or red and thin in the photograph -------------------------------------------------------
redness = blurred(red / (green + 1e-4), 2.0)
looks_boggy = (cover == MEADOW) & (redness > 1.05) & (blurred(greenness, 2) < 0.47) & (height < 260) & ~verge
cover[((bog & np.isin(cover, (SHRUB, MEADOW))) | looks_boggy) & ~farm & ~lawn] = WETLAND
print("cells of each", dict(zip(*[x.tolist() for x in np.unique(cover, return_counts=True)])))

# --- tint: two numbers whose meaning depends on the cover ---------------------------------------------------------
# Open ground: greenness, brightness. Forest: share of spruce, brightness. Water: silt, and blue against brown.
# Ice: how blue, how clean.
forest, water, ice = cover == FOREST, cover == WATER, cover == ICE


spruce = 1 - np.clip((infrared - 0.125) / (0.255 - 0.125), 0, 1)
first = np.where(forest, spruce, np.clip((greenness - 0.28) / 0.38, 0, 1))
second = np.where(forest, np.clip((brightness - 0.016) / 0.046, 0, 1), np.clip((brightness - 0.045) / 0.075, 0, 1))


def spread_from(x, where, cells):
    """The mean of what is near, from those cells only. Not a number where none is near."""
    total = blurred(np.where(where, x, 0), cells)
    weight = blurred(where.astype(np.float32), cells)
    return np.where(weight > 0.02, total / np.maximum(weight, 0.02), np.nan)


# Under snow, and on verges, the photograph is no use: take what is near, or guess.
unseen = (snowy & (cover != ICE)) | verge
guess_first = np.where(forest, np.clip(0.35 + (height - 250) / 700, 0, 0.9) + (chance - 0.5) * 0.5, 0.45 + (chance - 0.5) * 0.7)
guess_second = 0.45 + (noise(16, 9) - 0.5) * 0.6
for tint, guess in ((first, guess_first), (second, guess_second)):
    for ground in (forest, ~forest & ~water):
        near = spread_from(tint, ground & ~unseen, 20)
        near = np.where(np.isfinite(near), near + (chance - 0.5) * 0.3, guess)
        tint[ground & unseen] = near[ground & unseen]

first[ice] = np.where(seen & ice, np.clip((blue / (red + 1e-3) - 1) / 1.0, 0, 1), 0.4)[ice]
second[ice] = np.where(seen & ice, np.clip(brightness / 0.62, 0, 1), 0.8)[ice]
silt = np.clip((red - 0.012) / 0.085, 0, 1)
blueness = np.clip(((green + blue) / 2 / (red + 1e-3) - 0.95) / 0.65, 0, 1)
for tint, x, usual in ((first, silt, 0.75), (second, blueness, 0.0)):
    clear = water & seen & (brightness < 0.3)
    near, wider = spread_from(x, clear, 3), spread_from(x, clear, 60)
    near = np.where(np.isfinite(near), near, np.where(np.isfinite(wider), wider, usual))
    tint[water] = near[water]


def smoothed(tint, cells):
    """Each cell takes the mean of the calmest of the four squares it is a corner of, so that edges stay sharp."""
    mean = ndimage.uniform_filter(tint, cells, mode="nearest")
    unrest = ndimage.uniform_filter(tint * tint, cells, mode="nearest") - mean * mean
    best = calmest = None
    for up in (-1, 1):
        for across in (-1, 1):
            shift = (up * (cells // 2), across * (cells // 2))
            m, u = np.roll(mean, shift, (0, 1)), np.roll(unrest, shift, (0, 1))
            if best is None:
                best, calmest = m.copy(), u.copy()
            else:
                calmer = u < calmest
                best[calmer], calmest[calmer] = m[calmer], u[calmer]
    return best


tints = [smoothed(t.astype(np.float32), 3) for t in (first, second)]
tint = np.stack([(np.clip(t, 0, 1) * 255 + 0.5).astype(np.uint8) for t in tints], -1)
np.save("out/cover.npy", cover)
np.save("out/tint.npy", tint)
# To look at.
Image.fromarray(np.array(PICTURE, np.uint8)[cover[::-6, ::6]]).save("out/cover.png")
Image.fromarray(np.concatenate([tint, tint[..., :1] * 0], -1)[::-6, ::6]).save("out/tint.png")
