title: Solid real cockpits for the two-engine fighter and trainer
area: helicopters
rank: 46
size: 3h
state: underway
branch: sub/cockpit-eagle
needs:
skills: rust, art
files: tools/art/f15.py core/crates/guns-models/src/eagle.rs core/crates/guns-models/src/trainer.rs core/crates/guns-render/src/jets/cockpit.rs core/crates/guns-render/src/jets/dials.rs core/crates/guns-render/src/shaders/jet.wgsl core/crates/guns-render/src/shaders/instruments.wgsl core/crates/guns-render/src/shaders/glass.wgsl core/assets/models/ docs/game/facts.md
---
## Why

In every aircraft the player sits in, the cockpit must be solid all round and look like a real cockpit from the seat. From the seat, both the two-engine fighter and the trainer fall short:
- Two-engine fighter (`cockpit.glb`, `f15.py`, `eagle.rs`): plain from the seat in flight—two thick HUD bars without depth, a smooth flat-black hood, empty sills and sides, the wide display sitting low out of the neutral view, no canopy bow with mirrors and grab handles visible from inside (and exterior canopy frame faces culled from inside), HUD combiner lacking edge-lit glass thickness and projector optics detail, flat uniform black materials, and forearms/hands not articulated together on twin throttles and stick.
- Trainer (`swift_cockpit.glb`, `trainer.rs`): good round dials, but missing enclosed side walls, sills, seat and harness, gloved hands/arms on stick and throttles, and crude yellow blocks at the sides.

## Good looks like

- Publicly known and estimated cockpit layout dimensions for both the two-engine fighter and the tandem jet trainer recorded in `docs/game/facts.md` (with public sources or marked judgement).
- Closed shell all round for both aircraft: 2,000 rays cast from the eye hit solid interior or canopy glass, never empty air and never the back of a face.
- Fighter: full wide display across the panel (flight attitude, coast map, fuel, engines, gun/ammunition), standby display, up-front control panel below the sight, two-plate HUD combiner with lit glass edges and recessed projector lens, master arm and warning lamps along the glare shield hood, left console with twin throttles and switches, right console with switch/knob panels, interior canopy bow with three mirrors and two grab handles, canopy rails with rubber seals, screw rows and locks, side walls with ribs, cables and map case, floor and rudder pedals, gear lever, ejection handles and seat straps/headrest, gloved hands and sleeved forearms moving with stick and throttles.
- Trainer: same structural and material care around its round dials—closed ribbed walls, rounded sills with rubber seals and locks, floor and pedals, detailed seat back/headrest/straps/ejection handles, replaced side blocks with detailed canopy latch and console assemblies, gloved hands and sleeved forearms moving with stick and twin throttles.
- Day, dusk, snow and night cockpit lighting with real material roughness variation (matte paint, rubber, cloth, edge-worn metal, glass) and softly glowing panel at night.
- Eye position and over-the-nose sightline preserved or improved in solo and split screen.
- Asset budgets respected (`core/assets` <= 80 MB, `core/assets/models` <= 22 MB, cockpit triangles <= 60,000 Mac / 30,000 TV).

## Prove it

- Visual inspection of before/after and at least three iteration rounds per aircraft under `core/target/cockpits/`, including `guns player` (`canyon-first`, `canyon-about`, `alaska-knik`, `alaska-palmer`, `alaska-off-24`, `canyon-school-loop`, `canyon-school-off`), `guns eagle-check`, `guns trainer`, and 8-direction eye turntables.
- Automated 2,000-ray closed-shell and front-face tests for both cockpits.
- `cargo test --locked --profile quick -p guns-models -p guns-render`, `cargo test --locked --profile quick -p guns-app -p guns-tools`, `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings`, `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`, and `python3 tools/gate`.

## Inspection log

All renders are kept under `core/target/cockpits/` (untracked) and inspected at full resolution (`960x540` plus 8-direction `turntable.png` contact sheets).

### Baseline (`before/eagle/` and `before/swift/`)
- **Fighter (`cockpit.glb`, `f15.py`, `eagle.rs`)**: Forward view showed two flat thick HUD bars without chamfered depth, a bare dark hood with no demister vents or warning lamps, empty side sills with no canopy bow, mirrors or grab handles, a flat HUD plate with no edge-lit glass or projector lens beneath it, uniform flat black shading (`0.54` ambient floor washed out daytime shadows and made night grey), and static/unjoined arms.
- **Trainer (`swift_cockpit.glb`, `trainer.rs`)**: Crisp 11-dial instrument panel, but crude yellow and grey blocks sat at the base of the front bow, side walls and floor/pedals were open or bare, console titles were duplicated (`RADIOS` / `FUEL` repeated), seat lacked lower structure, harness and ejection handles, the landing gear lever was a red block, a flat white kneeboard clipped as a white V through the left thigh, and green arm lumps floated on `stick`/`lever_r`.

### Fighter rounds (`fighter-r1` .. `fighter-r4`)
- **Round 1 (`fighter-r1/`)**: Rebuilt `eagle.rs` interior and `f15.py` canopy inner liners with closed 6-step canopy bow, three rear-view mirrors, two ribbed grab handles, two-plate HUD combiner with lit cyan-green edges and recessed projector lens, machined multi-tier HUD posts with fasteners, UFCP keypad, AoA/AAR columns, Master Arm & warning lamps, ribbed walls with cables and right-wall map case, floorboards & rudder pedals, ejection seat back/bolsters/straps/striped handles, twin throttles & gloved hands with moving sleeved forearms (`forearm_stick`, `forearm_throttle`), heading-up true Alaska coastline map on the wide centre display, live gun rounds readout, and day/night cockpit lighting in `jet.wgsl`.
  - *Seen in `fighter-r1`*: Exterior `f15_lod0.glb` canopy bow at `z = 6.0` intruded into the HUD view; solid bezel backing covered the standby attitude and 3 engine repeaters; UFCP scratchpad was upside down; night lighting clipped bright screens to neon white; forward console panels covered the lower-left gear lever.
