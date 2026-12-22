# Required credits for world.gwp and world.json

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
