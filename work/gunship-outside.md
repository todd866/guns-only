title: Sculpt the attack helicopter exterior and apron fuel trucks
area: helicopters
rank: 46
size: 3h
state: done
needs: helicopter-raid
skills: rust, graphics, blender
files: tools/workshop/layouts/gunship_body.toml tools/workshop/parts/gunship/ core/assets/models/gunship_lod0.glb core/assets/models/gunship_lod1.glb core/assets/models/gunship_lod2.glb core/assets/models/gunship_color.webp core/assets/models/gunship_detail.webp core/assets/scenery/scenery.gws core/crates/guns-models/src/living/mod.rs core/crates/guns-models/src/living/living_shade.bin core/crates/guns-render/src/jets/mod.rs core/crates/guns-render/src/jets/rotors.rs core/crates/guns-render/src/shaders/jet.wgsl core/crates/guns-render/src/shaders/rotor.wgsl
branch: sub/gunship-outside
---
## Why

The player looks at the attack helicopter from behind for the whole raid, on the apron before it, and in the pictures after it. While both seats inside were already detailed, the outside was an 8,020-triangle procedural shell with smooth egg engines, flat box exhausts, a plank tail, a ball nose with three pipes, untwisted stick blades, floating glass in wire bars, painted rivets, a 2 KB empty detail sheet, a thick orange-brown spinning tail-rotor ring and brown main-rotor smear, and plain box fuel trucks behind it on the apron.

## Good looks like

- Real-size heavy two-seat tandem attack helicopter layout in `tools/workshop/layouts/gunship_body.toml` and modular Blender 5.2 part builders in `tools/workshop/parts/gunship/` (`surface.py`, `fuselage.py`, `propulsion.py`, `tail.py`, `rotor_gear.py`, `build_gunship.py`): 14.98 m fuselage, 14.63 m four-blade main rotor, 3.90 m to rotor head top, 4.43 m to radar dome top.
- Sculpted airframe geometry: narrow flat-slab fuselage with crisp belly keel, stepped tandem cockpit with flat laminated glass panes in thin frames, seals, 16 mm thickness reveal, right-side doors with hinges and latches, mist-coloured anti-glare brow, long cheek fairings with recessed louvres and raised hatches, dual-turret nose optics on a collar, chin autocannon on a cradle with recoil springs, belt chute and slotted muzzle, twin squarish high engine nacelles with round intakes, bullet cones, nose gearboxes and wide ribbed upturned exhaust boxes with dark inner cavities, stub wings with flap gaps, wingtip lamps, twin pylons per side, outer 19-tube rocket pods with real hex launch holes and inner auxiliary fuel tanks with cruciform fins, trailing-arm main legs with shock struts, drag links, grooved tyres and disc brakes, slim tail boom with dorsal spine and ventral bulge, castering tail wheel on a fork, swept airfoil fin, hinged stabilator, narrow-X four-blade tail rotor on a gearbox, detailed rotor head (hub, swashplate, pitch links, dampers, cuffs), cambered airfoil blades with 8° washout twist, 0.50 m static droop, 20° swept tips and pale titanium leading edges, radar dome on its mast, antennas, boarding steps, grab handles, upper and lower cable cutters, and lamp housings.
- Baked 2048 × 2048 `gunship_color.webp` (RGB colour, A roughness) and `gunship_detail.webp` (RG OpenGL tangent normals, B ambient occlusion, A metallic; saved with `exact=True` so normals in non-metallic areas are never lost): single-tone matte dark olive with sun-bleached upper faces, 2 mm panel gaps, flush rivet rows, subtle oil-canning waves, darker hinges, exhaust and gun soot, oil streaks under engines, scuffed steps, worn hatch edges, dried winter slush on belly and wheel wake, and our own stencils (`STEP`, `NO STEP`, data plate, yellow-black `DANGER KEEP CLEAR` and `DANGER TAIL ROTOR`) with zero real-world names, units, or tail numbers.
- Exact GLB node contract preserved (`loc_eye`, `loc_light_red`, `loc_light_green`, `loc_light_white`, `body`, `tailplane`, `optics`, `mount`, `leg_main_l`, `wheel_main_l`, `leg_main_r`, `wheel_main_r`, `leg_tail`, `wheel_tail`, `mast`, `rotor`, `blade_1`..`blade_4`, `tail_rotor`) plus articulated crew helmets (`head_front`, `head_rear`) matching the cockpit helmets and turning with the sight (`Turning::CrewHead` in `jets/rotors.rs`). Interior seat views (`pilot`, `front`) remain unchanged.
- Faint, thin, neutral-grey spinning rotor blur in `jets/rotors.rs` and `shaders/rotor.wgsl` that blends gently against a bright sky with no orange-brown ring or brown smear.
- Subtle winter snow dusting on upper painted faces (`SKIN`) when parked on the apron (`jets/mod.rs`, `shaders/jet.wgsl`), excluded from glass, blades, the enclosed cockpit interior, summer, and flight.
- Upgraded apron fuel trucks in both `core/assets/scenery/scenery.gws` (`tools/workshop/parts/gunship/build_fuel_truck.py`, preserving the `TREESHT1` baked tree-atlas trailer) and `Shape::FuelTruck` (`core/crates/guns-models/src/living/mod.rs` with re-baked `living_shade.bin`): real recessed windscreen and side windows, mirrors, cab boarding steps, grille, steel bumper, headlamps, amber roof beacon, elliptical tank with stiffening bands, top non-slip walkway, fill domes, safety guardrails, rear access ladder, side hose cabinet, and red-white conspicuity tape, within twice the previous triangle count.
- All assets remain strictly inside `docs/game/budgets.md` (`core/assets` <= 87 MB, `core/assets/models` <= 29 MB) with zero trees cut and zero view distance shortened.

