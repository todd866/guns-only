title: Solid real cockpits for the attack helicopter, bush plane and rescue helicopter
area: helicopters
rank: 45
size: 3h
state: underway
branch: sub/cockpit1
needs:
skills: rust, art
files: tools/art/gunship.py core/assets/models/cub.py core/crates/guns-render/src/ core/crates/guns-app/src/craft.rs core/crates/guns-models/src/ docs/game/facts.md
---
## Why

In every aircraft the player sits in, the cockpit must be solid all round and look like a real cockpit from the seat, comparable to the fighter (`cockpit.glb`) and trainer (`swift_cockpit.glb`). Three aircraft fell short: the attack helicopter had floating bars, open sides/floor, floating hands and simplistic displays; the bush plane had a floating black panel slab with open sides and no controls/hands; and the rescue helicopter had bare pillars, a crooked stick wiper, a blank dark hood and sparse overhead/panel detail.

## Good looks like

- Budget room made first in `core/assets/models` by repacking oversized textures and 32-bit index buffers cleanly without degrading the fighter cockpit.
- Every aircraft has its cockpit layout dimensions recorded in `docs/game/facts.md` (with public sources or marked judgement).
- Closed shell all round for each aircraft: 2,000 rays cast from the eye hit solid interior or glass, never empty air and never the back of a face.
- Attack helicopter (rear pilot and front gunner seats): enclosed tub, floors, anti-torque pedals, thigh-height consoles, rounded sills, ribbed side walls with cable runs and map case, armoured seat back with headrest and harness straps, multi-section canopy frame with rubber seals, flush screws and glazing, wide glare shield with fire handles and hazard-edged jettison panel, two square MPDs with 24 soft keys each, up-front EUFD, keypad, standby dials, left-console collective with switch head, floor-mounted cyclic between the knees, power levers, grab handles, mirror, helmet sight bracket, gloved hands and sleeved forearms moving with controls, sharp live flight/map/engine/EUFD/TEDAC displays, and proper day/dusk/night cockpit lighting.
- Bush plane: enclosed fabric-and-tube cabin with painted light-green steel truss tubes, laced cloth lining, floorboards, pedals, folding door with window, wood/crackle instrument panel with working dials and switches, fuel gauge, left-wall throttle and trim crank, dual sticks in leather boots, skylight, overhead compass, bungee cords, thermos and map pocket, gloved hands and forearms on controls.
- Rescue helicopter: enclosed twin-pilot cabin with four displays and standby row, centre radio console, full overhead switch and dual engine lever panel, trimmed door frames, sun visors, articulated wiper with arm and motor, seated second pilot, hands and arms on controls.
- Eye position and over-the-nose sightline preserved or improved in solo and split screen, day, dusk, night and snow.

## Prove it

- Visual inspection of before/after and three+ iteration rounds under `core/target/cockpits/` alongside `cockpit.glb` and `swift_cockpit.glb`, including `guns gunship`, `guns player` (`alaska-tandem`, `canyon-tandem`, `alaska-bar`, `alaska-heli-hover`, `canyon-heli-free`), and 8-direction eye turntables.
- Automated 2,000-ray closed-shell and front-face checks plus `cargo test --locked --profile quick -p guns-models -p guns-render`, `cargo test --locked --profile quick -p guns-app -p guns-tools`, clippy (native and wasm32), and `python3 tools/gate`.

## Inspection log

### Step 0: Asset budget headroom
- Before: `core/assets` 79.5 MB / 80 MB, `core/assets/models` 21.972 MB / 22 MB.
- Repacked `cockpit_color.webp` (2,890 kB -> 895 kB, alpha quantized to step 8 as in `pack.py`, WebP q=94), `cockpit_detail.webp` (3,717 kB -> 2,914 kB, lossless WebP with zero normal change, AO step 4, metal step 8), and u16 index buffers on `airlifter.glb`, `airlifter_open.glb`, `radar.glb`, `tanker.glb`.
- After: `core/assets` 76.7 MB / 80 MB, `core/assets/models` 19.136 MB / 22 MB (freed 2.84 MB).
- Fighter cockpit before/after check (`guns eagle-check` 1280x720 mac): `forward.png` mean abs diff 0.14 / 255 (p99=2), `panel.png` mean abs diff 0.26 / 255 (p99=2); visually indistinguishable at full resolution.

### Attack helicopter (before)
- Drew `guns gunship` (snow, dusk, night; pilot and front) beside `fighter/panel.png`, `fighter/forward.png`, `swift/seat.png`, `swift/seat-down.png`.
- Saw: daylight/snow straight through the floor and sides; bare hexagonal brown canopy bars with giant white polygonal blocks; floating box panel with two crude displays; left lever standing upright in front of the left display; blocky green hands floating with stub sleeves; flat grey-lit bars at night due to `jet.wgsl` applying a constant 0.54 ambient floor even in darkness.