- **Round 2 (`fighter-r2/`)**: Skipped redundant exterior `canopy`/`seal` solid inside `JetKind::F15EX` in `draw.rs` (keeping exterior canopy glass); replaced solid standby/engine bezels with hollow 4-sided frames; flipped UFCP `v` axis and raised keypad clear of the compass rose; pulled forward consoles aft of the gear handle; balanced night screen/lamp emission in `jet.wgsl`.
  - *Seen in `fighter-r2`*: Exterior bow intrusion gone, live standby & engine repeaters visible and sharp, UFCP upright and crisp, gear handle clear, night cockpit rich and readable. Remaining weaknesses: overhead mirror faces looked dark matte instead of sky-reflective, and `G480` sat slightly tight next to `080 M`.
- **Round 3–4 (`fighter-r3/`, `fighter-r4/`)**: Differentiated `VISOR` Fresnel reflectance in `jet.wgsl` (bright silvered sky reflection on overhead mirrors vs cyan-emerald optical coating on the lower HUD projector lens), widened `G 480` spacing in `instruments.wgsl`, verified gloved hands & moving sleeves in `hands-left.png` / `hands-right.png`, and confirmed all 8 turntable directions plus dusk and night (`0 misses, 0 backfaces` across 2,000 eye rays).

### Trainer rounds (`swift-r1` .. `swift-r3`)
- **Round 1 (`swift-r1/`)**: Rebuilt `trainer.rs` (`line()` + `fit()`) and `swift_cockpit_color/detail.webp` (`tools/art/swift_cockpit_tex.py`) with 18-segment closed canopy bows, three `VISOR` mirrors, two grab handles, sculpted bow-foot canopy latches with diagonal hazard-striped lock lever (replacing the yellow blocks), enclosed ribbed side walls with cables & clamps, right-wall map pocket with folded chart, floorboards & rudder pedals, complete ejection seat with headrest, quilted back, bolsters, harness straps & striped ejection handles, wheel-shaped gear handle, unique console titles, physically differentiated roughness/metalness swatches, gloved hands on stick & twin throttles, moving sleeved forearms in `dials.rs`, and rear bulkhead liner (`0 misses, 0 backfaces` across 2,000 eye rays).
  - *Seen in `swift-r1`*: Yellow blocks gone, closed walls/map case/seat/console labels/night lighting strong. Remaining weaknesses: old red gear block still present beside the wheel gear handle, 3D console controls floated above the console top and clipped console titles, upper sleeve poked slightly into `seat-back.png`, flat white V clipped through the left thigh, and mirror faces looked dark.
- **Round 2 (`swift-r2/`)**: Tucked upper sleeves cleanly beside the seat bolsters, added silvered overhead mirror reflection, trimmed old gear shaft, adjusted switches.
  - *Seen in `swift-r2`*: `seat-back.png` clean with instructor and `SWIFT` seat back unobstructed, mirrors sky-reflective. Remaining weaknesses: aft half of old red gear knob (`z = 0.415..0.445`) remained, console controls were still placed at `y = -506 mm` instead of the actual console surface `y = -578 mm`, and the half-buried `own_legs` kneeboard still showed as a white V.
- **Round 3 (`swift-r3/` and `guns player`)**: Stripped the full red gear knob (`z > 0.390`) and the half-buried thigh polygon, added a clean metal-clipped ivory kneeboard seated atop the left thigh, grounded all 3D toggles/knobs and the slotted twin throttle quadrant flush onto `y = -578 mm` clear of every title and radio readout, and aligned the internal windscreen mullions with the exterior mullion line.
  - *Seen in `swift-r3` and `guns player` (`canyon-school-off`, `canyon-school-loop`)*: Single clean wheel gear handle, grounded console hardware with clear titles, clean pilot kneeboard, gloved hands and sleeves firmly joined to stick and twin throttles, crisp day/night dials, no windscreen mullion fork.

### In-flight `guns player` and split-screen inspection
- Rendered and inspected full-size frames across all seven required activities (`canyon-first`, `canyon-about`, `alaska-knik`, `alaska-palmer`, `alaska-off-24`, `canyon-school-loop`, `canyon-school-off`) plus split-screen `guns pair` (`01-alone`, `05-near`).
- Over-the-nose sightlines on take-off (`alaska-off-24`, `canyon-school-off`), final approach (`alaska-palmer`), low-level winter Alaska flight (`alaska-knik`), canyon turns (`canyon-about`, `canyon-first`) and inverted aerobatics (`canyon-school-loop`) stay clear with crisp HUD/dial contrast in day, snow, dusk and night.

### What is still weak / open
- **Frame rate not measured**: All verification ran on software SwiftShader without a graphics card; no real-hardware FPS numbers are claimed.
- **Base `cockpit.glb` TV triangle budget**: Existing `core/assets/models/cockpit.glb` plus load-time interior detail fits comfortably inside the 60,000-triangle Mac budget (`f15_lod0.glb` is 56,778 triangles; asset sizes are 76.9 MB / 80 MB total and < 22 MB models), while a dedicated low-poly TV interior LOD below 30,000 triangles for `cockpit.glb` is not yet split out.
- **Mirror reflections**: Overhead mirrors use Fresnel sky/horizon reflectance rather than a live rear-camera render target.
- **Exterior Swift canopy hinge ears**: Two small rounded hinge bumps on the exterior `swift_lod0.glb` canopy frame remain visible outside the upper corners of the front canopy bow.
