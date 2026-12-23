"""Everything that is about this place and no other. To make another place, change this file and sources.tsv.

Places on the map are (east, north) in metres from its middle.
"""

# The middle of the map. It is a transverse Mercator projection about this point, so up is north and a metre is a metre.
MIDDLE_LONGITUDE, MIDDLE_LATITUDE = -149.15, 61.31
# Number of the map in guns_world::maps, and the name of the three files.
MAP_NUMBER, NAME = 2, "alaska"

# --- the ground ---------------------------------------------------------------------------------------------------

# Airfields whose runways, taxiways and aprons are made level together: code, middle, reach.
AIRFIELDS = [
    ("PAED", (-35600, -6400), 3200),
    ("PANC", (-44900, -13800), 3600),
    ("PAMR", (-37300, -10500), 1500),
    ("PAFR", (-27000, -4700), 1300),
    ("PAAQ", (3200, 31500), 1500),
    ("BIRCH", (-19100, 11800), 1500),
    ("PAWS", (-20700, 29200), 1100),
    ("PAGD", (1650, -38000), 900),
]
# Heights printed in the airport directory, metres: 213 and 249 ft. The others lie at the middle height of their land.
PUBLISHED_HEIGHTS = {"PAED": 64.9, "PAAQ": 75.9}

# Gravel bars that are made level to land on: start, heading in degrees, length, width. The same as guns_world::bars.
GRAVEL_BARS = [
    ((17310, 18257), 120, 260, 15),
    ((15852, 18340), 120, 150, 14),
    ((19600, 18640), 90, 255, 15),
    ((15370, 20239), 80, 230, 13),
]

# --- land cover ---------------------------------------------------------------------------------------------------

# The land cover survey changes its mind along straight lines where its own tiles meet. Inside this box of 15 m cells
# (west, east, south, north) it is read a little to one side, so that the line is ragged.
SEAM = (2100, 4100, 6700, 7300)

# --- runways ------------------------------------------------------------------------------------------------------

# Runways with a row in guns_world::maps: name, middle, lit, paving. The other airstrips go into the towns file.
RUNWAYS = [
    ("Elmendorf", (-35766, -6391), True, "Paved"),
    ("Elmendorf", (-34542, -6398), True, "Paved"),
    ("Anchorage", (-46168, -15537), True, "Paved"),
    ("Anchorage", (-44580, -15342), True, "Paved"),
    ("Anchorage", (-46092, -13514), True, "Paved"),
    ("Merrill", (-37185, -10289), True, "Paved"),
    ("Merrill", (-37758, -10708), True, "Paved"),
    ("Bryant", (-26987, -4710), True, "Paved"),
    ("Palmer", (3126, 31541), True, "Paved"),
    ("Palmer", (3320, 31772), True, "Paved"),
    ("Wasilla", (-20740, 29220), True, "Paved"),
    ("Birchwood", (-19168, 11864), True, "Paved"),
    ("Girdwood", (1662, -37991), False, "Gravel"),
    ("Campbell", (-33986, -16712), False, "Gravel"),
    ("Big Lake", (-35264, 25216), False, "Gravel"),
    ("Butte", (7113, 24564), False, "Gravel"),
    ("Fire Island", (-54384, -15267), False, "Gravel"),
    ("Hope", (-25670, -44852), False, "Gravel"),
    ("Willow Creek", (-47630, 49861), False, "Gravel"),
    ("Lazy Mountain", (8099, 30543), False, "Grass"),
    ("Hay Flats", (-10105, 27062), False, "Grass"),
]
# Drawn neither as a runway nor as an airstrip: a short piece that the survey has beside a longer one.
NOT_AIRSTRIPS = [(-27112, -5322)]
# Magnetic north lies this many degrees to the east. Runways are numbered by it.
VARIATION = 16

# --- buildings ----------------------------------------------------------------------------------------------------

# Where a building that says nothing of its height is likely to be tall: middle and reach.
CITY_CORES = [((-39450, -10250), 750), ((-37900, -13200), 650)]
# No farm buildings south of this.
FARMS_NORTH_OF = -5000

# Heights in metres of buildings for which the map has none, by their OpenStreetMap number. They are from general
# knowledge and were not looked up. Nought leaves a building out: the game has a model of its own in its place.
HEIGHTS = {
    488359207: 90.0,
    28588144: 59.0,
    791456329: 22.0,
    1534370841: 24.0,
    1159553930: 24.0,
    423470929: 19.0,
    28587874: 22.0,
    1058234634: 18.0,
    256063197: 43.0,
    619177114: 0.0,
    945969690: 0.0,
}
# What the walls of tall buildings are, as buildings.wgsl numbers them: 0 pale concrete, 1 buff stone, 2 brown,
# 3 white panels, 4 blue glass, 5 dark glass, 6 grey glass.
WALLS = {
    488359207: 1,
    352431039: 5,
    28587432: 2,
    285248754: 3,
    285248741: 0,
    28588144: 0,
    331842291: 6,
    583331123: 4,
    627649057: 0,
    28587665: 1,
}
# Several towers on one low block, though the map has one outline: height of the block, then for each tower its middle
# as shares of the block's length and width, and its height.
TOWERS_ON_A_BLOCK = {28587432: (9.0, [(-0.32, 0.22, 66.0), (0.02, -0.24, 41.0), (0.33, 0.2, 56.0)])}

# --- what stands about --------------------------------------------------------------------------------------------

# The military airfields, which are furnished by hand in the game: middle and reach. No parked aircraft are put here,
# and the fence of the first is drawn.
MILITARY = [((-35600, -6400), 3300), ((-28000, -5050), 900)]
# The large airport, where aircraft stand only at mapped places, and a field left as it is.
NO_ROWS_OF_AIRCRAFT = [((-45300, -14000), 3000), ((-47768, 49617), 900)]
# Words in the names of aprons that are not for light aircraft.
OTHER_APRONS = ("Large", "Forestry")
# Lakes with seaplanes moored round them.
SEAPLANE_LAKES = ("Lake Hood", "Lake Spenard")
# Stands whose number begins so are for large freighters, and so are the aprons in this box: west, east, south, north.
FREIGHT_STANDS = ("R", "K")
FREIGHT_APRONS = (-46300, -45300, -13250, -12050)

# The docks: the front from north to south, then the bridges to it and the other piers. Each is a line and a width.
DOCK_FRONT = ((-39481, -7124), (-39755, -7845), 21)
PIERS = [
    ((-39476, -7144), (-39406, -7171), 8),
    ((-39487, -7188), (-39420, -7213), 9),
    ((-39509, -7232), (-39436, -7261), 8),
    ((-39538, -7309), (-39465, -7338), 8),
    ((-39567, -7393), (-39510, -7415), 9),
    ((-39636, -7566), (-39557, -7597), 17),
    ((-39645, -7606), (-39554, -7645), 8),
    ((-39636, -7740), (-39600, -7754), 14),
    ((-39722, -7790), (-39668, -7812), 12),
    ((-39851, -7990), (-39823, -7956), 14),
    ((-39824, -7976), (-39752, -8002), 10),
    ((-40020, -8206), (-39994, -8161), 28),
    ((-40002, -8201), (-39904, -8261), 10),
]
# Containers stand along the front between these distances from its start. Buildings this near the yard are avoided.
CONTAINERS_ALONG = (300, 760)
DOCK_YARD = ((-39500, -7600), 700)