### Attack helicopter — Round 1 (`gunship_r1`)
- Built `tools/art/gunship_cockpit.py` with dedicated 1024x1024 PBR color + detail atlas (`gunship_cockpit_color.webp` 179 kB, `gunship_cockpit_detail.webp` 122 kB), quantized GLB (`gunship_cockpit.glb`, 24,768 tris), full enclosed tandem tub (floors, pedals, ribbed sidewalls, cables, rounded sills, consoles, armoured seats, headrests, harness straps, multi-section canopy frames with rubber seals and flush screws, interior glazing), live Flight/TSD/Engine/EUFD/TEDAC shaders in `instruments.wgsl`, self-shadowing enabled in `draw.rs`, and day/night cockpit lighting in `jet.wgsl`.
- Passed 2,000-ray closed-shell & front-facing verification from both seats (0 misses, 0 backfaces).
- Inspected snow/dusk/night pilot, front, pilot-down, and 8-direction turntable:
  - Fixed immediately vs before: shell completely closed in all 360°, real canopy shadows across glare shield and consoles, crisp EUFD, proper dark moody night cockpit.
  - Still wrong in R1: (1) all five MPD/TEDAC screens were occluded 1 mm behind the bezel backing box; (2) rear grab handles floated off the pillar; (3) glare shield lip clipped the top of the eyebrow warning/fire panel and EUFD; (4) KU and kneeboard had inverted X tilt showing their backs; (5) console text stretched longitudinally; (6) seat bolsters/buckles and right-wall map case looked boxy.

### Attack helicopter — Round 2 (`gunship_r2`)
- Fixed screen plane depth (`z_local = -0.002` in front of backing `+0.002`), bolted grab handles onto the vertical mullions, slimmed glare shield and lowered eyebrow/EUFD/larger 172 mm MPDs, flipped KU and kneeboard tilt (`+42°` / `+72°`), split consoles into 4 bolted sub-panels with zero UV stretch, sculpted open-frame harness buckles, slimmed leather map pocket, and positioned upper-right mirror.
- Inspected R2 snow/dusk/night pilot, front, pilot-down, and 8-direction turntable:
  - Fixed: rear MPDs (TSD Turnagain Arm map + Flight attitude/tapes/torque/NR), EUFD, fire handles, hazard jettison plate, KU, kneeboard brief, front Engine & Flight MPDs, consoles, map pocket, and night glow all sharp and readable.
  - Still wrong in R2: (1) front center TEDAC screen was overwritten by a filled border rectangle; (2) rear-view mirror swatch had noise grain; (3) collective mission switch box slightly crowded the KU; (4) headrest ellipsoid looked pebble-shaped and IHADSS cable crossed the side glass; (5) MPD bottom soft-key tabs sat slightly close to bezel edge.

### Attack helicopter — Round 3 (`gunship_r3`)
- Fixed TEDAC outer border to a thin `dial_line` outline plus horizon cue, removed grain from mirror chrome swatch, shifted KU clear of sleeker collective switch head, sculpted contoured quilted headrest with stitched piping, routed IHADSS cable cleanly along upper roof rail, and tucked MPD soft-key labels cleanly inside bezels (`±0.855`).
- Verified 26,100 tris (`694.7 kB`), 0/2,000 misses and 0/2,000 backfaces from both seats in both Python and Rust (`guns_models::cockpit_shell_tests::gunship_cockpit_is_closed_and_front_facing_from_both_seats`).
- Inspected R3 `guns gunship` (snow/dusk/night, pilot/front/pilot-down/turntable) and `guns player` (`alaska-tandem`, `canyon-tandem`, two-player split screen): front TEDAC reticle/map, rear Flight/TSD/EUFD, mirror sky reflection, horizon & over-the-nose visibility, hands/arms, night glow, and closed shell all verified clean. Remaining minor limitation: standby dial needles are painted static artwork while live data drives the MPDs, EUFD, TEDAC and helmet sight.