## Prove it

Run `python3 tools/gate`, `cargo test --locked --profile quick -p guns-models -p guns-render -p guns-app -p guns-tools`, `cargo clippy --locked --workspace --all-targets --profile quick -- --deny warnings`, `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings`, and `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`, and inspect `guns gunship` (quarter, side, rear, nose, below, pilot, front in TV and Mac, snow and summer), `guns raid` (`02-gun-behind-snow`, `04-rockets-snow`, `08-crane-snow`, `11-home-dusk-snow`), and `guns drive ... seward tour town still-tv`.

### Inspection rounds (every picture opened at full size)

- **Baseline (`core/target/gunship/before/`)**: Inspected `mac-snow-{quarter,side,rear,nose,below}.png` and `02-gun-behind-snow.png` at 960 × 540. Confirmed egg-shaped nacelles, flat box exhausts, thick orange-brown tail-rotor ring and brown main-rotor smear, untwisted stick blades, plain grey box fuel trucks with balloon wheels.
- **Studio Cycles look (`core/target/gunship/shop/`)**: Inspected `01_quarter.png`, `02_side.png`, `03_rear.png`, `04_nose.png`, `05_head.png`. Caught and fixed speckled bevel wear noise, oversized cable cutters, protruding spine seam strips, floating cockpit pedestals, slightly stretched nose optics, and washed-out olive contrast.
- **Round 1 (`core/target/gunship/r1/`)**: Inspected `mac-snow-{quarter,side,rear,nose,below}.png` and `02-gun-behind-snow.png`. Confirmed faint grey spinning rotor blur, crisp nose/below silhouette, and zero snow in flight. Caught five flaws: black hatch faces on cheeks/nacelles (`raised_hatch` inward normals), inverted shading on radome/rocket pods/aux tanks (`revolved` outward normals), upside-down `NO STEP` on stabilator, bright cockpit interior snow bleed, and total gunship assets exceeding the 87 MB `core/assets` budget.
- **Round 2 (`core/target/gunship/r2/`)**: Inspected `mac-snow-{quarter,side,rear}.png`, `02-gun-behind-snow.png`, `04-rockets-snow.png`, `08-crane-snow.png`. Verified hatches, revolved parts, intake dark cavities, and right-side-up `NO STEP` stencils were clean; caught faint snow dusting inside the rear canopy bulkhead, slightly bright pale fuel truck cabs, and remaining `core/assets` budget overage.
- **Round 3 (`core/target/gunship/r3/`)**: Inspected `mac-snow-{quarter,side,rear}.png`, `tv-snow-{quarter,rear}.png`, and `mac-summer-quarter.png`. Confirmed zero snow inside the cockpit greenhouse, zero snow in summer, grounded warm off-white fuel trucks with recessed glass/mirrors/steps/walkways/hose cabinets/conspicuity tape, and crisp TV and Mac rendering. Noted snow drift breakup on the stabilator looked slightly speckled and trimmed excess bevel/cylinder segments plus distant LOD sub-meshes to fit cleanly under 87.0 MB.
- **Round 4 (`core/target/gunship/r4/`)**: Inspected `mac-snow-{quarter,nose,below}.png`, TV combat shots `02-gun-behind-snow.png`, `04-rockets-snow.png`, `11-home-dusk-snow.png`, TV seat checks `tv-snow-pilot.png` and `tv-snow-front.png`, plus baked `gunship_color.webp` and `gunship_detail.webp`. Confirmed softer organic winter apron snow drift, razor-sharp stencils, whisper-faint grey rotor blurs in daylight and golden dusk, clean belly/optics/cannon detail, and unchanged pilot and front-gunner seat views.

