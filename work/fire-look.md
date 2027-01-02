title: Fire that looks like fire
area: world
rank: 41
size: 3h
state: done
needs: fire-in-the-game
skills: rust
files: core/crates/guns-render/src/life/blaze/mod.rs core/crates/guns-render/src/life/blaze/house.rs core/crates/guns-render/src/life/blaze/flames.rs core/crates/guns-render/src/life/blaze/smoke.rs core/crates/guns-render/src/life/blaze/water.rs core/crates/guns-render/src/life/blaze/ice.rs core/crates/guns-render/src/shaders/fire/house.wgsl core/crates/guns-render/src/shaders/fire/flame.wgsl core/crates/guns-render/src/shaders/fire/smoke.wgsl core/crates/guns-render/src/shaders/fire/sparks.wgsl core/crates/guns-render/src/shaders/fire/water.wgsl core/crates/guns-render/src/shaders/fire/ice.wgsl core/crates/guns-render/src/camera.rs core/crates/guns-render/src/lib.rs core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/land/mod.rs core/crates/guns-render/src/land/plants.rs core/crates/guns-render/src/shaders/frame.wgsl core/crates/guns-render/src/shaders/light.wgsl core/crates/guns-render/src/shaders/land/grass.wgsl core/crates/guns-tools/src/fire.rs
---
## Why
The burning shed beside the road had orange puffs and no building. It needs to look like a real shed
burning in Alaskan winter and summer — something people stop the car for from 2 km away, from the road
at 40 m, from a hose at 8 m, and from above — without blowing the Apple TV's budget.

## Good looks like
- **Building (`blaze/house.rs`, `shaders/fire/house.wgsl`)**: built from `fire::House` and `Fire::cells` /
  `Fire::patches` — upright weathered boards with gaps, ribbed corrugated sheet-metal roof on rafters,
  big ajar Z-braced barn door, small mullioned windows that shatter when hot, firewood lean-to with
  stacked split logs, standing stovepipe chimney, snow on the roof that melts downward from heat, ragged
  burn-through holes showing posts/rafters/interior fire, collapsed roof sections and black timber skeleton
  at the end, sun-cast snow shadow, and a two-floor clapboard house layout when given tall `House` sizes.
- **Flames (`blaze/flames.rs`, `shaders/fire/flame.wgsl`)**: volumetric 3D raymarched flame volumes
  (front-to-back emission + absorption, 16 steps on TV/Phone, 20 on Mac, 24 on Ultra — at most 24 steps
  on television even in a flame filling half the picture) that rise, curl with
  wind and detach at the tips, brightest yellow-cream at the foot and darker crimson-soot at the tips,
  never balls or visible turning cards, viewed cleanly from 2 m above as well as from the side.
- **Smoke, steam, sparks (`blaze/smoke.rs`, `shaders/fire/smoke.wgsl`, `sparks.wgsl`)**: heavy brown-black
  rolling smoke over strong fire, thin grey wisps over coals, white steam where water hits, lit warmly
  from below near its foot and by the sun above; a cheap 28-triangle leaning column visible from 2 km;
  rising swirling sparks plus flying `Fire::embers` arcs.
- **Light and shimmer (`frame.wgsl`, `light.wgsl`, `lib.rs`)**: up to 4 flickering `Fire::glows`
  (2 at TV/Phone, 4 at Mac/Ultra, 1 beyond 400 m, zero when no fire is on) reach snow, ground, trees,
  vehicles and walls through `headlamps` / `fire_light`; heat shimmer over the hottest hearth runs at
  Mac/Ultra quality only via `shimmer.wgsl`.
- **Water (`blaze/water.rs`, `shaders/fire/water.wgsl`)**: continuous Hermite-smoothed water ropes per
  nozzle hand breaking into droplets and mist at the far end (thicker for cannons), falling spreading
  curtains for aerial drops, radial splash bursts from `Spray::splashes`, and cold-air mist.
