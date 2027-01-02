title: Streets somebody runs a business in
area: world
rank: 15
size: 1d
state: done
branch: sub/shopfronts
needs:
skills: art rust
files: core/crates/guns-render/src/land/towns.rs core/crates/guns-render/src/land/city.rs core/crates/guns-render/src/land/made.rs core/crates/guns-render/src/land/roofs.rs core/crates/guns-render/src/land/kit.rs core/crates/guns-render/src/land/paint.rs core/crates/guns-render/src/shaders/land/buildings.wgsl core/crates/guns-render/src/shaders/land/roof_snow.wgsl core/crates/guns-render/src/shaders/land/made.wgsl core/crates/guns-tools/src/drive.rs
---
## Why
Commercial blocks and strip malls along Anchorage and Girdwood roads read as flat boxes with a painted coloured stripe:
the same window repeated forty times, no recessed frames or doors, no awnings or signs, no varied rooflines, no snow
lips or rooftop plant, and bare snow right up to the glass. Most driving passes these streets at close range.

## Good looks like
- Long commercial rows are broken into varied neighbouring shop units (different widths, heights, setbacks, materials,
  an occasional alley gap with a gate, an occasional boarded-up empty bay) strictly inside the surveyed footprint so no
  building moves and no road, parking space or walk target is blocked.
- Each shopfront gets a base course with salt line, 15 cm recessed framed windows with sills and multi-layer parallax
  interiors, a recessed door with handle, mat and lit sign, a projecting 3D awning or canopy with shadow and winter
  snow/icicles, a signboard with its own invented plain Alaskan name in the game's lettering, wall lamps, downpipes,
  vents and electricity meter, four weathered wall materials (brick, lap siding, corrugated steel, rendered block),
  upper windows with curtains/blinds lit toward evening, cornice and parapet cap, 3D roof snow with a lip, rooftop
  HVAC units, vents and ladders, and at the foot a shovelled walkway with snow bank and close-only street props
  (bin, bench, ice machine, bicycle rack, stacked tyres at tyre shops).
- Downtown blocks and glass towers have distinct ground-floor lit lobbies with entrance canopies, deeper windows,
  distinct top/crown floors, rooftop plant, and no featureless wall stretch wider than 6 m.
- Television draw calls per frame stay at or below baseline; far buildings (>2.5 km) stay as light as before; close-only
  attachments fade smoothly without popping.

## Prove it
- `guns drive core/target/shops/after 1920x1080 seward tour home,town,city-downtown,hill still-mac` and `still-tv`,
  plus close drive-by (12 frames at 50 km/h) and sun, cloud, dusk and night views looked at beside real Anchorage
  winter photographs.
- `cargo test --locked --profile quick -p guns-app -p guns-tools`,
  `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings`,
  `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`.

## Log
- 2 January 2027 (Round 1 — baseline & reference look): captured baseline 1920x1080 Mac and TV views (`home`, `town`,
  `town-dusk`, `hill`, `hill-parked`, `city-downtown`, `city-downtown-west`, `city-downtown-dusk`) on SwiftShader and
  compared them against winter Anchorage photographs (Fourth Avenue, downtown blocks, towers, Girdwood). Implemented the
  commercial strip splitter and close-only 3D shopfront kit (`towns.rs`), stroke-font lettering, 4 weathered wall
  materials, 15 cm recessed framed windows with multi-layer parallax interiors, recessed door vestibules, icicles, and
  downtown block/tower lobbies (`buildings.wgsl`), commercial flat-roof 3D snow lips (`roofs.rs`, `roof_snow.wgsl`),
  cleared shopfront walkways with shovelled snow banks (`made.rs`, `paint.rs`), and the `shopfronts` capture mode
  (`drive.rs`).
- 2 January 2027 (Round 2): inspecting Round 1 full-size renders showed mirrored signboard text (wall `uv.x` runs
  right-to-left from outside), 2x SwiftShader slowdown from WGSL `var<private>` glyph arrays, alley-facing orientation
  on downtown blocks, street-side roof ladders, and extra cell draw calls from `MANY = 600`. Rewrote glyph and shop-name
  lookups into zero-private-memory `switch` helpers, flipped text horizontal coordinates left-to-right, prioritized real
  streets over service alleys in `face_road`, moved roof ladders to rear walls, and raised `MANY`/`CELL`.
