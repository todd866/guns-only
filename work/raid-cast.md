title: Red arctic machines the attack helicopter fights
area: helicopters
rank: 115
size: 3h
state: done
needs:
skills: rust, wgsl
files: core/crates/guns-app/src/wheels/mod.rs core/crates/guns-life/src/picture.rs core/crates/guns-models/src/living/mod.rs core/crates/guns-models/src/living/raider_parts.rs core/crates/guns-models/src/living/raiders.rs core/crates/guns-models/src/living/shape.rs core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/life/passing.rs core/crates/guns-render/src/shaders/life/pose.wgsl core/crates/guns-tools/src/life.rs core/crates/guns-tools/src/main.rs core/crates/guns-tools/src/raid_cast.rs
---
## Why

The attack helicopter needs heavy, factory-built, uncrewed machines to fight across Alaskan snow, river mud, and autumn woods that read clearly from 800 m away by outline, colour, and narrow pale-red light, and feel grounded and mechanical up close.

## Good looks like

- Five procedural machines in `guns-models/src/living/raiders.rs` and `raider_parts.rs` with no files added to `core/assets/`, worn dark fire-engine red over grey metal, pale factory numerals, black rubber, hydraulics and cables, snow and mud on lower parts, ice on edges, and one narrow pale-red face light that turns toward its target:
  - `Shape::RaiderWalker` (6 m tall): reverse-knee legs with clawed ice feet, engine-house hull, twin shoulder guns, turning head, weighted walk cycle, turn on the spot, crouch to shoot, hit-plate loss + stagger, and sideways fall lying on the ground.
  - `Shape::RaiderHull` (12 m long): amphibious chined boat bow, running grouser tracks, folding bow ramp, open well deck for two walkers, turning top ring gun, hit plate, stern water-jet shrouds, and documented water-runoff scuppers (`HULL_RUNOFF`).
  - `Shape::RaiderDrone` (3 m across): three shrouded rotor rings, slung wasp body, turning chin gun + light, flight pitch/roll lean, and removable hit cowling.
  - `Shape::RaiderTower` (14 m tall): four mud-auger outrigger legs, 3-part telescoping mast controlled by one number (`pose[0]`), turning head with radar dish and twin long barrels, sagging power cable to a generator box, and removable base shroud.
  - `Shape::RaiderCrane` (32 m tall): ten-storey four-legged dockside walker crane straddling railway and road (`15.6 m` foot span), 4-beat crawl gait, per-knee state (`crane_knees(fl, fr, rl, rr)` for whole, hit, broken — clear from 300 m, kneels at 2+ broken, collapses boom across road at 4 broken), slewing deck + wheelhouse + front boom with lights + swinging cables and grab.
- Five wrecks (`RaiderWalkerWreck` .. `RaiderCraneWreck`) and five loose flying parts (`RaiderPartFoot`, `RaiderPartPlate`, `RaiderPartBarrel`, `RaiderPartRing`, and `RaiderPartHead` with its narrow pale-red light still lit).
- All 15 `Raider...` shapes grouped in one contiguous block at the end of `Shape` and one contiguous block in `pose.wgsl`, with one documented `pose` number per movement.
- Triangle budgets met on all three LOD tiers (near at most 9,000, crane at most 16,000; middle at most 1,500; far at most 300) with 3-tier LOD batching in `guns-render/src/life/`, building cleanly for `wasm32-unknown-unknown`.
- Picture inspection command `guns raid-cast OUT [WIDTHxHEIGHT] [mac|tv] [FILTER]` rendering every hero view beside a pickup and person, the 8-frame walker walk + pose strip, 100/300/800 m helicopter range checks against snow, mud, and autumn, dusk lights, hit states, wrecks, crane knee progression, and loose parts.

## Prove it

- Unit tests:
  - `guns-models`: `living::raiders::tests` (6 tests checking near/mid/far triangle budgets, bounding dimensions, straddle span, ground contact, `crane_knees` packing, and lit detached head emissive vertices) and `models_stand_on_the_ground_and_are_light`.
  - `guns-render`: `pass_shaders_validate_in_both_precisions` (validates `pose.wgsl` in both float precisions).
  - Full workspace tests (`guns-models`, `guns-render`, `guns-life`, `guns-app`, `guns-tools`), `cargo clippy --locked --workspace --all-targets --profile quick -- --deny warnings`, `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`, and `python3 tools/gate`.