- **Ice (`blaze/ice.rs`, `shaders/fire/ice.wgsl`)**: two-pass smoothed terrain-conforming wet ground
  turning into clear shining ice with noise-warped soft edges (never squares) and mirrored fire
  reflections over snow, plus organically clustered growing icicles along the eaves from `Patch::ice`.
- **Tree clearing (`land/plants.rs`)**: nothing grows within 14 m of the shed and the road side stays
  open for drivers.

## Cost (counted in software rendering — NOT measured on a graphics card)
Hard caps per quality tier (zero draw calls, zero triangles, zero corners and zero lights when no fire is active;
beyond 400 m: 1 leaning smoke column of 28 triangles / 30 corners / 1 call and 1 glow):

| Tier | Flame volumes (steps) | Smoke/steam puffs | Sparks | Water drops/splashes | Lights | Shimmer |
|---|---:|---:|---:|---:|---:|---|
| `Quality::TV` / `PHONE` | 56 (16, <= 24) | 72 | 84 | 96 | 2 | off |
| `Quality::MAC` | 110 (20) | 140 | 200 | 180 | 4 | on |
| `Quality::ULTRA` | 160 (24) | 200 | 320 | 260 | 4 | on |

Counted across every quality tier (`guns fire speed 960x540`, `3-hosed` 15 MW shed with 2 jets, steam and ice —
counted in software rendering via SwiftShader, **not measured on a graphics card**):

| Tier | View | Draw calls | Tris | Corners | Flame steps | Flames % | Smoke % | Flames+Smoke % |
|---|---|---:|---:|---:|---:|---:|---:|---:|
| `Quality::PHONE` | Near (8 m) | 9 | 4,278 | 7,581 | 16 | 5.2% | 11.2% | 15.5% |
| `Quality::PHONE` | Road (40 m) | 9 | 4,140 | 7,411 | 16 | 0.7% | 8.7% | 9.2% |
| `Quality::PHONE` | Far (600 m) | 1 | 28 | 30 | 16 | 0.1% | 0.7% | 0.8% |
| `Quality::PHONE` | Far (2 km) | 1 | 28 | 30 | 16 | 0.0% | 0.1% | 0.1% |
| `Quality::TV` | Near (8 m) | 9 | 4,278 | 7,581 | 16 | 5.2% | 11.2% | 15.5% |
| `Quality::TV` | Road (40 m) | 9 | 4,140 | 7,411 | 16 | 0.7% | 8.7% | 9.2% |
| `Quality::TV` | Far (600 m) | 1 | 28 | 30 | 16 | 0.1% | 0.7% | 0.8% |
| `Quality::TV` | Far (2 km) | 1 | 28 | 30 | 16 | 0.0% | 0.1% | 0.1% |
| `Quality::MAC` | Near (8 m) | 9 | 4,468 | 7,919 | 20 | 5.4% | 10.7% | 14.7% |
| `Quality::MAC` | Road (40 m) | 9 | 4,330 | 7,749 | 20 | 0.8% | 4.5% | 5.1% |
| `Quality::MAC` | Far (600 m) | 1 | 28 | 30 | 20 | 0.0% | 0.7% | 0.7% |
| `Quality::MAC` | Far (2 km) | 1 | 28 | 30 | 20 | 0.0% | 0.1% | 0.1% |
| `Quality::ULTRA` | Near (8 m) | 9 | 4,468 | 7,919 | 24 | 5.4% | 10.7% | 14.7% |
| `Quality::ULTRA` | Road (40 m) | 9 | 4,330 | 7,749 | 24 | 0.8% | 4.5% | 5.1% |
| `Quality::ULTRA` | Far (600 m) | 1 | 28 | 30 | 24 | 0.0% | 0.7% | 0.7% |
| `Quality::ULTRA` | Far (2 km) | 1 | 28 | 30 | 24 | 0.0% | 0.1% | 0.1% |
| Any | No fire active | 0 | 0 | 0 | — | 0.0% | 0.0% | 0.0% |

