# Required credits for the maps

`world.gwp` is the first map, `alaska.*` the second. Both owe the first three credits; Alaska owes OpenStreetMap as well.

Show these in the game's credits screen, and keep them beside the files wherever they are distributed.

**Elevation: Copernicus DEM GLO-30 and GLO-90.** The data is modified, so Article 6(b) of the licence requires this notice exactly:

> produced using Copernicus WorldDEM-30 © DLR e.V. 2010-2014 and © Airbus Defence and Space GmbH 2014-2018 provided under COPERNICUS by the European Union and ESA; all rights reserved

Article 6(c) also requires this sentence, or a translation of it:

> The organisations in charge of the Copernicus programme by law or by delegation do not incur any liability for any use of the Copernicus WorldDEM-30

Article 6(d): never suggest that these bodies endorse the game. Licence: "Licence for Copernicus DEM instance COP-DEM-GLO-30-F Global 30m Full, Free & Open", https://documentation.dataspace.copernicus.eu/APIs/SentinelHub/Data/DEM/resources/license/License-COPDEM-30.pdf (read in full 22 Dec 2026). The horizon ring uses GLO-90, which the AWS data page places under the same licence page; no separate GLO-90 notice was found.

**Land cover: ESA WorldCover 2021 v200, CC BY 4.0** (https://creativecommons.org/licenses/by/4.0/). Wording set by the project:

> © ESA WorldCover project 2021 / Contains modified Copernicus Sentinel data (2021) processed by ESA WorldCover consortium

Citation: Zanaga, D., Van De Kerchove, R., Daems, D., De Keersmaecker, W., Brockmann, C., Kirches, G., Wevers, J., Cartus, O., Santoro, M., Fritz, S., Lesiv, M., Herold, M., Tsendbazar, N.E., Xu, P., Ramoino, F., Arino, O., 2022. ESA WorldCover 10 m 2021 v200. https://doi.org/10.5281/zenodo.7254221

**Field mosaic and forest type: ESA WorldCover Sentinel-2 10 m annual composite 2021, CC BY 4.0.** https://registry.opendata.aws/esa-worldcover-vito-composites/. The credit above covers it. CC BY requires stating changes:

> Modified for this game: reprojected, smoothed and simplified; settlements, roads and airfields replaced with invented land cover; a fictional runway added. Not for navigation.

**AgX tone curve** in look/shaders/post.wgsl: constants from three.js (MIT licence), as vendored at web/wwwroot/vendor/three.module.js:14032.

## Alaska: `alaska.gwp`, `alaska.gwr`, `alaska.gwt`

**Roads, railway, runways, taxiways, buildings, power lines, water's edges, fields, towns: OpenStreetMap, Open Database License 1.0** (https://opendatacommons.org/licenses/odbl/1-0/). Extract of Alaska from Geofabrik, December 2026. The credit, which must be readable in the game:

> © OpenStreetMap contributors. Data available under the Open Database License: openstreetmap.org/copyright

What share-alike means here:

- `alaska.gwr` (roads) and `alaska.gwt` (towns) are databases derived from OpenStreetMap. They are offered to anyone under the ODbL, whatever licence the rest of the game has. Whoever changes and passes them on must do so under the ODbL too. Their layout is in FORMAT.md, so they can be read without the game.
- `alaska.gwp` (heights and land cover) also holds shapes from OpenStreetMap: lakes, river beds, farmland, glaciers and graded roads. It is offered under the ODbL in the same way. The notices for Copernicus and WorldCover above still apply to what came from them.
- The pictures the game draws, and the game's own code, are not databases and are not bound by it. They only have to carry the credit.

**Elevation, land cover and the photograph the tints come from:** the same three credits as above (Copernicus DEM GLO-30 and GLO-90, ESA WorldCover 2021, and its Sentinel-2 composite). Changes made:

> Modified for this game: reprojected, smoothed and simplified; roads graded and airfields made level; building heights, colours and roofs invented; no names of businesses. Not for navigation.

None of these bodies endorses the game.

### Alyeska

The resort elevation grid in `guns-app/src/wheels/winter` samples the modified Alaska pack above. The same Copernicus notices apply. The trail and lift geometry, `tools/world/alaska/alyeska.tsv` and its derived distance grid are © OpenStreetMap contributors, available under the [Open Database Licence](https://www.openstreetmap.org/copyright). The extract contains downhill pistes and aerialways in the box 60.94, -149.14 to 60.99, -149.02 retrieved via Overpass on 26 December 2026. Coordinates were projected into the local frame and rounded to metres. Run `python3 tools/world/alaska/alyeska.py` to reproduce both grids. The game rounds and grades slopes and adds jumps. Unsuitable for navigation.
