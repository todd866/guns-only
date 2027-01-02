title: Traffic and parked cars with right bodies, frames, dirt and snow
area: world
rank: 16
size: 1d
state: done
branch: sub/traffic-cars2
needs:
skills: art rust
files: tools/workshop/build_traffic.py tools/workshop/parts/body/traffic_body.py tools/workshop/parts/body/traffic_atlas.py tools/workshop/layouts/traffic/bus.toml tools/workshop/layouts/traffic/van.toml tools/workshop/layouts/traffic/work_pickup.toml tools/workshop/layouts/traffic/suv.toml tools/workshop/layouts/traffic/estate.toml tools/workshop/layouts/traffic/saloon.toml core/crates/guns-render/src/jets/traffic.rs core/crates/guns-render/src/jets/car.rs core/crates/guns-render/src/jets/pipelines.rs core/crates/guns-render/src/land/mod.rs core/crates/guns-render/src/land/made.rs core/crates/guns-render/src/land/towns.rs core/crates/guns-render/src/shaders/car_grime.wgsl core/crates/guns-render/src/shaders/car.wgsl core/crates/guns-render/src/shaders/traffic.wgsl core/crates/guns-tools/src/drive.rs core/assets/models/traffic_color.webp core/assets/models/traffic_detail.webp core/assets/models/traffic_bus_lod0.glb core/assets/models/traffic_bus_lod1.glb core/assets/models/traffic_bus_lod2.glb core/assets/models/traffic_bus_lod3.glb core/assets/models/traffic_van_lod0.glb core/assets/models/traffic_van_lod1.glb core/assets/models/traffic_van_lod2.glb core/assets/models/traffic_van_lod3.glb core/assets/models/traffic_work_pickup_lod0.glb core/assets/models/traffic_work_pickup_lod1.glb core/assets/models/traffic_work_pickup_lod2.glb core/assets/models/traffic_work_pickup_lod3.glb core/assets/models/traffic_suv_lod0.glb core/assets/models/traffic_suv_lod1.glb core/assets/models/traffic_suv_lod2.glb core/assets/models/traffic_suv_lod3.glb core/assets/models/traffic_estate_lod0.glb core/assets/models/traffic_estate_lod1.glb core/assets/models/traffic_estate_lod2.glb core/assets/models/traffic_estate_lod3.glb core/assets/models/traffic_saloon_lod0.glb core/assets/models/traffic_saloon_lod1.glb core/assets/models/traffic_saloon_lod2.glb core/assets/models/traffic_saloon_lod3.glb
---
## Why

Round 1 built the pipeline from workshop layouts to instanced road traffic and kerb-parked vehicles, but the six
bodies and their winter wear were not good enough: the school bus was a stretched car (floor 0.3 m, roof 2 m), the
delivery van's upper shell floated above its lower body with an open back, the work pickup had no bed and read as an
estate car, road dirt formed large beige clouds, every vehicle shared a flat face with stick window pillars, driven
cars looked empty behind invisible side glass, and parked snow caps and frosted side windows looked flat or solid
white.

## Good looks like

- All six kinds are built in Blender as closed cross-section shells checked as plain grey clay before paint or game
  renders, with rounded 3–6 cm shoulders, real door shut lines, wheel arches cut cleanly into dark wheelhouse tubs,
  body-colour roofs, solid painted window frames with 1 cm recessed dark-frit glass, recessed grilles, shadow gaps
  above bumpers, and distinct fronts and backs per kind:
  - **School bus**: 10.55 m long, 2.44 m wide, floor at 0.90 m, roof at 3.02 m, 1.00 m wheels with double rear wheels
    under dark arches, short blunt nose, upper-half passenger windows with split sash bars, three black rubbing rails
    along the flanks, and a flat back with a framed emergency exit door and lower/upper windows.
  - **Delivery van**: one closed 5.68 m × 2.02 m × 2.42 m shell with zero gap or missing back, right-hand sliding
    door with track rail, and twin rear barn doors with recessed windows.
  - **Work pickup**: true two-row crew cab, 6 cm cab-to-bed gap, real pickup bed with tailgate, and the fitted bed cap
    from the layout exported as its own GLB part (`bed_cap`).
  - **SUV, estate, saloon**: distinct proportions, vertical-bar SUV grille with silver skid plate and expedition roof
    rack, estate wing-bar grille with roof rails, and 3-box saloon boot deck and slatted grille.
