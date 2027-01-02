title: Solid real cockpit for the bush plane
area: world
rank: 46
size: 3h
state: underway
branch: sub/cockpit-cub
needs:
skills: rust, art
files: core/assets/models/cub.py core/assets/models/cub.glb core/assets/models/cub_cockpit.glb core/assets/models/cub_color.webp core/assets/models/cub_detail.webp core/crates/guns-render/src/jets/dials.rs core/crates/guns-tools/src/cub.rs docs/game/facts.md
---
## Why

From the front seat of the bush plane (`cub_cockpit.glb`), the pilot saw a floating black panel slab with a few dials, open gaps around the sides and floor, bare cylindrical tubes, a flat grey roof plank, no folding door detail, no throttle quadrant or trim crank detail, no laced cloth, no wood or crackle paint texture, no gloved hands or arms, and a blank normal/detail map. Every cockpit somebody sits in must be solid all round and look like a real cockpit, comparable to the fighter (`cockpit.glb`) and trainer (`swift_cockpit.glb`).

## Good looks like

- Published and estimated bush plane cockpit dimensions recorded in `docs/game/facts.md`.
- Completely closed interior shell: 2,000 rays cast from the pilot's eye in all directions meet front-facing solid interior or cockpit glass, never empty air and never the back of a face.
- Authentic tandem bush plane interior: light-green painted welded steel truss tubes, laced fabric lining with stitching and ribs, floorboards and rudder pedals with toe/heel bars, rounded leather window sills, side wall ribs/cables/map pocket with folded Alaska chart, folding two-piece right door (hinged window up, lower panel down) synced with the door animation, rear tandem seat with harness straps and baggage bay with bungee cords and thermos, overhead skylight with rubber seals and screw rows, overhead wet magnetic compass, wing-root fuel sight gauge, crackle-paint and varnished-wood instrument panel with seven working recessed instruments (airspeed, altimeter, tachometer, VSI, oil, slip ball, fuel), switches, circuit breakers, mixture/carb-heat knobs, left-wall throttle quadrant, elevator trim crank, flap lever, dual sticks in pleated leather boots, gloved hands and sleeved forearms moving with stick and throttle, seated pilot legs and boots.
- Proper PBR materials (varying roughness, normal bumps, AO, and metal wear in `cub_detail.webp`), natural cockpit shadowing, soft warm night/dusk panel lighting, and subtle window reflection/edge dust.
- Pilot eye `(0.0, 0.445, 0.07)` and over-the-nose `5.3°` sightline preserved or improved in solo and split screen, day, dusk, and snow.
- Well within `core/assets` (80 MB) and `core/assets/models` (22 MB) budgets and triangle ceilings (<= 30,000 tris TV / <= 60,000 tris Mac).

## Prove it

- Visual inspection of before, reference (`cockpit.glb` and `swift_cockpit.glb`), and at least three iteration rounds under `core/target/cockpits/` (including `guns cub`, `guns player` on `alaska-bar` and `alaska-race`, and 8-direction eye turntables in day, dusk, snow, and split screen).
- Automated 2,000-ray closed-shell and front-face checks plus `cargo test --locked --profile quick -p guns-models -p guns-render`, `cargo test --locked --profile quick -p guns-app -p guns-tools`, clippy (native and wasm32), and `python3 tools/gate`.

## Inspection log

### Before (`core/target/cockpits/before/` beside `ref/fighter-*.png` and `ref/seat*.png`)
- Drew `guns cub seat,seat-left,seat-right,door` at 1280x720 mac alongside `cockpit.glb` (`fighter-ahead`, `fighter-left`) and `swift_cockpit.glb` (`seat`, `seat-down`, `seat-left`).
- Saw: a flat black instrument slab hanging in open air with ground visible on both sides and below; bare 6-sided grey tubes with floating ends; flat grey roof plank blocking any skylight; blank 88-byte detail map; no side walls, no floor, no throttle quadrant, no trim crank, no folding door frame/latch, no wood or crackle paint, no laced cloth, no gloved hands or arms, no compass, no thermos, map or bungees.