Note: the 0.1% flame diff at 600 m on `phone`/`tv` is auto-exposure drift between captures (zero flame geometry
is drawn past 400 m). Total fire footprint (including house, water, steam and ice) at 1920 × 1080 (`3-hosed`):
road 40 m covers 31.6% on TV / 27.5% on Mac; close 8 m covers 90.3% on TV / 90.1% on Mac. Frame times must
still be measured on real Apple TV and Mac graphics hardware.

## What rounds of pictures showed, and what is still weak
- **Round 1 -> 2**: Replaced crossed-card flames (which showed X-stars from above and spiky cones from
  8 m) with volumetric 3D raymarched flame boxes; fixed night auto-exposure blowout on walls and snow;
  added real shed snow shadows; darkened smoke and tightened underlighting to the column foot.
- **Round 2 -> 3**: Sharpened 3D flame turbulence with ridged noise; replaced spaghetti char-crack
  contours with velvet-black charcoal and sparse grain checks; packed firewood logs tightly; smoothed
  ice rink edges with two-pass blur and noise fingers; softened steam puffs.
- **Round 3 -> 4**: Lifted and radially cupped flame box feet to remove straight diagonal roof/wall
  clipping stripes; dulled wet/iced vertical timber environment roughness so it no longer shows a faint
  horizon line across barn boards; added real knockdown staging for coals-in-the-dark and day-after.
- **Full-suite 1920 × 1080 pass (`tv` & `mac`, day / dusk / night across `guns fire`, `guns fire-drones`,
  `guns hillfire`, `guns engine`, two rounds)**:
  - **Pass 1 -> 2**: Fixed the hard-edged ground square round the burning cabin in drone views (custom
    cameras now re-run `show_fire` from the camera eye and `BlazePass::shadows` uses rounded soft
    `coach_shadow` footprints). Fixed razor-sharp diagonal straight edges across wildfire and shed smoke
    caused by `@interpolate(flat)` on `PuffV::info` (where per-corner `above_r` clipped one triangle of
    each quad while leaving the other opaque), `@interpolate(flat)` on `ColV::tint`/`under`, and
    per-station `right` flipping in `smoke.rs::build_column`. Re-rendered and inspected at full 1920 × 1080
    on both `tv` and `mac`: hard cabin square and diagonal smoke seams are gone.
- **Still weak (for future polish)**:
  - In `7-collapse-8m` (very close up after 70% collapse), wind-sheared interior flame boxes can still
    poke slightly out through the lower front wall before leaning back, leaving a thin glowing horizontal
    seam along the lower boards (fixing this cleanly requires reading the scene depth buffer inside the
    flame pass).
  - Aerial water drops (`guns hillfire` `07-bucket-open`, `11-scooper-drop`, `14-split-screen`) still read
    as clustered opaque white puffs rather than translucent mist and falling streaks, and the soaked
    firebreak overlay in `12-wet-strip` shows a straight grid-aligned outer border where ground wetness stops.
  - On steep forested ridges (`03-front-cabins`, `07-bucket-open`), wildfire ground flame bases stop
    crisply against silhouetted spruce crowns and terrain slopes.
  - Water ropes near the nozzle at 8 m still read soft against bright snow without high-pressure core
    refraction/caustics or frozen spray glaze on nearby spruce boughs (beyond the shed's own posts/eaves).
  - Frame times were **not measured on a graphics card** (all counts and pixel shares above are from
    software rendering via SwiftShader); real Apple TV and Mac GPU profiling is still needed to verify
    the 16-step TV raymarch stays comfortably within the 16.7 ms frame budget alongside the ski hill.

## Prove it
- `cargo test --locked --profile quick -p guns-render --lib pass_shaders_validate`
- `cargo test --locked --profile quick -p guns-render -p guns-tools -p guns-app`
- `cargo clippy --locked --workspace --all-targets --profile quick -- --deny warnings`
- `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`
- `python3 tools/gate`
- `./gpu-env target/quick/guns fire target/fire4 1280x720 mac` (and `tv`)