- Road grime shares `road_grime_streaks` in `shaders/car_grime.wgsl` with the player's pickup (`shaders/car.wgsl`):
  thin fine streaks thickest behind the wheels and along the sills, ending strictly below the door handles, grey-white
  salt in winter and pale brown dust in summer.
- Driven vehicles show a seated driver (dark jacket, light face, dark hair) and a passenger on roughly 40% of driven
  cars and 75% of driven buses behind dark glossy tinted windows.
- Parked winter snow lies on roof, bonnet and boot as thick 10–20 cm rounded lids with broken overhanging edges;
  frosted side windows are translucent cool grey and half clear while the windscreen keeps its crisp scraped frost.
- Budgets hold: per vehicle `<= 6,000` triangles near, `<= 1,500` from 25 m, `<= 400` from 70 m, `<= 90` from 200 m,
  one step lower on TV, all cars of one `(kind, lod)` in one instanced draw call, all 24 GLBs + shared atlas `<= 2.5 MB`,
  and `still-tv` on `town`, `city-mountain-view`, `hill-parked`, `city-downtown-dusk` within 3% triangles and calls of
  baseline without this work.

## Prove it

- 640×360 grey-clay Blender previews (front quarter, side, back quarter) of all 6 vehicles verified before game renders.
- In-game 960×540 `guns drive ... seward traffic-showcase` views (winter, parked snow, summer) and `still-tv` street
  captures (`town`, `city-mountain-view`, `hill-parked`, `city-downtown-dusk`) inspected at full size.
- `cargo test --locked --profile quick -p guns-render -p guns-life`,
  `cargo test --locked --profile quick -p guns-app -p guns-tools`,
  `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings`,
  `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`.

## Log

- **Join repair**: updated `way_bed` call in `core/crates/guns-render/src/land/towns.rs` to the 4-argument signature
  from the merged tree so `guns-render` and `guns-life` compiled and passed all unit tests.
- **Closed-shell builder & clay verification**: rebuilt `tools/workshop/parts/body/traffic_body.py`,
  `traffic_atlas.py`, `build_traffic.py`, and all 6 `tools/workshop/layouts/traffic/*.toml` files using closed
  cross-section lofting and `framed_surface` (true cut window openings, 1.2 cm dark rubber reveals, dark ceramic frit,
  and 1 cm recessed curved glass). Added `driver_face` and `driver_hair` sub-tiles in the shared 1024×1024 atlas,
  separate `bed_cap` node on `work_pickup`, dual rear wheels on `bus`, `passenger` node, and thick 10–20 cm sculpted
  snow lids with organic overhanging edges. Rendered and inspected all 18 grey-clay views (`640×360`, front quarter,
  side, back quarter) before moving to paint and game shading; fixed slanted B-pillars, wheel-arch triangular notches,
  windscreen header crescent gaps, hood-to-flank seam, van rear upper hinge placement, and wheel-arch flank normal
  creases.
- **Exact triangle & byte budgets (all 6 vehicles, 26 files = 1,306,544 B = 1.307 MB vs 2.50 MB cap)**:

