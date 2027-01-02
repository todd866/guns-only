title: Drone race cast: machines, drivers, drones, yard and loose parts
area: world
rank: 110
size: 3h
state: done
needs:
skills: rust, art
files: core/crates/guns-life/src/picture.rs core/crates/guns-models/src/living/shape.rs core/crates/guns-models/src/living/mod.rs core/crates/guns-models/src/living/derby_machines.rs core/crates/guns-models/src/living/derby_people.rs core/crates/guns-models/src/living/derby.rs core/crates/guns-render/src/shaders/life/pose.wgsl core/crates/guns-tools/src/derby_cast.rs core/crates/guns-tools/src/main.rs
---
## Why

The weekend drone race around a neighbour's property needs every vehicle, driver, home-made drone, yard structure, spectator and crash-debris piece built in code so the race reads at a glance at both television and Mac quality without adding files to `core/assets`.

## Good looks like

- Six distinct machines with worn paint, dirt and salt on lower flanks, a dent, a mismatched donor panel, duct tape and race numbers only (no words, flags, brands or real people):
  - Lifted Kodiak pickup on giant mud tyres (`DerbyMonsterWheel`), twin chrome exhaust stacks behind the cab, toothed front snow-plough blade and an old sofa bolted in the bed (`DerbyPickupKit`).
  - Mountain snowmobile with plywood shark fin, plywood nose flames and strapped milk crate behind the seat (`DerbySledKit`).
  - New quad bike (`DerbyQuad`, `DerbyQuadBars`, `DerbyQuadWheel`) with fat balloon tyres, front and rear steel racks, handlebars, bull horns on the front rack and rider seated astride.
  - Kart with a white slatted garden chair seat and red push-lawnmower engine with pull cord sticking out behind (`DerbyKartKit`).
  - Buggy with external galvanised scaffolding-pipe cage and a white enamel bath tub strapped on the roof heaped full of snowballs (`DerbyBuggyKit`).
  - True-size RC car with a 1.9 m whip aerial and pennant flag, cheerful plastic toy driver popping out of the roll cage, and far-too-bright front LED bar (`DerbyRcKit`), plus a handheld radio transmitter (`DerbyTransmitter`) for the owner on the barn roof.
- Driver eyes, glass, and wheels stay at each vehicle's real hard points; unit tests verify forward sightlines and wheel sweep at full steer and full travel.
- Six adult drivers (three women, three men) on the explorer rig (`explorer::rig`, joints 12..=15) with distinct silhouettes and friendly exaggerated faces: big beard and ear-flap cap; grey plait and leather welding apron; very tall and thin with ski goggles; round in a hi-vis overall with a handlebar moustache; young in a pink snowsuit and fur hat; old man in a dressing gown over striped thermals and tall green rubber boots.
- Four home-made 0.9 m drones (`DerbyDroneChaser`, `DerbyDroneSplatter`, `DerbyDroneTow`, `DerbyDroneUmbrella`) readable by colour and outline from below and behind at 4 m and 15 m, with fast blurred rotors and a single `pose[0]` (0..1) action channel for the boxing glove spring, tipping bucket, winch tow hook, and folding garden umbrella.
- Open-ended grey board barn (5.5 m wide inside, roof snow and interior lamps, ridge platform for the RC owner), start arch with tractor lamps and overhead string bulbs, tyre and bale walls in seasonal snow (snow caps hide in summer when `pose[1] > 0.5`), oil-drum fire with flames and rising sparks, lamp strings, camp chairs, sledges, soup trailer with open serving awning and steam, and eight crowd figures in three poses (cheering, warming hands, holding a glowing telephone).
- Seven standalone loose crash parts: fur hat, cap, hub cap, bent bumper, battered door, garden chair and straw bale.
- Every shape provides Near (Mac, at most 9,000 tris), Middle (TV, at most 700 tris) and Far (at most 300 tris) geometry, builds cleanly for `wasm32-unknown-unknown`, and passes `guns derby-cast OUT SIZE mac|tv` visual inspection.

## Prove it

- `cargo test --locked --profile quick -p guns-models -p guns-render -p guns-life`
- `cargo test --locked --profile quick -p guns-app -p guns-tools`
- `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings`
- `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`
- `./gpu-env target/quick/guns derby-cast target/derby-cast 960x540 mac` and `640x360 tv`
- `python3 tools/gate`

## Done

Rendered and inspected two full rounds of `guns derby-cast` pictures in `core/target/derby-cast/` (both `mac` at 960x540 and `tv` at 640x360) across winter day, winter dusk and summer day.

### What we saw and fixed between rounds

- **Round 1 findings**:
  - `Season.white = 1.0` turned on whiteout fog in the first test captures; fixed to `white = 0.0` so sunlit winter snow and dusk skies read cleanly.
  - Airborne drones cast floating square contact shadow boxes in the sky because they were not listed in `Body::is_aloft()`; fixed in `guns-life/src/picture.rs`.
  - Sphere pole vertices produced black dot artifacts on ears/cheeks; fixed by clamping sphere elevation 0.06 rad off the poles.
  - Pickup sofa backrest cushions looked boxy and duct tape stuck out on the arm; reshaped into tapered reclined slabs and a flush tape wrap.
  - Snowmobile cowl race number floated awkwardly on the curved nose and skis sat low in snow; moved race number `07` flush onto both sides of the plywood shark fin and set proper ride height.
  - Quad mudguards looked slab-like; rebuilt with sloped wheel-arch slabs and moved number `23` clear of the front fender lip.
  - Buggy bath tub rust patch protruded as a block; replaced with a flush rust face and lengthened the tub profile.
  - RC car toy figure was hidden inside Odyssey's tinted cabin canopy; popped the toy driver out of the open top roll cage holding a tiny wheel while staying behind the roof camera eye.
  - Back-of-head hair on the hi-vis and dressing-gown drivers looked like a rectangular brick; replaced with curved rounded hair tufts, brought the welder's grey plait forward over her chest, added coat belt/pockets to the bearded driver, and lowered seated arms in `pose.wgsl` so hands meet steering rims.
  - Tyre and bale wall snow caps looked like flat white planks; replaced with sloped snow pillows and contoured tyre caps.
  - Loose hub cap and cap partially sat in the snowpack; tilted the chrome hub cap at 35 deg to catch the sky and thickened the cap silhouette.
  - Dusk sun at 4.5 deg was still bright golden hour; lowered to -1.2 deg twilight so barn lamps, tractor start lights, festoon strings, fire barrel, soup counter, RC LEDs and crowd phone screens glow unmistakably.

### What is still weak

- The snowmobile's front skis in the static `derby-cast` pose still sit slightly ahead of the hull's yellow A-arm tips when placed without the live suspension rig; the live vehicle assembly in `guns-app/src/wheels/sled.rs` places skis from wheel contact points.
- Seated driver legs in `pose.wgsl` use one shared crouch/astride IK preset across all six body types rather than per-machine pedal targets, so the round hi-vis driver's knees sit tight against the kart steering column and the bearded driver's elbows clip slightly near the Kodiak door trim at extreme angles.
- Crowd people use static poses rather than subtle cheering/sway animation loops, and the fire drum sparks are static glowing cubes paired with puff smoke rather than individually rising GPU particles.
- Software rendering on Linux verifies geometry and lighting but does not measure Apple TV or Mac GPU frame time; device timing remains open.
