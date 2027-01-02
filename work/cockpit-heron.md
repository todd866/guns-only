title: Solid real cockpit for the rescue helicopter
area: helicopters
rank: 46
size: 3h
state: done
branch: sub/cockpit-heron
needs:
skills: rust, art
files: tools/art/heron_cockpit.py core/assets/models/heron_cockpit.glb core/assets/models/heron_cockpit_color.webp core/assets/models/heron_cockpit_detail.webp core/crates/guns-render/src/jets/cockpit.rs core/crates/guns-render/src/jets/dials.rs core/crates/guns-render/src/shaders/instruments.wgsl core/crates/guns-render/src/shaders/jet.wgsl core/crates/guns-models/tests/heron_cockpit.rs docs/game/facts.md
---
## Why

From the pilot's seat, the rescue helicopter (`heron_cockpit.glb`) looked half-built compared to the fighter (`cockpit.glb`) and trainer (`swift_cockpit.glb`): a flat analogue panel below a blank glossy hood, raw jagged green pillars with no rubber trim or screws and a corner gap, nothing visible overhead in the normal view, a thick crooked green stick for a wiper, a low-poly mannequin co-pilot with hovering spherical hands, and an olive-green nose plate lying across the lower edge of the windscreen.

## Good looks like

- Cockpit dimensions and public layout references recorded in `docs/game/facts.md`, keeping the exact eye position `(0.61, 0.2235, 3.20)` m and preserving or improving the over-the-nose sightline in neutral, leaning, split-screen, day, dusk, night and snow views.
- Closed interior shell all round: 2,000 rays cast from the pilot eye hit front-facing solid interior or glass, with 0 misses and 0 backfaces; includes floorboards, anti-torque pedals, centre radio pedestal, rounded side sills, ribbed side walls with cables and map pockets, pilot seat back/straps/headrest, trimmed door frames with latches/hinges, structured canopy/windscreen pillars with rubber gaskets, rows of screws and edge wear, and glazing with subtle reflection and dust at edges.
- Real rescue helicopter interior: contoured non-reflective glare shield with demister slots and Master Warning/Caution eyebrow panels, four live multifunction displays (flight PFD, moving map, engine/rotor EICAS, co-pilot PFD) with bevelled bezels and soft keys, live central standby instrument row, centre pedestal with radios/ICS/autopilot/trim panels, full overhead console with switch banks, circuit breakers, twin engine power control levers in gated quadrants, standby compass, sun visors, articulated pantograph wipers on arms with wiper motors, and a detailed seated second pilot with helmet, visor, boom mic, harness and hands on controls.
- Gloved pilot hands gripping the cyclic stick and collective lever (with switch head), joined to sleeved forearms extending out of frame and moving with the controls; nothing floats.
- Physical interior lighting: sunlit highlights with self-shadowing from roof/pillars/glare shield by day, soft warm-green instrument lighting and glowing MFDs as the brightest element at dusk/night, distinct roughness/metallic responses per material, and elimination of the flat green plate along the lower windscreen edge.
- Compact binary glTF (normalized i16/i8/u16 attributes and u16 indices) and WebP textures staying comfortably within the 30,000 triangle TV / 60,000 triangle Mac cockpit budget and the `core/assets` (80 MB) and `core/assets/models` (22 MB) budgets.

## Prove it

- Automated test in `core/crates/guns-models/tests/heron_cockpit.rs` verifying 2,000 rays from the eye (0 misses, 0 backfaces), triangle count budget, and moving parts.
- Before/after and 3+ iteration visual inspections under `core/target/cockpits/` alongside `cockpit.glb` and `swift_cockpit.glb`, covering `guns player` (`alaska-heli-hover`, `alaska-heli-snow`, `alaska-heli-dusk`, `canyon-heli-free`, `canyon-heli-clearing`, `canyon-heli-auto`), studio day/dusk/night views, split-screen, and an 8-direction eye turntable.
- `python3 tools/gate`, `cargo test --locked --profile quick -p guns-models -p guns-render`, `cargo test --locked --profile quick -p guns-app -p guns-tools`, `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings`, and `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`.

