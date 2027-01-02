title: Houses by the road look lived in
area: world
rank: 110
size: 3h
state: done
needs:
skills: rust, wgsl
files: core/crates/guns-world/src/towns.rs core/crates/guns-life/src/streets.rs core/crates/guns-life/src/smoke.rs core/crates/guns-life/src/townsfolk.rs core/crates/guns-life/src/life.rs core/crates/guns-render/src/land/driveways.rs core/crates/guns-render/src/land/yards.rs core/crates/guns-render/src/land/towns.rs core/crates/guns-render/src/land/roofs.rs core/crates/guns-render/src/land/made.rs core/crates/guns-render/src/land/parked.rs core/crates/guns-render/src/land/neighbourhood.rs core/crates/guns-render/src/land/crowd.rs core/crates/guns-render/src/land/plants.rs core/crates/guns-render/src/land/laid.rs core/crates/guns-render/src/land/arrive.rs core/crates/guns-render/src/land/paint.rs core/crates/guns-render/src/land/company.rs core/crates/guns-render/src/land/mod.rs core/crates/guns-render/src/shaders/land/buildings.wgsl core/crates/guns-render/src/shaders/land/roof_snow.wgsl core/crates/guns-render/src/shaders/land/made.wgsl core/crates/guns-app/src/land.rs core/crates/guns-app/src/wheels/under.rs core/crates/guns-tools/src/drive.rs
---
## Why

Driving past Alaskan houses at 30 mph used to show plain barn-like rectangles standing in bare snow. Splitting long houses into a main volume and a lower garage wing, adding cleared driveways with snow-capped parked cars, warm front-door lights, seasonal yard details, chimney smoke, and winter eaves lights turns residential streets into lived-in homes without asking the player to press anything.

## Good looks like

- Houses longer than 14 m split inside their surveyed footprint into a main house and a lower garage wing (stepped down 0.9 to 1.4 m, wall slightly offset, panelled garage door, shared siding palette, two-storey houses keep their height, near and far agree without popping).
- Cleared driveways run from garage doors facing a road within 40 m (within about 30 degrees and clear of the main wing, water, other buildings, slopes over 12%, and existing trees — never cutting trees): packed snow with two darker wheel tracks and low tapered side snowbanks in winter (breaking the road snowbank and kerb cleanly), bare crushed gravel in summer.
- About half of eligible driveways hold one snow-capped parked car in quiet colours, reusing the existing instanced vehicle models with solid collision when a car leaves the road.
- Warm front-door lights turn on from dusk within the existing capped street-lamp budget; winter-only coloured eaves light strings appear on about one house in five from dusk in `buildings.wgsl` without extra lamps, textures, or passes.
- Deterministic per-house yards (0, 2, or 3 items: covered woodpile, low split-rail or board fence, winter-only snowman with scarf, leaning sled, winter-only shovel in the bank, birdhouse on a post), grounded per footprint, clear of roads/walks/drives/doors, with solid yard props blocking cars off the road; thin slow woodsmoke curls from about a third of nearby flues on cold winter days.
- Small yard items fade out by 120 m and larger yard structures, driveways, and eaves lights by 260 m, keeping Apple TV (`still-tv`) additions under 60,000 triangles and under 12 draw calls for `town`, `town-dusk`, and `home`.

## Prove it

- Unit tests:
  - `guns-world`: `long_houses_split_cleanly_within_footprint_and_clear_windows`
  - `guns-life`: `yard_props_and_cold_day_flue_smoke_stay_clear_and_seasonal`
  - `guns-render`: `pass_shaders_validate_in_both_precisions`, `driveways_respect_slope_water_buildings_trees_and_park_cars`, `yard_models_are_lean_grounded_and_seasonal_where_snow_only`, `neighbourhood::tests`, `parked::tests`
  - `guns-app`: `solid_yard_items_stop_a_car_off_the_road`, plus full `guns-app` and `guns-tools` suites
- Geometry budgets (`guns drive ... seward tour ... still-tv`, 1280x720):
  - `town`: `(1469870, 123)` -> `(1514086, 127)` (`+44,216` tris, `+4` calls; `bodies` unchanged `(36546, 29)`)
  - `town-dusk`: `(1469870, 123)` -> `(1514091, 127)` (`+44,221` tris, `+4` calls; `bodies` unchanged `(36546, 29)`)
  - `home`: `(1209222, 83)` -> `(1267027, 93)` (`+57,805` tris, `+10` calls; `bodies` unchanged `(25432, 21)`)
- Visual inspection of before/after views (day, dusk, midnight, summer, `-parked` on `town-parked`, `home-parked`, `city-government-hill-parked`, `city-mountain-view-parked`, in `tv` and `mac`) and `python3 tools/gate`.

## Done

Implemented in five steps on `sub/yards` and inspected at full resolution across day, dusk, midnight, summer, parked, TV, and Mac stills:

- **What was seen**:
  - `town` / `town-parked` / `town-dusk` / `town-night`: Long plain blocks on both sides of the street now read as houses with stepped-down garage wings, panelled doors, porches with warm dusk/night door lamps, covered woodpiles, and thin chimney smoke drifting from flues in winter. About one house in five carries a crisp string of coloured eaves lights at dusk and midnight without glare or blown highlights.
  - `city-government-hill-parked` / `city-mountain-view-parked`: Driveways cleanly break both the concrete sidewalk/kerb and the winter snowbank, showing packed snow with darker tyre tracks in winter and warm crushed gravel in summer. Snow-capped cars stand in driveways in winter and lose their snow cap in summer; snowmen, shovels, flue smoke, and eaves lights disappear cleanly in summer.
  - `home` / `suburb` / `woods`: Furnished Anchorage Bowl houses gain porches, stacks, warm dusk door lights, and yards while `woods` stays untouched (`+3` tris, `+0` calls). Mac renders (`still-mac`) show sharper siding, tracks, and vegetation with no floating or wall-clipping props.
  - Fixed during visual review: tightened driveway alignment from `forward >= 0.65` to `0.86` with main-wing front clearance so corner drives do not angle across front yards; warmed summer gravel tone in `made.wgsl`; set `still-tv-night` to hour `0.0` so `DriveSky::step` does not wrap `23.0` back to midday.
- **What is still not good / unmeasured**:
  - All renders ran in SwiftShader software rendering, so real Apple TV GPU frame timing was not measured here; only triangle, draw-call, and body budgets were verified.
  - Driveway side snowbanks use lean 4-cut tapered strips rather than full rounded windrow endcaps to stay within the triangle budget, so at very close inspection their ends are simpler than road-junction windrows.
  - Because `home` was previously outside the furnished residential zone, its addition sits close to the ceiling (`+57,805` tris, `+10` calls vs `< 60,000` / `< 12`).
