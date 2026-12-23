# Making the Alaska map

These scripts make the three files of the Alaska map in `core/assets/world/` from open data: `alaska.gwp` (heights, land cover, tint), `alaska.gwr` (roads, railway, taxiways) and `alaska.gwt` (buildings, paving, what stands about). [FORMAT.md](../../../core/assets/world/FORMAT.md) there says how the files are laid out. You can make the same map again, or change `place.py` and make another.

## Make it

    tools/world/alaska/make.sh FOLDER

`FOLDER` is for what is fetched and made; keep it outside the repository. It needs Python 3.12 or later, 6 GB of disk and 12 GB of memory. It has been run on Linux only, with Python 3.15; elsewhere the files may differ in their last digits, and `compare.py` says by how much. It fetches 4.1 GB, and the whole took ten minutes on 14 fast cores with a fast connection. The last step compares what was made with the files in the repository, and says so if they differ.

To use what you made, copy `FOLDER/out/alaska.gw?` into `core/assets/world/`, then run `cargo test --locked -p guns-world --profile quick` in `core/`. The test `smooth_roads` drives along the main roads and over every other; with `-- --nocapture` it lists what a car would still feel.

| Step | Makes | From |
|---|---|---|
| `fetch.py` | the sources, checked against `sources.tsv` | |
| `read_osm.py` | everything we may want of OpenStreetMap, in metres on the map | OpenStreetMap |
| `warp.py` | heights, land cover and photograph, on the map's own grids | Copernicus, WorldCover, Sentinel-2 |
| `roads.py` | **`alaska.gwr`** | OpenStreetMap |
| `cover.py` | what covers the ground, and its tint; `cover.png` and `tint.png` to look at | all of them |
| `ground.py` | the ground, with airfields level, roads laid smoothly and rivers running downhill | Copernicus, OpenStreetMap |
| `pack_ground.py` | **`alaska.gwp`** | the two before |
| `towns.py`, `standing.py` | **`alaska.gwt`** | OpenStreetMap, and invention |
| `runways.py` | rows for `guns_world::maps`, to compare by hand | OpenStreetMap |
| `compare.py` | whether the files are the same as those in a folder | |

Each step reads what the ones before it left in `FOLDER/out`. To run one alone, go to `FOLDER` and run `venv/bin/python PATH/towns.py`.

## Sources, licences and credits

The credits are conditions of the licences. They must stay with the files and be readable in the game. [ATTRIBUTION.md](../../../core/assets/world/ATTRIBUTION.md) has their exact words, and what each licence asks.

| Source | Used for | Licence | Credit |
|---|---|---|---|
| [Copernicus DEM](https://registry.opendata.aws/copernicus-dem/) GLO-30 and GLO-90 | heights, near and to the horizon | [Copernicus DEM licence](https://documentation.dataspace.copernicus.eu/APIs/SentinelHub/Data/DEM/resources/license/License-COPDEM-30.pdf), free and open | The two sentences in ATTRIBUTION.md, word for word |
| [ESA WorldCover 2021 v200](https://registry.opendata.aws/esa-worldcover/) | land cover | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | © ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) processed by ESA WorldCover consortium |
| [WorldCover Sentinel-2 composite 2021](https://registry.opendata.aws/esa-worldcover-vito-composites/) | tint, and telling river bars from water | CC BY 4.0 | The same |
| [OpenStreetMap](https://www.openstreetmap.org/copyright), the [Alaska extract by Geofabrik](https://download.geofabrik.de/north-america/us/alaska.html) of 21 December 2026 | roads, railway, airfields, buildings, water, fields, towns, fences | [Open Database License 1.0](https://opendatacommons.org/licenses/odbl/1-0/) | © OpenStreetMap contributors. Data available under the Open Database License: openstreetmap.org/copyright |

- **The three map files are under the ODbL**, because each holds data from OpenStreetMap. If you change them and pass them on, do so under the ODbL too.
- **These scripts are under the repository's MIT licence.**
- CC BY asks you to say what you changed. For this map: reprojected, smoothed and simplified; roads graded and airfields made level; building heights, colours and roofs invented; no names of businesses. Not for navigation.
- None of these bodies endorses the game. Do not suggest that they do.

## What is surveyed and what is invented

**Surveyed:** the lie of the land, water, forest, fields and glaciers; the lines of roads, rails and taxiways; the footprints of buildings; where masts, pylons, piers, the airfield fence and the mapped parking places for aircraft are.

**Changed on purpose**

- Airfields are level. Roads and railways are no steeper than such things are built, unless the hill they climb is, and lie smoothly: the ground, which is triangles 30 m wide, is bent to carry them. Rivers are kept from climbing: their beds are cut by up to 8 m.
- A bridge over a road or a railway is made up to 60 m longer at each end, and lifted for traffic to pass under. The survey is too coarse to see how high it really is.
- Where a road by the sea needs more room than the shore has, it stands on rocks.
- The airfield's fence has a gap and an open gate wherever a road crosses it. The map has some gates and not others.
- Four gravel bars are made level to land on.
- Hidden or sensitive things on the military base are left out, though they are on the public map: bunkers, ammunition stores and fuel tanks.

**Invented**

- The heights of nearly all buildings, except about a thousand for which the map has them or gives floors. A few tall ones have heights and walls in `place.py` that are from general knowledge and were not looked up.
- What a building is, where the map says only that there is one.
- The surface of small roads for which the map has none, guessed from their neighbours.
- Which parking places have an aircraft; the rows of light aircraft on aprons with no places marked; the floatplanes round the seaplane lake; every container; the ice, mud and bog where the sources disagree.

The game adds more that is in no file: parked military aircraft, cranes, a ship, a train, cars. Those are in `guns_world::base` and in `base.rs` and `city.rs` of `core/crates/guns-render/src/land/`.

## Making another place

1. In `place.py`, set the middle of the map, a number and a name. Empty the lists that name things: airfields, bars, runways, piers, buildings. Fill them again as you find you need them. The code expects at least one military area, one city core and a dock front, so put them outside the map if there are none; and some mapped parking places for aircraft (`standing.py`).
2. Fetch an OpenStreetMap extract, for instance from Geofabrik. In a folder with a `venv` made as `make.sh` makes it, run `fetch.py --list > new.tsv` for the heights and pictures, and add a line for the extract.
3. Run the steps in order, and look at `cover.png` after `cover.py`. The numbers in `cover.py` that read the photograph (how much infrared is water, how red is bog) were set by eye for southern Alaska. Expect to set them again.
4. Add the map to `guns_world::maps`. `runways.py` prints the rows for its runways.

These have only been used for this one map, so the first other place will find what is still tied to it. `HALF` in `frame.py` is the size of the map, and the game expects it to stay as it is.

## If a source has changed

`fetch.py` stops if a file is not the one the map was made from. Geofabrik keeps an extract of a given day only for a while. With a later one, put its line in `sources.tsv` without the size and the checksum. The map will then be as good, but not the same to the last byte, and buildings that `place.py` names by number may have new ones.