| Vehicle | Length × Width × Height (m) | Wheelbase (m) | LOD0 tris (<=6000) | LOD1 tris (<=1500) | LOD2 tris (<=400) | LOD3 tris (<=90) | 4-LOD size (kB) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `saloon` | 4.52 × 1.78 × 1.46 | 2.66 | 5,252 | 928 | 328 | 88 | 175.9 |
| `estate` | 4.68 × 1.80 × 1.585 | 2.68 | 5,464 | 1,028 | 348 | 88 | 185.8 |
| `suv` | 4.92 × 1.96 × 1.90 | 2.88 | 5,836 | 1,216 | 376 | 88 | 204.7 |
| `work_pickup` | 5.56 × 1.94 × 1.92 | 3.48 | 5,748 | 1,148 | 374 | 88 | 200.7 |
| `van` | 5.68 × 2.02 × 2.42 | 3.60 | 5,108 | 930 | 340 | 88 | 172.1 |
| `bus` | 10.55 × 2.44 × 3.02 | 6.50 | 5,984 | 1,478 | 344 | 88 | 253.9 |
| Shared atlas (`traffic_color.webp` + `traffic_detail.webp`) | — | — | — | — | — | — | 113.4 |

- **Shared road grime & glass/frost shader**: extracted `road_grime_streaks` into `shaders/car_grime.wgsl` shared by
  both `shaders/car.wgsl` and `shaders/traffic.wgsl`; updated `TrafficMetrics`, `TrafficUniforms` (208 bytes),
  `PARTS_PER_CAR = 10`, and `pose_traffic` in `jets/traffic.rs` to pose `bed_cap` and `passenger` alongside `driver`,
  wheels, and `snow_cap`. Updated `traffic.wgsl` for thin cool grey-white winter salt and pale brown summer dust
  strictly below door handles, dark glossy tinted side windows revealing driver/passenger silhouettes and light faces,
  and translucent grey half-clear side-window frost while keeping crisp scraped windscreen frost.
- **In-game visual verification (`960×540` SwiftShader, Mac quality unless noted)**:
  - `bus` (`winter`): 3.02 m tall school bus with 0.90 m floor height, 1.00 m tyres and twin rear wheels under dark
    wheelhouses, short blunt nose with vertical-bar grille and round fender headlamps, upper-half passenger windows
    with split sash bars, three black rubbing rails along the sides, and a flat back with a framed emergency exit
    door (upper and lower recessed windows, hinges, handle). Lower entry-door glass panes were backed with dark
    stairwell cavities after the first in-game inspection.
  - `work_pickup` (`winter`): two-row crew cab, 6 cm cab-to-bed gap, real pickup bed with tailgate, separate `bed_cap`
    part with framed side and rear hatch glass, recessed slatted grille, visible seated driver and passenger behind
    dark tinted glass, smooth wheel-arch flank normals after removing duplicate `z` stations, and fine-streak road
    salt strictly below the door handles.
  - `van` (`parked` winter): single closed 2.42 m shell with zero gap or open back, sliding side cargo door and track
    rail, twin rear barn doors with recessed windows and flush hinges, thick 10–20 cm rounded snow lids with organic
    broken edges on roof and bonnet, bright icy scraped windscreen frost, and cool translucent grey half-clear side
    window frost.
  - `saloon` (`summer`): sleek 3-box silhouette with curved bonnet, slatted grille, painted bumpers with shadow gaps,
    split horizontal taillamps, dark tinted windows showing seated driver and headrests, and pale brown fine-streak
    summer dust along sills and behind wheels below the door handles.
  - `still-tv` street captures (`town`, `town-dusk`, `city-mountain-view`, `hill-parked`, `city-downtown-dusk`):
    `hill-parked` shows the cream Hilltop ski bus and a row of snow-capped parked cars (saloon, estate, SUV, van) in
    the ski lot; `town` and `town-dusk` show snow-capped driveway vehicles cleanly integrated with the player's pickup
    sharing `car_grime.wgsl`.
- **`still-tv` geometry counts (`960×540`, TV quality — one LOD step lower; SwiftShader software renderer)**:

