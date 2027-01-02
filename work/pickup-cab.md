title: Finish the pickup cab interior and put it in the game
area: world
rank: 15
size: 3h
state: done
needs: workshop
skills: art, rust, graphics
files: tools/workshop/parts/ tools/workshop/layouts/ tools/workshop/build.py core/assets/models/pickup_cab.glb core/assets/models/pickup_cab_light.glb core/assets/models/pickup_cab_color.webp core/assets/models/pickup_cab_detail.webp core/crates/guns-render/src/shaders/cab.wgsl core/crates/guns-render/src/jets/ core/crates/guns-app/src/craft.rs core/crates/guns-app/src/wheels/ core/crates/guns-app/src/app.rs core/crates/guns-app/src/screen.rs core/crates/guns-web/src/lib.rs apps/web/main.js core/crates/guns-tools/src/drive.rs
---
## Why
Every car inside is still drawn from flat-coloured boxes while the aircraft cockpits use textured, daylight-shaded meshes. Bringing the pickup's workshop cab into the game gives the driver a grounded, two-tone working-truck interior with real dials, moving controls, and consistent day, dusk, night, snow, and two-player split-screen rendering.

## Good looks like
- The six defects found in `pickup_iter3` / `pickup_truth.png` are fixed:
  - no maker-like badge on the wheel hub (sculpted vinyl horn pad with perimeter crease and small debossed horn icon);
  - slim ~28 mm steering wheel rim leaving all four gauges unobstructed;
  - genuinely flat, stacked tan work gloves with cuffs on the passenger dash beside the thermos;
  - two-tone working-truck cabin (dark charcoal grained upper dash, chrome trim strip, warm saddle-tan lower dash and door inserts, patterned tweed bench seat, warm stone pillars, light parchment headliner);
  - clean UV unwrap and normals in the exported GLBs with no streaks or cross-object bake bleed;
  - consistent 5-speed manual transmission (`1 2 3 4 5 R` + `4HI`) matching the truck gearbox in `wheels/motor.rs`.
- In the game, seated pickup views draw the textured cab through `guns-render/src/jets/` (`cab.rs` + `cab.wgsl`) with baked daylight (`guns shade --grow 0`), keeping the original `ride_of` eye, dash height, and road sightlines.
- Moving parts follow the live car state: steering wheel, four dial needles, manual gear window, windscreen wipers in rain/snow, turn-signal and wiper stalks, clutch/brake/accelerator pedals, 5-speed H-pattern gear lever, 4WD range lever, handbrake, ignition key, hanging spruce charm, and travel mug.
- Driver hands and sleeves stay on the wheel, exterior chase view is unchanged, two-player split screen draws each player's cab independently, and background loading via `Craft::Pickup` falls back silently to the flat interior until loaded or on failure.
- TV uses the light model (`pickup_cab_light.glb`) and a 512x512 dial sheet; both WebP maps stay under 2.5 MB combined and `tools/gate` passes `docs/game/budgets.md`.

## Prove it
- Inspect `core/target/shop/pickup_truth_final.png` from `tools/workshop/truth.py` on the final shaded `pickup_cab.glb`.
- Inspect seated pickup renders (`guns drive target/shop/cab/seats 1280x720 seward pickup-cab mac` and `tv`: day, dusk, night, snow, and 2-player split screen) and `guns player` (`alaska-palmer`, `alaska-knik` on `mac` and `tv`).
- Pass `python3 tools/gate`, `cargo test --locked --profile quick -p guns-app -p guns-tools`, `cargo test --locked --profile quick -p guns-render cab`, `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings`, and `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`.

## Log
- Export & texture findings:
  - Root cause of `pickup_truth.png` smeared UV streaks: the earlier `pickup_cab.glb` had been exported via `build.py --export` (fallback triplanar mapper + procedural `atlas.py`) rather than `materials.py` + `finish.py`.
  - Finding for `shop-surface` (`tools/workshop/finish.py`, left untouched): `finish.py` packs UV islands with `uv_margin_px = 4` px and then calls multi-object `bpy.ops.object.bake(margin=16)`. Because Blender bakes selected objects sequentially, later objects' 16 px margin bleeds over neighbouring UV islands within 12 px (causing tan dash streaks on the charcoal wheel rim). Worked around in `tools/workshop/build.py` (`bake_clean_and_pack`) by joining copies of all opaque meshes into one temporary bake mesh so Cycles computes a single global UV coverage mask.
- Final shaded assets (`guns shade --grow 0`):
  - `pickup_cab.glb`: 951 KB, 17,561 triangles, 27,752 vertices (`shade mean=0.68 max=255`).
  - `pickup_cab_light.glb`: 577 KB, 9,643 triangles, 16,468 vertices (`shade mean=0.63 max=254`).
  - `pickup_cab_color.webp`: 569 KB (2048x2048); `pickup_cab_detail.webp`: 624 KB (2048x2048 lossless); combined WebP pair = 1.19 MB (under 2.5 MB limit).
  - `python3 tools/gate` passes all checks (`core/assets` 83.6/84 MB, `core/assets/models` 26.0/26 MB).
- Picture review (`pickup_truth_final.png` vs in-game `mac` and `tv` renders):
  - `pickup_truth_final.png`: clean two-tone dash/doors/pillars, slim rim clearing all four gauges, sculpted horn pad with seam and debossed horn icon, flat stacked work gloves, hanging spruce charm, zero UV streaks or bleed.
  - In-game `mac` and `tv` (`day`, `dusk`, `night`, `snow`, `split`): eye height, hood sightline, exterior wing mirror, and driver hands on the wheel match the game's driving view. All four needles and the `1 2 3 4 5 R` + `4HI` window read true to the live car (verified 30 MPH on both HUD and speedometer needle in split screen, ~26 MPH / 4,100 RPM in 2nd gear in day/dusk, 78% fuel, 48% temp). Dusk and night show warm incandescent amber dial illumination and subtle cabin spill; snowfall sweeps both wipers cleanly mid-stroke; 2-player split screen renders independent cabs and gauges in each pane with the exterior Kodiak truck unchanged ahead on the road.
  - Compared beside `pickup_truth_final.png`: real-time rendering trades Cycles multi-bounce reflections in the rearview mirror and brushed chrome for baked daylight + single directional shadow, while gaining live procedural `cab.wgsl` dials, moving wipers/needles/hands, headlights, and snow. On TV, the 9,643-tri light model and 512x512 dial sheet show slight rim faceting on the upper arc and softer glove creases while keeping every dial legible.
- Apple TV GPU cost note:
  - All renders on this worker ran under software Vulkan (`gpu-env`), which cannot establish real Apple TV GPU frame time against the `<= 0.4 ms` budget. TV uses the 9,643-tri light mesh and 512x512 dial sheet (one 2D dial pass + one instanced cab solid draw + canopy glass draw); real hardware timing on Apple TV is still needed before release.
- Joined with the other cockpits (2 January 2027):
  - The cab is drawn by a program of its own (`WHOSE == IN_CAB` in `jet.wgsl`), as every cockpit is. At night the lamps behind the dials light the brow, the wheel and the column.
  - The rear mirror was an empty pane. It has the silver of the old one now (`Shape::TruckMirror`), with the road behind in it.
  - At dusk the pillar glowed red because the low sun did, everywhere. `golden_sun` in `light.wgsl` keeps its brightness and takes most of the red away.
  - The television's model has the wheel of the full one (`tools/workshop/transplant.py`): 10,249 triangles.
  - The picture tools asked for the cab in a way it is no longer fetched, so the last pictures had been of the old cab. They ask as the apps do now.
