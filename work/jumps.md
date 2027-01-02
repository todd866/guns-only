title: Roadside snow and earth jumps in Free Drive
area: world
rank: 115
size: 3h
state: done
needs:
skills: rust, art
files: core/crates/guns-life/src/leap.rs core/crates/guns-life/src/picture.rs core/crates/guns-models/src/living/leap.rs core/crates/guns-app/src/wheels/jumps.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/src/wheels/events.rs core/crates/guns-app/src/wheels/places.rs core/crates/guns-app/src/wheels/save.rs core/crates/guns-app/src/wheels/page.rs core/crates/guns-app/src/sheet.rs core/crates/guns-tools/src/stages.rs
---
## Why

Give Free Drive players wide snow and earth jump ramps beside the road that they can hit in any car from either direction, fly cleanly, see their distance and stars on screen, and drive on without opening a page or losing their place.

## Good looks like

- One shared ramp surface function (`guns_life::leap::height`) drives both the wheel contact patches and the procedural winter snow / summer earth meshes.
- All 12 vehicles of `cars::RING` launch and land cleanly from both ends at 12, 20, 30 and 40 m/s (capped at top speed) without rolling or turning more than 15 degrees, including with Easy on and with a second player.
- Four verified Alaska roadside jump sites with flags, striped lip boards, a wordless picture sign by the road, and a map icon, clear of traffic and obstacles.
- Ground distance from last wheel off to two wheels down is shown with stars using the speed-board readout, kept in the save compatibly, and tracked independently for two players.
- Camera stays calm in the air, wheels kick snow at take-off and landing, and landing thump stays bounded.
- Picture tour (`guns jumps`) verified visually across sites, views, split screen, on foot, day, night, and summer.

## Prove it

- `cargo test --locked --profile quick -p guns-life -p guns-models -p guns-app -p guns-tools`
- `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings`
- `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`
- `python3 tools/gate`
- Inspect every picture from `./gpu-env target/quick/guns jumps target/jumps 1280x720 tv` and `mac`.

## Progress

- Step 1 (ramp profile, meshes, and all-12-vehicle physics): `guns_life::leap::height` (1.6 m peak, ~7 deg straight rise, 10 m flat top, 9 m top width with 4 m sloped flanks, rounded foot and lip); `JumpSnow` (576/168 tris) and `JumpEarth` (636/220 tris); all 12 vehicles of `cars::RING` passed from both ends at 12, 20, 30, 40 m/s (capped at top speed), plus Easy mode and split-screen second player.
- Step 2 (four Alaska sites, props, solids, and map mark): found four open, level, tree-free roadside sites (Seward Hwy south of Rabbit Creek 1.2 km from start, Seward Hwy on the way to Girdwood, Girdwood valley meadow, and South Anchorage / plough-yard area); added `JumpBoard` (130 tris) and `JumpSign` (122 tris, wordless picture board), end flags, solids, `Icon::Jump` map mark on the relief map, HUD mini-map, and atlas; verified driving from the road over each site both ways on real Alaska terrain and verified traffic clearance.
- Step 3 (jump measurement, stars, HUD result, save compatibility): added per-driver `JumpDriver` measuring ground metres from last wheel off the ramp to two wheels down, ignoring hops under 4 m, awarding stars at `[8, 16, 26]` m (every road car reaches >= 1 star, Kart reaches 21 m / 2 stars, quick cars reach 33-59 m / 3 stars), displayed for 4 s using the shared `event_pill` helper with speed boards; persisted per-ramp bests in optional `drive-jumps` save line with backward/forward compatibility; tested split-screen independence, rolling back, parking on top, car swap on ramp, and mid-air recovery.
- Step 4 (in the air — camera calm, wheel snow puffs, landing thump): verified behind (`0.00 deg` lean, `0.06 deg / 0.1 s` turn) and seat (`2.11 deg` lean, `0.10 deg / 0.1 s` turn) views during a 30 m/s straight jump; added `Trail::jump_puff` using existing `Cloud` puffs at lip take-off and wheel landing; added bounded landing thump in `knock` (`2.40` vs kerb hit `9.34` at 10 m/s).
- Step 5 (visual inspection via `guns jumps target/jumps 1280x720 tv`):
  - First pass caught two issues: Site 0 (`[-36586.5, -26166.1]`) sat 27 m from the Potter Marsh rally start arch with wetland spruce trees on its approach, and `driver-40m.png` had used `"view inside"` instead of `"view cockpit"` so the chase camera showed floating glass.
  - Fix: moved Site 0 north to `[-36666.3, -25817.8]` (860 m from departure, 352 m clear of the Potter Marsh arch), added a 250 m rally-arch separation check to the test suite, and toggled cockpit view cleanly via `button::R3` in `guns jumps`.
  - Second pass reviewed all 11 rendered TV pictures (`site0-road`, `site1-road`, `site2-road`, `site3-road`, `driver-40m`, `in-air`, `landing-result`, `split`, `on-foot`, `night`, `summer`):
    - Every view is level with nothing floating or sticking out; all flags, striped lip boards, and roadside picture boards stand solidly on the ground.
    - The car-in-air picture board is legible without words by day and at night from the road and on foot.
    - In winter, the packed snow ramp shows clear wheel ruts up the middle and two crisp blue dye lines at each lip; in summer (`tv-summer.png`), the raked earth surface and timber retaining edges read clearly against the meadow grass.
    - `tv-driver-40m.png` frames the snow ruts, lip boards, flags, and roadside sign cleanly from the driver's seat.
    - `tv-landing-result.png` shows landing snow puffs around the tyres and the `37 M` three-star result pill using the shared speed-board readout.
    - `tv-split.png` shows both players jumping cleanly in split screen with no overlapping HUD text.