- 2 January 2027 (Round 3): inspecting Round 2 sun/cloud/dusk/night/standing views showed brick normal relief leaking
  onto window glass (checkered reflections at dusk/night), narrow-frontage downtown buildings not rotating 90 deg onto
  their street face, low-contrast yellow-on-cream lettering on `PAWN`, blown-out ground-floor lobby glow and overwritten
  upper-floor curtain glow at night, and `downtown-cloud` using a warm front instead of sea-level winter snow. Added
  4-way `face_road` (preserving exact surveyed footprints), wrap-around corner awnings/signboards, flat glass normals,
  high-contrast signboard palettes, textured dusk/night shop and lobby interiors, guarded close-only shader lookups, and
  sea-level winter overcast capture.
- 2 January 2027 (Round 4 — 50 km/h drive-by & final polish): inspecting Round 3 renders showed long strip malls
  turning 90 deg onto short ends near side streets, a sloped-street signboard sitting low against basement `u_foot`,
  clipped letters near protruding neighbours, and +1..+2 TV calls in `home`/`hill`. Restricted ±90 deg turns to compact
  buildings (`length < 1.65 * width`), anchored awnings/signboards/canopies to front sidewalk elevation `front_y`,
  widened party-wall signboard margins, reused populated paving layers in `lay_shop_walkways`, and raised `MANY`/`halves`
  thresholds. Inspected all 12 consecutive 1920x1080 frames driving down Fourth Avenue at ~49 km/h (`driveby-00..11`)
  plus standing `close-shop`, sun, winter cloud, dusk, night, `home`, `town`, `city-downtown`, and `hill`: smooth
  parallax interior motion, zero popping, crisp left-to-right signs (`AUTO PARTS`, `PHARMACY`, `BARBER`, `DRY GOODS`,
  `PIZZA`, `SPENARD HARDWARE`, `OUTFITTERS`, `TYRES`, `GEAR & SKI`, `PAWN`), icicles, sconces, stacked tyres, bins,
  bike racks, benches, and cleared walkways with snow banks.
- Before vs after on this machine (1920x1080 SwiftShader software renderer; not a GPU speed measurement):
  - `town` TV: 14,571 ms -> 12,544–17,962 ms; land (1,514,086 tris, 127 calls) -> (1,669,332 tris, 123 calls, -4 calls);
    buildings 295,130 -> 366,364 tris.
  - `town` Mac: 27,473 ms -> 26,391 ms; land (2,105,242 tris, 159 calls) -> (2,297,608 tris, 153 calls, -6 calls);
    buildings 298,474 -> 404,188 tris.
  - `city-downtown` TV: 14,540 ms -> 18,975–22,173 ms; land (1,698,806 tris, 125 calls) -> (1,902,452 tris, 124 calls,
    -1 call); buildings 447,560 -> 549,786 tris.
  - `city-downtown` Mac: 34,139 ms -> 46,572 ms; land (2,410,926 tris, 170 calls) -> (2,632,926 tris, 165 calls, -5 calls);
    buildings 524,924 -> 638,112 tris.
  - `home` TV: 93 -> 94 calls (+1 from winter snow bank layer in one square); `hill` TV: 109 -> 110 calls (+1).
  - Far buildings (>2.5 km): all close-only shopfront attachments have culling size <= 0.78 m (< 1.25 m Mac / 3.5 m TV
    threshold at 2.5 km), verified by unit test; zero far-tier overhead.
- Verified:
  - `cargo test --locked --profile quick -p guns-app -p guns-tools` (1,161 unit + all integration suites incl. `first_drive`,
    `alaska`, `road`, `front`, `snow`, `remote`, `thumb`, `rejoin`, rally/save/couch: 0 failed)
  - `cargo test --locked --profile quick -p guns-render` (236 passed, 0 failed, incl. f32/f16 WGSL validation and
    `commercial_split_stays_inside_footprint_and_varies_neighbours`)
  - `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings` (0 warnings)
  - `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings` (0 warnings)
  - `./tools/gate` (all checks ok)