## Inspection log

### Before (baseline `heron_cockpit.glb`, 26,896 triangles, 1,018 kB)
- Compared `before/studio/{seat,seat-down,seat-left,seat-right}.png` and `before/player/canyon-heli-clearing-05.png` beside `ref/swift/{seat,seat-down}.png` and `ref/fighter/forward.png`.
- Saw: blank shiny dark glare shield with no eyebrow annunciators or demisters; flat panel with static green vertical bars instead of four live MFDs; raw faceted olive-green A-pillars with giant stretched quilted floor texture, zero rubber trim/screws, and a visible sky notch at the right glare-shield corner; thick crooked green rod standing in for a wiper; flat olive-green nose plate protruding across the lower right windscreen edge; open bare top of windscreen with overhead console shoved far back and bare floating grey throttle sticks; low-poly mannequin co-pilot with white egg helmet and hovering spherical black hands; pilot hands/arms barely visible and cut off low.
- 2,000-ray shell check on baseline: 1,277 front solid, 3 backfaces (`dials`: 1, `own_seat`: 2), 720 glass, 0 misses.
- `before/player/alaska-heli-dusk-05.png` and `alaska-heli-hover-05.png` confirmed the protruding olive-green nose mound and flat green plate across the lower windscreen edge during leaning and hover views.

### Round 1 (`core/target/cockpits/round1/`, 14-view eye turntable)
- Built `tools/art/heron_cockpit.py` (22,928 tris, 548 kB glTF, 0 misses, 0 backfaces over 2,000 rays) plus live `heron_display` in `instruments.wgsl` and physical lighting in `jet.wgsl`.
- Saw: four live MFDs (PFD, Moving Map + Engine strip, EICAS, co-pilot PFD) rendered razor sharp and the green nose plate was completely gone; A-pillar cross-sections and screws read cleanly.
- Weaknesses caught: (1) staging copy missed `heron_cockpit_*.webp` so old textures showed on flight suits and overhead; (2) `lean.png` clipped into the `Y_WS_TOP=+0.165` windscreen header; (3) wipers stood too tall like ladders; (4) sun visor `canopy_glass` with dark frame looked like a floating wire loop; (5) glare shield demisters stuck up like domino blocks and right panel cheek stuck out past the glare shield; (6) collective switch head looked oversized and light grey; (7) `night.png` had too bright a uniform green flood and blown-out screens under auto-exposure; (8) co-pilot helmet visor cover and seat headrest were blocky, with a hairline gap at B-pillar/roof joint.

### Round 2 (`core/target/cockpits/round2/`, 14-view eye turntable, 23,592 tris)
- Fixed staging copy so new `heron_cockpit_color.webp` (268 kB) and `heron_cockpit_detail.webp` (529 kB) loaded; raised windscreen header to `Y_WS_TOP=+0.265, Z_WS_TOP=+0.40`; redesigned low-profile parked wipers, stowed 3 mm smoked sun visors, flush louvered defroster vents, glare-shield corner wrap, compact dark collective head, lowered cyclic grip, contoured headrest and co-pilot helmet visor dome, overlapped B-pillar joints, and tuned `jet.wgsl` night lighting (`screen_gain=0.18`, panel-localized flood).
- Saw: dramatic leap — matte glare shield, crisp eyebrow annunciators, rich daylight self-shadowing, atmospheric dusk and dark grounded night lighting, detailed co-pilot and hands on controls.
- Weaknesses caught: (1) central CAP quad (`off=0.012`) was occluded by its bezel box (`0.013`), appearing blank dark; (2) pedestal radio text and eyebrow legends were aspect-stretched, and overhead console legends were vertically mirrored when looking up; (3) stowed sun visor still clipped the top 8% of `lean.png`; (4) pilot left hand on collective still slightly intersected the twist grip; (5) co-pilot NVG mount sat slightly high on the brow.

