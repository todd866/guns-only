title: The fire engine
area: world
rank: 41
size: 1d
state: done
branch: sub/fire-engine
needs: fire-in-the-game
skills: rust
files: core/crates/guns-app/src/blaze/engine/mod.rs core/crates/guns-app/src/blaze/engine/station.rs core/crates/guns-app/src/blaze/engine/fight.rs core/crates/guns-app/src/wheels/fire_engine.rs core/crates/guns-models/src/living/fire_engine.rs core/crates/guns-audio/src/siren.rs core/crates/guns-tools/src/engine.rs
---
## Why
Most players drive all day and try the things along the road. A big lime-yellow fire engine with a siren, a real fire and water that freezes lets them put out a burning shed in about two minutes without being told how.

## Good looks like
- Lime-yellow three-axle fire engine (`Which::FireEngine`): 21 t full, 12 t empty, tall, heavy to stop, rolled edges, roller-shutter lockers, hose reels, extension ladder, chrome, turning red and blue roof lamps, elevating roof cannon, full cab with dashboard, wheel, switches and second seat, and a ~0.5 Hz water-tank slosh that peaks at half full.
- Two-bay fire station with hose-drying tower and bell beside the street ~272 m from Free Drive departure (`[-36583.5, -24886.3]`), engine parked outside with lamps off; visiting or boarding unlocks it onto the car strip and persists in `DriveSave`.
- Sitting in the engine rings the bell, starts the shed fire to the south and points the minimap ring there; horn button toggles siren (press) or blasts air horn (hold); traffic pulls over and stops up to 180 m ahead (`give_way_siren`). Roadside smoke also appears occasionally while driving (at least 10 minutes apart) and clears quietly if driven past.
- Within 45 m and slower than walking pace, throttle opens the 32 L/s roof cannon from the 4,000 L tank with a soft landing ring, Easy 12-degree flame-foot glide, recoil rocking, self-refill at hydrants/station, and a single minimal tank gauge. Stepping out equips a 36 m, 8 L/s handheld hose with lean and ice pushback. Driving away ends the callout quietly.
- Split screen shares one fire engine: second seat, cannon + hose, or dual hoses from the shared tank.
- Frozen runoff from `Fire::slip` reduces grip under every wheel and boot near the shed; an engine parked beside the shed in winter stands on an ice rink after three minutes, spins its wheels on exit, can be pushed off, and always breaks free within 10 seconds.
- End states: Out shows last steam, lamps still turning, 3 s look and one short standing/best line (saved in `DriveSave`); Lost shows roof-collapse sparks and ash for 3 s without scolding. The charred shed stays until the next day.
- Automated 5-year-old playtest across pad, remote and glass finishes in 90-200 s for ten beginnings; `guns engine` renders every key view for three rounds of visual inspection.

## Notes on guns-life/src/fire (read-only)
- `Stream::Hose` has `leaves = 29.0 m/s` and `drag = 0.026`, giving ~29 m horizontal throw via `Jet::aim`. Worked around in `blaze/engine/fight.rs::hose_jet` with a gentle 35.5 m/s outer-band solver for 29-36 m so the handheld hose genuinely throws 36 m without modifying `guns-life/src/fire/`.
- `Yard::step` spreads excess runoff symmetrically to all four neighbours rather than biasing downhill with terrain slope. Adding terrain-slope runoff bias in `guns-life/src/fire/site.rs` would let downhill parking further from the shed collect even larger ice rinks naturally.