### Round 1 (`core/target/cockpits/round1/`)
- Built closed cabin shell, light-green truss tubes, laced fabric lining, boot cowl, skylight, folding two-piece right door, crackle-paint and wood panel with 7 instruments, VHF radio, switches, overhead compass, wing-root fuel sight tube, throttle quadrant, trim crank, flap lever, dual sticks in pleated leather boots, gloved hands and sleeved arms, seated legs/boots, rear seat, map pocket with Alaska chart, thermos in bungee cradle, and rear baggage bungees.
- 2,000-ray Fibonacci check: 903 solid, 1,097 glass, 0 misses, 0 backfaces (17,270 tris, `cub_cockpit.glb` 398 kB).
- Inspected all 19 full-size renders (`turntable.png`, `ahead`, `panel`, `floor`, `skylight`, `controls-left`, `door-closed`, `door-open`, `back-props`, `dusk-panel`, `snow-ahead`). Findings to fix in Round 2:
  1. All 7 dial faces were placed at `z = PANEL + 0.003` (3 mm behind the opaque crackle panel!), hiding the printed dial scales behind the board while needles floated in front.
  2. Overhead compass housing box extended forward to `cz - 0.024`, occluding the rotating compass drum at `cz - 0.022`.
  3. Exterior `cub.glb` red wing-root leading-edge box (`z = 0.41..0.455`) protruded into the forward skylight, and exterior red boot-cowl deck corners stuck out past the rounded nose on both sides of the glare shield.
  4. Right door window (`door-closed`) had doubled glass tint/reflection because `cub.glb`'s `hatch_up` remained visible behind `cub_cockpit.glb`'s `hatch_up`.
  5. At dusk (`dusk-panel`), the radio faceplate background glowed too brightly orange (`cub_glow` and background AO need toning down so only crisp markings/digits glow warmly).
  6. Polish: switch placard aspect ratio squished; glare-shield leather normal bump too coarse; wrist cuff UV clipped leather stitch border; trouser fabric showed horizontal seat-quilt stripes; headset cord looked zig-zagged instead of helical; front headrest was too blocky and hid the rear stick, thermos and bungee cords when looking back; `cub_detail.webp` (735 kB) can be packed much smaller.

### Round 2 (`core/target/cockpits/round2/`)
- Fixed dial placement (`z = PANEL - 0.0022` proud of crackle panel inside a 14 mm raised bezel), opened front cavity of overhead compass housing with `N` centred at heading 0, hid exterior `hatch_up`/`hatch_down` when inside (`pose.rs` `Role::Rotor(Turning::Hatch(_)) => show.canopy`), tuned `cub_glow` and dial/radio background AO, added dedicated trouser twill texture and wide switch/knob placards, replaced boxy headrest with low-profile leather bolster, added helical headset cord, and packed `cub_detail.webp` down to 473 kB.
- 2,000-ray Fibonacci check (Python and Rust `dials::tests::cub_cockpit_is_closed_front_facing_and_clear_over_the_nose`): 0 misses, 0 backfaces, over-the-nose `0°` to `-5.3°` rays clear glass.
- Inspected all 19 full-size renders. Huge leap: all 7 dials, VHF radio and overhead compass were sharp by day and glowed warmly amber at dusk; right door glass was crystal clear without double-tint. Remaining findings fixed for Round 3:
  1. Rear baggage bungee cord upper hooks extended above the window sill into the rear side glass (`back-props.png`).
  2. Exterior red wing-root leading-edge box still peeked into the top of `skylight.png`, and tiny red exterior boot-cowl slivers peeked past the left/right edges of the glare shield.
  3. Switch placard labels (`MSTR`, `MAG L`, `MAG R`, `NAV`) crowded each other at 30 pt font.
  4. Small overlap triangles appeared at the green jacket cuff / leather glove gauntlet junction (`floor.png`).
  5. Wing-root fuel sight-tube lower brass bracket extended horizontally over glass instead of clamping to the front steel cabin post.
  6. Added a dedicated `left-wall` inspection view to verify the elevator trim crank and throttle quadrant together.