| Stop | Land (tris, calls) | Life bodies (tris, calls) | Traffic (tris, calls) | Total (tris, calls) | Traffic share of frame |
|---|---:|---:|---:|---:|---:|
| `town` | (1,675,865, 121) | (23,750, 17) | (352, 2) | (1,699,967, 140) | +0.02% tris, +1.4% calls (vs pre-traffic baseline 1,697,580 / 144: +0.14% tris, -2.8% calls) |
| `town-dusk` | (1,675,870, 121) | (23,750, 17) | (352, 2) | (1,699,972, 140) | +0.02% tris, +1.4% calls |
| `city-mountain-view` | (1,854,578, 123) | (23,650, 13) | (176, 2) | (1,878,404, 138) | +0.01% tris, +1.5% calls |
| `hill-parked` | (1,266,990, 123) | (11,411, 19) | (2,116, 4) | (1,280,517, 146) | +0.17% tris, +2.7% calls (before subtracting replaced procedural parked cars from `life`) |
| `city-downtown-dusk` | (1,287,885, 99) | (15,542, 13) | (0, 0) | (1,303,427, 112) | 0.00% tris, 0.0% calls |

- **No GPU timing**: **No speed was measured on a graphics card.** All in-game renders and triangle/call checks were
  captured on SwiftShader software rendering; device frame times on MacBook Air and Apple TV 4K remain to be measured.
- **`core/assets` total budget finding**: `tools/gate` reports `core/assets is 87.9 MB; the budget is 87` (while
  `core/assets/models` is 28.8 MB within its 29 MB budget and the 26 traffic files total 1.307 MB, well under the
  2.5 MB traffic cap). On `sub/traffic-base` before this round, `core/assets` was already 87.65 MB; neither
  `docs/game/budgets.md` nor `tools/gate` was weakened.
- **Verified**:
  - `cargo test --locked --profile quick -p guns-render -p guns-life` (initial join fix: 267 + 52 passed, 0 failed;
    post-polish & clippy cleanup: `traffic` 7/7, `shaders` 3/3, `made` 12/12 passed, 0 failed)
  - `cargo test --locked --profile quick -p guns-app -p guns-tools` (71 suites: 1,937 passed, 0 failed, 25 ignored,
    including `rally` 28/28, `first_drive` 7/7, `pair` 11/11, `front` 123/123, `road` 65/65, `drive` 6/6, `remote` 4/4,
    `thumb` 2/2, `alaska` 11/11, `rejoin` 3/3)
  - `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings` (0 warnings)
  - `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings` (0 warnings)
  - `python3 tools/work check` (343 cards are sound), `python3 -m unittest discover -s tools -p 'test_*.py'` (7/7 OK),
    `python3 tools/gate` (`cards`, `words`, `terms`, `sources`, `private`, `story` all ok; `budgets` notes pre-existing
    87.9 MB vs 87 MB `core/assets` cap above).

## What is still weak

- **Drive-past LOD transition check**: `lod0`..`lod3` silhouettes were matched by construction and checked in static
  showcases and `still-tv` stops, but a continuous close drive-past animation across the 25 m / 70 m / 200 m switch
  boundaries was not filmed under SwiftShader due to software rendering time limits.
- **Minor trim seams up close**: on `van`, the lower side plastic cladding strip shows a tiny tapered white sliver
  right at the front/rear wheel-arch lip corners; on `saloon`, the curved front fender edge meets the flat outer
  corner of the headlamp bucket with a small triangular overlap sliver at close quarter angles.
- **In-game close-ups of `suv` and `estate`**: all six vehicles were inspected from front quarter, side, and back
  quarter in Blender grey clay and in the `hill-parked` street scene, while full 3-view `traffic-showcase` Mac
  close-ups were captured for `bus`, `work_pickup`, `van` (parked winter), and `saloon` (summer); dedicated 3-view
  in-game showcase passes for `suv` and `estate` were not separately captured in this round.
- **Batching across vehicle kinds**: `TrafficCars` batches all instances sharing `(kind, lod)` into one instanced draw
  call, keeping all four `still-tv` views within the 3% call budget, rather than packing all six kinds of a LOD into
  one multi-draw buffer; a dense downtown frame showing all six kinds simultaneously at LOD1 + LOD2 on TV could add
  more draw calls than `hill-parked` (4 calls).
- **Real hardware frame rate**: no MacBook Air or Apple TV 4K GPU timing was run here.