### Attack helicopter — Round 4 (`gunship_r4`, 1920x1080)
- Baseline audit (`gunship_base`, 1920x1080 snow/night + 960x1080 TV split): console lettering stretched ~4.2x vertically (`EXT LIGHTS`, `COMM / ICS`, `LIGHTING`), eyebrow hazard stripes leaked across `dial_alt` and `MASTER CAUT`/fire bays, front KU overlapped a console plate, glare shields were plain sharp-edged flat slabs, main panel faces and console inboard skirts were uniform dark charcoal slabs, night screen bounce and green backlighting were absent, and split-screen MPD figures were small/thin at 960x1080.
- Upgraded `tools/art/gunship_cockpit.py` to a 2048x2048 atlas (`gunship_cockpit_color.webp` 294.9 kB, `gunship_cockpit_detail.webp` 399.2 kB) with isolated per-plate canvases (eliminating bleed), Band 1 swatches / Band 2 backlit plates / Band 3 non-backlit surfaces, and an automated `verify_plates()` check that stops the build if any lettered plate's U/V texel scales differ by more than 5% or drop below 1,500 px/m within 0.8 m of either eye (all 30 lettered plates pass: 1,739–3,155 px/m, max diff 3.31%).
- Sculpted real front and rear glare shields: thin crowned padded cover, rolled rubber front lip, twin-needle stitched seam with raised welt, curved sight cut-out over EUFD/TEDAC, retaining screws, two recessed metallic louvered air vents, compact rear standby wet compass (`33 N 03`) and front ambient/flux sensor box, and burnished hand-rest scuffs.
- Split panel faces, lower knee skirts, and console inboard walls into fitted plates with dark shadow gaps, corner screws, varied anodized greys and wear, 12-breaker `CIRCUIT BREAKERS` rows with physical white-collared push-pull studs, riveted brushed-aluminum `AIRFRAME DATA PLATE`s, and clamped cable looms terminating into bulkhead junction boxes.
- Inspected R4 at 1920x1080 (both seats ahead, down-left, down-right, up; snow/dusk/night): first R4 render caught the structural panel backing box poking above the curved glare shields and KU pedestals clipping the lower key rows; lowered both backing boxes and moved pedestals strictly behind the angled KU faces, moved breaker labels above the protruding studs, and tucked the map pocket cleanly. Re-inspected all 8 R4 snow views: glare shields, vents, compass, sensor box, keypads, breakers, data plates, and consoles all read cleanly.
- Measured window pixel share (640x360 exact camera frustum, `fov_y=79°`, `pitch=-9°`): rear 16:9 `60.25%` (baseline `59.13%`, `+1.12%`), rear split `51.06%` (baseline `48.94%`, `+2.12%`), front 16:9 `67.49%` (baseline `65.13%`, `+2.36%`), front split `59.38%` (baseline `54.55%`, `+4.83%`).

### Attack helicopter — Round 5 (`gunship_r5`, 1920x1080 & 960x1080 split)
- Added localized per-station night screen bounce lighting (rear Left/Right MPDs + EUFD; front TEDAC + Engine/Flight MPDs) and faint NVG-green backlighting strictly on Band 2 instrument/console/keypad/breaker/dial/compass lettering in `core/crates/guns-render/src/shaders/jet.wgsl` (gated to `outdoors == 0.86 && instruments.w == 5.0 && material != SCREEN`).
- Passed pane aspect split factor via `approach[3]` in `core/crates/guns-render/src/jets/cockpit.rs` and enlarged split-screen figures (HDG, IAS, AGL, TRQ, RPM, COM, TEDAC chips) inside `core/crates/guns-render/src/shaders/instruments.wgsl` without enlarging bezels.
- Lifted rear kneeboard 14 mm clear of the left thigh, lowered front eyebrow panels 5 mm clear of the glare-shield overhang, and added a bolted plate in the front left console gap between KU and `LIGHTING`.
- Inspected all 26 R5 pictures (both seats ahead/dl/dr/up across snow, dusk, night + `tv-snow-split` and `tv-night-split`): kneeboard and front eyebrow are clear, green backlit legends and screen bounce look natural. Found 5 polish points at 960x1080/night: TSD top digits (`100`, `000`, `10`) slightly touched the recessed top bezel edge; bottom 4 soft-key tabs ran together horizontally in split mode; Flight MPD `IAS`/`AGL`/`TRQ`/`RPM` tags sat tight against box borders; TSD bottom tabs showed behind TEDAC's split chips; and rear rolled glare-shield lip/hands could catch slightly clearer green rim sheen at night.

### Attack helicopter — Round 6 (`gunship_r6`, 1920x1080 & 960x1080 split)
- Repositioned TSD top bar and digits cleanly clear of the top bezel lip, widened soft-key tab spacing across all MPDs (`FLT TSD MAP RNG` / `FLT TSD ENG COM`), adjusted Flight MPD box/tag margins, added a dark contrast pill behind the Engine MPD NR readout, masked TSD strips behind TEDAC's enlarged corner chips, and tuned night screen rim bounce on matte rolled glare-shield lips and gloved hands.
- Inspected R6 across snow, dusk, night (1920x1080) and TV split screen (960x1080): all split-screen figures are crisp and unclipped without changing bezel sizes; night screen bounce illuminates nearby hands, rolled lips, and glare-shield cheeks while console/panel lettering glows faintly green; outside snow/mountains/sky pixel diff vs baseline at night is `0.0002–0.0012 / 255` (no outside brightening).
- Final budgets: `gunship_cockpit.glb` is 29,396 tris (`787.2 kB`, limit 30,000), `gunship_cockpit_color.webp` 294.9 kB, `gunship_cockpit_detail.webp` 399.2 kB, `core/assets` 77.7 MB (< 79 MB), 0/2,000 ray misses and 0/2,000 backfaces from both seats.
- Still weak / known limitations: standby attitude/IAS/altimeter needles and the glare-shield wet compass card are static painted artwork rather than animated live parts; night screen bounce is analytic per-screen illumination rather than shadow-mapped against the hands/grips; in the front neutral view the left and right TEDAC handgrips partially overlap the inner bottom corners of the flanking Engine and Flight MPDs; and frame time on Apple TV hardware was not measured on this Linux worker.