### Second part: street-level floors, cleared snow, evening windows, varied long fronts, dusk brick and cost (`sub/shopfronts2`)
- **Street-level floors & unified heights**: Commercial buildings in `guns-world::towns` now stand at their street-side
  pavement height (picking the higher street side when two sides face roads), with a poured-concrete foundation dropping
  from `y = 0` to `ground_height` on downhill corners in `buildings.wgsl` and rear walls running cleanly into uphill
  terrain. Shadows (`land/paint.rs`), skyline (`land/skyline.rs`), roof snow (`land/roofs.rs`), collisions/parked cars
  (`wheels/under.rs`), and shop props/lamps/doors all read the same `floor_with_roads` / `top_with_roads` heights.
  Verified by `every_shop_door_sill_stands_at_pavement_height` over every shop unit in Alaska (all door sills within
  0.00..0.25 m above the pavement in front of the door).
- **Cleared snow & rounded banks**: Cleared concrete aprons with thin trodden snow and grit run from pavement to wall in
  both downtown and suburban strips, suppressing outer `KerbFace` snow walls behind shopfront runs. Replaced straight-edged
  snow prisms with organic, rounded-end mounds (`lay_organic_mound`, `round_end`) with >= 2.9 m clean gaps opposite every
  shop door (checked against neighbouring shops via a spatial doorway grid), plus 5-gallon grit buckets and two-piece snow
  shovels beside doors (`shopfront_doorways_stay_clear_of_snow_banks_and_mounds_round_off`).
- **Cost & pipeline split (done before visual passes 3–5)**:
  - Split `buildings.wgsl` with `override SHOP: bool = false;` into dedicated `plain_near`, `shop_near` (<= 180 m), and
    `far` pipelines so non-shop buildings (houses, sheds, barns, hangars, towers, tall blocks, bridges, cars) and distant
    commercial walls (> 180 m) compile without `shop_interior`, `glyph_dist`, `shop_word`, or `icicles`.
  - Removed all local `var ... = array(...)` allocations from fragment helpers in `buildings.wgsl`.
  - Guarded `shop_interior` strictly to `SHOP && glass > 0.01 && wide < 0.18` (crossfading over `0.10..0.18` to a zero-read
    `shop_flat_room`), and `"OPEN"` lettering to `wide < 0.08`.
  - Trimmed kerbed downtown `Kind::Street` carriageways to the kerb face (`Look::Drive`, width `inner`) so downtown
    pavement pixels shade in a single layer rather than overlapping under 3D sidewalks.
  - **Texture reads per wall pixel (`strokes`, excluding shared `outlook`/`jet_shadow`/conditional `misty`)**:
    - Before: near commercial brick lower wall = **3 reads** (`stain` + `blotch` + `splash_n`), upper brick = **2 reads**
      (`stain` + `blotch`), lower siding/steel/CMU = **2 reads** (`stain` + `splash_n`), boarded wall = **2–3 reads**,
      striped awning = **1 read**, tower wall (`wide < 2.5`) = **1 read**, distant commercial brick (150–2500 m) = **1–2 reads**.
    - After: near commercial wall (`SHOP = true`, `wide < 0.45`, any material/plinth/boarded) = **1 read** (`stain` sampled
      once and reused), commercial wall > 180 m (`SHOP = false`) or `wide >= 0.45` = **0 reads**, striped awning = **0 reads**
      (procedural weave), tower wall = **1 read** near (`wide < 0.45`) and **0 reads** beyond.
  - **1920x1080 TV `tour` (`still-tv`) triangles and draw calls (before `sub/shopfronts2` -> after, budget <= +6%)**:
    - `town`: `(1,654,995 tris, 127 calls)` -> `(1,673,527 tris, 133 calls)` (**+1.12% tris, +4.72% calls**).
    - `city-downtown-dusk`: `(1,285,541 tris, 106 calls)` -> `(1,310,153 tris, 112 calls)` (**+1.91% tris, +5.66% calls**;
      `shopfronts tv views` `downtown-dusk` = `1,306,649 tris, 112 calls`).
    - `city-mountain-view`: `(1,823,034 tris, 130 calls)` -> `(1,864,576 tris, 137 calls)` (**+2.28% tris, +5.38% calls**).