- Four visual review rounds via `guns raid-cast target/raid-cast` (`mac`) and `guns raid-cast target/raid-cast-tv` (`tv`), inspecting every rendered sheet at full size.

## Done

Implemented across nine commits on `sub/raid-cast` and visually reviewed across four full render rounds (`mac` and `tv` profiles in SwiftShader software rendering):

- **Triangle counts (near / mid / far)**:
  - `RaiderWalker`: 3,662 / 824 / 204
  - `RaiderHull`: 3,450 / 1,174 / 156
  - `RaiderDrone`: 1,570 / 870 / 240
  - `RaiderTower`: 3,552 / 1,452 / 228
  - `RaiderCrane`: 4,404 / 1,356 / 272
  - Wrecks: 364 to 1,260 near / 364 to 790 mid / 36 to 76 far; loose parts: 60 to 164 near / 32 to 48 far.
- **What was seen and fixed across four visual rounds**:
  - **Round 1 -> Round 2**: Deepened the red palette from bright primary red to worn dark fire-engine crimson (`RED = [0.23, 0.012, 0.009]`); fixed `+Z`/`-Z` stencil right-vectors so factory numerals read left-to-right on every face; added Walker front radiator grille and bull-bar; swept Hull bow forward, made bow ramp meet the ground flush, and cleared track wheel overlap; fixed Drone pitch lean sign so positive `pose[0]` leans nose-down into flight and increased rotor ring sides to 20; closed a 0.40 m Stage 2-to-3 telescoping air gap on Tower; cantilevered Crane wheelhouse below the boom heel to clear an intersection and replaced solid knee end-caps with 360-degree glowing lantern orbs so knee states read clearly from 300 m.
  - **Round 2 -> Round 3**: Added Walker hip mudguards, outer knee armour plates, rear horizontal fuel drums, and raised fallen body clearance (`+0.36 * fall`) so the fallen pose rests on top of the tarmac; added Hull bow chine strakes, aft bridge safety handrails, and observation slits; added Drone pinched wasp waist, rear winglets, and bolder far-LOD rings; added Tower rear dish structural ribs; framed Crane glowing knee cores with open dark-steel guard hoops so intact, hit (dimmed/pulsing), and broken (dark cage) knees read unmistakably at close range and at 300 m.
  - **Round 3 -> Round 4**: Added twin recessed stern water-jet thruster shrouds, towing bollards, and stern stencil `12` to the Hull back; replaced the Drone's stepped waist cylinder with a tapered petiole collar, dorsal spine ridge, and cleaner thorax strut attachments; tightened Crane collapsed hoist length (`0.80`) so the grab rests cleanly under the boom tip without poking into the ground; verified `Quality::TV` range and dusk shots at 100, 300, and 800 m over snow, Knik river mud, and autumn woods.
- **What is still weak or unmeasured**:
  - All renders ran under SwiftShader software rendering with no Apple TV or Mac GPU hardware present, so real 24-unit TV frame-time performance was not measured (only triangle budgets and instanced batching were verified).
  - At 800 m from 40 m helicopter altitude, the 3 m Drone subtends only a few pixels on screen, so while Crane, Tower, Hull, and Walker remain distinguishable by outline and colour at 800 m over snow and river mud, the small Drone becomes clearly recognisable closer to 300-500 m (or against snow/dusk via its pale-red light and motion).
  - At the chosen autumn backdrop coordinates (`-33770, -7240`), the 800 m camera passes over the north base hangars so the lower silhouettes of the shorter machines are partly behind a foreground hangar roof at 800 m (fully clear at 100 m and 300 m).
  - Spark emitter positions (`WALKER_SPARK_AT`, `HULL_SPARK_AT`, `DRONE_SPARK_AT`, `TOWER_SPARK_AT`, `CRANE_KNEE_SPARKS`) and water-runoff scuppers (`HULL_RUNOFF`) are exposed as constants for the raid simulation branch (`sub/gunship2`) to drive particles; no live spark or water-drip particle emitter is wired inside `guns raid-cast`.