## Visual inspection (`guns engine`, 1280x720 and 1920x1080 mac & tv)
- **Round 1** (`core/target/engine1`): Inspected all 13 views at full size (`station-day`, `station-dusk`, `engine-front/left/right/rear`, `engine-seat`, `night-siren`, `at-fire-cannon`, `at-fire-hose`, `split-screen`, `ice-rink`, `end-out`). Found: locker backing/slat Z-fighting at grazing angles; red/yellow hose reels clipping through closed slats/plates; boxy square roof beacons; bright lime exterior top shell bleeding into lower cab dash; `Shape::Line` yellow hose rendered as a wide flat ribbon; `hour=17.8` dusk looked like daytime and `hour=22.8` night rendered bright; several fire shots parked inside spruce trees.
- **Round 2** (`core/target/engine2`): Fixed domed cylindrical rotating beacons, partially-rolled left rear shutter framing the red hose reel, rear twin-bracket yellow hose reel, narrow 8 cm yellow hose segments (`at-fire-hose` now shows the firefighter, brass nozzle, yellow hose snaking back to the pump panel, and spray cleanly), true winter night (`hour=3.0` with headlamps, red/blue beacons, and dark smoke plume against night mountains), and clear road-side fire sightlines. Still spotted minor coplanar Z-fighting on the locker backing (`1.240 == body 1.240`), lime strip below the cab dash (`y=1.94`), and `hour=18.25` still too bright for March dusk.
- **Round 3** (`core/target/engine3`): Separated locker backing (`1.246`) and slats (`1.258..1.270`) cleanly (zero Z-fighting across `engine-left` and `ice-rink`), capped the interior cab dashboard in charcoal (`engine-seat` now reads cleanly), tuned March dusk to `hour=19.35` (alpenglow on mountains and warm station bay lighting), and verified `tv-at-fire-cannon` at TV quality tier.
- **Finish pass (1920x1080 `tv` & `mac`, day / dusk / night)**:
  - **Engine (`5,436` tris near, `3,190` far — under the 9,000-triangle near cap)**: Smooth 16-pt crowned paint shell with tall-rig clearcoat mirroring sky and snow and darker lower half, winter salt and meltwater streaks behind front and tandem rear wheels (`body.wgsl`), dark interior cab lining behind mirroring curved glass, smooth wrap-around chrome front bumper, rounded-corner grille with 7 horizontal louvres, smooth pill wing mirrors + spotters, real 3D stepped roller-shutter slats with dark return grooves, round 12-sided coiled hose reels, and whole unobstructed `FIRE` + `7` lettering on both doors, left upper header, and rear header.
  - **Station (`2,372` tris near, `1,008` far)**: Running-bond masonry joints and standing-seam upper walls, U-profile eave gutters with elbows, downpipes and splash blocks, sculpted snow blanket on hall and tower roofs, gooseneck barn-hood lamps glowing warmly over both doors at dusk/night, slushy dual-wheel tyre marks and expansion joints on the gently sloped concrete apron (parked tyres flush on top, `3.2 m` embankment skirt so no corner hangs in air), and `2.0 m` grass/stone/tree clearance around all concrete (`no_apron_corner_hangs_in_the_air_and_nothing_grows_within_two_metres_of_the_concrete`).
  - **Blaze integration**: Real burning shed, volumetric flames, billowing smoke, water ropes and soft-edged ice rink now render across `at-fire-cannon`, `at-fire-hose`, `ice-rink`, and `end-out`.
- **What is still weak**:
  - In `guns engine`'s scripted `night-siren` shot, no AI traffic car happened to sit right in front of the engine at that timestamp (the 180 m pull-over & stop behaviour is verified in `siren_pulls_traffic_over_and_stops_further_ahead_than_horn`); and in `split-screen`, P2's car did not exit onto foot before the scripted frame so the screenshot shows P2 still behind P1 rather than on foot with the hose (shared cannon + hose and dual hoses are verified in `two_players_share_one_fire_engine_cannon_plus_hose_and_dual_hoses`).
  - Frame times on real Apple TV and Mac graphics hardware have not been measured here (software rendering only).

## Prove it
- `cargo test --locked --profile quick -p guns-app -p guns-tools -p guns-models -p guns-life -p guns-audio`
- `cargo clippy --locked --workspace --all-targets --profile quick -- --deny warnings`
- `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings`
- `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`
- `python3 tools/gate`
- `guns engine core/target/engine3 1280x720 mac` and `tv` (three rounds inspected at full size).