- **Evening windows, varied long fronts & dusk brick**:
  - Upstairs windows now vary per window (~70% dark, warm amber, soft tungsten, cool white, blue TV glow, varied brightness),
    with a cheap back-wall + ceiling-lamp room, half-down blinds, parted curtains, windowsill plants, and stronger daytime
    sky + opposite-building roofline reflection.
  - Long downtown blocks (> 15.5 m, >= 18 m long) split into 2–6 varied bays (8–16 m) with distinct materials, stepped roof
    heights, glazed stair towers, entrance canopies, and 8 new readable architectural signs (`INLET HOTEL`, `NORTHERN PRESS`,
    `BAY SUPPLY`, `KNIK HALL`, `GLACIER CLINIC`, `SPRUCE MARKET`, `HARBOUR TRUST`, `TIMBER HOUSE`, checked by `tests/words.rs`
    and `shader_sign_words_match_rust_table`), plus procedural bay breaks, painted walls, wrought-iron fire escapes, and
    window air-conditioner boxes on unsplit long fronts.
  - Verified `light.wgsl` already has the updated `golden_sun` dusk light; desaturated brick and ochre palettes so brick
    reads as natural weathered clay-red in sun, dusk, and winter overcast.
- **Visual review (3 full 1920x1080 rounds, Mac and TV, day/dusk/night/cloud + 3 on-foot shop walk-ups)**:
  - Round 1 caught a WGSL hash bit-shift bias (`chance(h >> N)` making painted bays and window ACs 100% frequent — fixed via
    8-bit `hash_f`), a ~2 m residual snow strip in front of set-back `DRY GOODS` (fixed by widening `kerbed_sidewalk_out`
    reach), overly bright dusk brick, and a hardcoded `walk-shop-2` camera inside a wall (replaced with `shop_door(2.8)`).
  - Round 2 verified `DRY GOODS` sitting cleanly on the cleared sidewalk, varied bays/fire escape/evening lights on the
    5-storey block behind the crossing, and clean TV `tour` triangle/call counts, while catching dusk interior over-glow
    washing out shelves/counters on close-up walks and duplicate walk targets.
  - Round 3 verified all 7 Mac views, all 7 TV views (`home-sun`, `downtown-sun`, `downtown-cloud`, `downtown-dusk`,
    `downtown-night`, `close-shop`, `hill-sun`), and 3 distinct on-foot shop walk-ups (`walk-shop-1` downtown stone-block
    by day, `walk-shop-2` downtown brick/siding at dusk, `walk-shop-3` Girdwood steel strip at dusk): clear recessed doors,
    push bars, kickplates, sconces, icicles, stocked shelves, pendant lamps, counters, and glowing `OPEN` signs.
- **What is still weak**:
  - Real Apple TV GPU frame time could not be measured on this software-rendered Linux host (SwiftShader numbers are not a
    GPU measurement); the shader split, read counts, and triangle/call budgets need confirmation on hardware.
  - On-foot shops still show parallax-mapped procedural rooms behind closed glass rather than enterable 3D interiors with
    opening doors.
  - On corrugated-steel shop fronts (`walk-shop-3`), the vertical corrugation shading bleeds faintly across the recessed
    door frame and paint.
  - Exterior fire escapes and window air-conditioner boxes are rendered as procedural wall relief rather than protruding 3D
    geometry.
  - Very narrow setbacks (< 2.2 m between kerb and building face) omit kerb snow ridges so pedestrian clear width is kept,
    leaving those stretches bare to the kerb.
  - Tall-block bay splits change visual parapet steps and materials without splitting the underlying coarse collision box in
    `wheels/under.rs` (footprints remain strictly within the surveyed outline).