### Cost and triangle counts (before and after)

| Asset / View | Before | After | Change |
|---|---:|---:|---:|
| `gunship_lod0.glb` (near) | 8,020 tris (271.5 kB) | 18,128 tris (437.1 kB) | +10,108 tris (+165.6 kB) |
| `gunship_lod1.glb` (mid) | 2,096 tris (87.5 kB) | 587 tris (35.0 kB) | -1,509 tris (-52.5 kB) |
| `gunship_lod2.glb` (far) | 1,420 tris (65.0 kB) | 383 tris (26.7 kB) | -1,037 tris (-38.3 kB) |
| `gunship_color.webp` + `_detail.webp` | 127.9 + 2.1 kB | 208.0 + 202.0 kB | +280.0 kB (2048 × 2048 PBR) |
| Gunship outside total (5 files) | 554.0 kB | 908.8 kB | +354.8 kB |
| Apron `fuel_truck` (`scenery.gws`, near / far) | 2,497 / 148 tris | 2,772 / 162 tris | 1.11× / 1.09× (+25.0 kB in `scenery.gws`) |
| Living `Shape::FuelTruck` (near / far) | 256 / 114 tris (est.) | 558 / 170 tris | within 600-tri living cap (+0.5 kB `living_shade.bin`) |
| Fight view (`guns raid`, gunship + 2 rotor discs) | 8,020 + 192 tris | 18,128 + 192 tris | +10,108 tris, 0 extra draw calls |
| Town view (`guns drive ... seward tour town still-tv`) | bodies (28,248, 21), veg 54,275 | bodies (28,248, 21), land (1,674,491, 121), veg (54,275, 6,541) | unchanged; zero trees cut |
| `core/assets` / `core/assets/models` | 86.6 MB / 27.5 MB | 87.0 MB (< 87.000 MB) / 27.8 MB | within 87 MB and 29 MB budgets |

### What is still weak

- Fitting all five gunship exterior files and the upgraded apron fuel trucks inside the existing 87.0 MB `core/assets` ceiling required tight WebP packing (`quality=20/22`, `exact=True`) and stripping small sub-parts from `lod1` (587 tris) and `lod2` (383 tris). Very close inspection of the forward cheek data plate shows light WebP compression softening on the smallest lines, and the transition from `lod0` to `lod1` drops the chin cannon and nose optics at medium range.
- Winter apron snow dusting is shaded procedurally on existing upper `SKIN` geometry rather than raised 3D snow caps, so at low grazing side angles it remains flat against the skin.
- All renders and frame numbers were captured on software SwiftShader; real Apple TV 4K and MacBook Air GPU frame times still need device measurement.