### Round 3 (`core/target/cockpits/round3/`, `ext/`, `player-solo/`, `player-two/`, `round3-split/`)
- Anchored all rear baggage bungees strictly inside the solid lower walls and rear bulkhead (`y <= 0.02`, `z = -1.43`), moved exterior skylight leading-edge cap into `ext_canopy`, tucked exterior boot-cowl shoulders cleanly below interior cowl, spaced switch/knob placards proportionally with divider ticks, nested jacket cuff cleanly inside leather glove gauntlet, clamped the wing-root fuel sight tube directly onto the left front steel cabin post, and added steel roof mounting brackets for shoulder harnesses.
- 2,000-ray check: 902 solid, 1,098 glass, 0 misses, 0 backfaces; `cub_cockpit.glb` 17,800 tris (407.8 kB), `cub.glb` 2,844 tris (68.8 kB), `cub_color.webp` 330.2 kB, `cub_detail.webp` 473.3 kB.
- Inspected all 20 Round 3 renders plus exterior (`door`, `three-quarter`, `above`), `guns player` solo (Mac) and two-player (TV) on `alaska-bar` and `alaska-race`, and TV split-pane aspect (`640x720`).
- Saw: zero gaps, zero backfaces, pure blue sky/sun through the skylight, zero red slivers, crisp legible instruments by day and warm vintage amber glow at dusk, natural overcast snow lighting, smooth single-pane door glass closed and full gravel-bar view open, clean sleeve/glove junctions, readable Alaska chart in map pocket, throttle and elevator trim crank clearly mounted on left wall, thermos and bungees anchored cleanly in the rear cabin, and over-the-nose `5.3°` sightline preserved.
- Remaining minor notes / frame timing: frame time on Apple TV and MacBook Air hardware was not measured here (software SwiftShader only; triangle count 17,800 is well within the 30,000 TV ceiling). The exterior pilot figure in `cub.glb` (visible only from outside) was left simple as before to keep focus on the cockpit interior.

### Verification summary
- `python3 core/assets/models/cub.py`: `Closed-shell raycast (2000 rays): solid=902, glass=1098, misses=0, backfaces=0`; `cub_cockpit.glb` 17,800 tris (407,800 bytes), `cub.glb` 2,844 tris (68,836 bytes), `cub_color.webp` 330,246 bytes, `cub_detail.webp` 473,266 bytes.
- `python3 tools/gate`: passed all checks (`cards`, `words`, `terms`, `sources`, `private`, `story`, `budgets`; `core/assets` 77.9 MB / 80 MB).
- `cargo test --locked --profile quick -p guns-models -p guns-render`: `guns-models` 68 passed, 0 failed; `guns-render` 230 passed, 0 failed, 2 ignored (includes 2,000-ray closed-shell, front-face, over-the-nose sightline, and control animation tests).
- `cargo test --locked --profile quick -p guns-app -p guns-tools`: all unit and integration suites passed with 0 failures (rally, save, first drive, couch, bush, race, front, etc. unchanged).
- `cargo clippy --locked --all-targets -p guns-models -p guns-render -p guns-app -p guns-tools -- -D warnings`: clean, 0 warnings.
- `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`: clean, 0 warnings.

### Bars that one looks past

Compared with photographs of a real one (the army's L-21B): every bar is there in it too, two thin tubes in a V
from the top of the panel to the wing roots, a sloped post on each side and the front frame of the side window.
Ours were bright green and stout. Now they are a dull dark olive, the V is 19 mm instead of 24, the beam above is
slimmer and has lost its row of bolts, and the placard and the airspeed numbers no longer run into each other.