### Round 3 & Round 4 (`core/target/cockpits/round3/` & `round4/`, 23,640 tris, 561 kB GLB, 278 kB color, 318 kB detail)
- Moved CAP face proud of bezel (`off=0.015`); pre-compensated aspect ratios on eyebrow (`WARN / CAUT / ENG 1 / ENG 2 / RPM / FIRE`), pedestal (`UHF COMM 1 243.000`, `VHF COMM 2 121.500`, `FM RESCUE 42.850`, `TACAN / NAV 114.30`, `AFCS / SAS`) and vertically flipped overhead console legends so looking up reads upright; tucked sun visor flush to upper brow; custom-wrapped left glove over collective grip with zero clipping; seated co-pilot NVG mount flush; quantized detail normal map to step 8 (529 kB -> 318 kB, net asset savings of 260 kB vs baseline!).
- Inspected all views at full size: all 24 glowing CAP capsules visible and sharp, overhead `ON/OFF` and section titles upright and legible, `lean.png` completely unobstructed top and bottom, both gloved hands cleanly gripping controls with sleeves going out of frame, dark grounded night cockpit with displays brightest.
- Automated Rust check (`cargo test -p guns-models --test heron_cockpit`): 3 passed, 0 failed (`2,000 rays: 1,067 front solid, 933 glass, 0 backfaces, 0 misses`; over-the-nose sightline clear across ±10° yaw, −18°..+6° pitch; 23,640 tris <= 30,000 TV budget).

### Round 5 & full gameplay / split-screen inspection (`core/target/cockpits/after/{player,split}/` & `round5/`)
- Inspected all six `guns player` activities at 1280×720 (`alaska-heli-hover`, `alaska-heli-snow`, `alaska-heli-dusk`, `canyon-heli-free`, `canyon-heli-clearing`, `canyon-heli-auto`) and TV two-player renders (`alaska-heli-hover`, `alaska-heli-snow`).
- Saw: `canyon-heli-clearing`, `canyon-heli-free`, `canyon-heli-auto`, `alaska-heli-hover`, and `alaska-heli-dusk` showed crisp live rotating compass/map and banking artificial horizon on the MFDs, live standby dials, glowing eyebrow annunciators, matte crinkle glareshield with demister vents, pantograph wipers, trimmed A-pillars with screws and grab handle, warm dusk specular catch along the pillar trim, and clear over-the-nose ground visibility.
- Weakness caught in `alaska-heli-snow-05.png` / `-30.png`: from the leaning hover/snow camera (`+0.02, +0.17, +0.20`, pitch −17°), the outer sloping nose cowling (−30.5° slope vs −37.7° leaning sightline over the glareshield lip) still showed as a thin sunlit grey wedge right above the glareshield behind the wiper.
- Fixed in Round 5: steepened the outer nose cowling to −45° (`Z_NOSE_TIP = 1.32, Y_NOSE_MID = -0.82`) and added a leaning-eye exterior-nose clearance assertion to `core/crates/guns-models/tests/heron_cockpit.rs`.
- Re-verified `round5/lean.png`, `round5/dir-000-fwd.png`, and `round5/player/alaska-heli-snow-05.png`: zero nose plate or wedge peeks above the glareshield — pure snowy Alaska terrain runs cleanly right down to the glareshield edge and wiper arm.
- What is still weak / left for hardware: (1) all captures ran on Linux software SwiftShader, so GPU frame time and specular balance under real Metal hardware must still be checked on Mac and Apple TV; (2) the two-player helicopter activities share a single cabin view (`alaska-heli-hover`, `alaska-heli-snow`), while dedicated co-pilot-seat camera verification relies on the studio co-pilot view (`guns helo seat`).

