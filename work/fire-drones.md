title: Firefighting drones from the engine's roof
area: world
rank: 42
size: 3h
state: done
needs: fire-in-the-game
skills: rust, words
files: core/crates/guns-app/src/blaze/drones/mod.rs core/crates/guns-app/src/blaze/drones/hose.rs core/crates/guns-app/src/blaze/drones/line.rs core/crates/guns-app/src/blaze/drones/page.rs core/crates/guns-app/src/blaze/drones/tests.rs core/crates/guns-models/src/living/fire_drones.rs core/crates/guns-tools/src/drones.rs core/crates/guns-render/src/finish.rs core/crates/guns-render/src/shaders/develop.wgsl
---
## Why
A fire engine cannot always reach a roof hole or see coals glowing through thick smoke. Sending up clever
little birds from the roof — a heat-seeing scout, a tethered hose drone, and a line of six water-bag
carriers — gives solo and one-thumb players a tactile aerial way to fight the same fire.

## Good looks like
- `Flock::launch(from, heading)` starts from any parked truck within 60 m of the fire (and is ready for
  `blaze/engine.rs` to call). One press changes between truck and drone; the truck waits while returning
  drones fly home and land on the roof by themselves.
- Every drone reuses `guns-flight/src/quad.rs` (`Spec::FIRE`: 1.1 m, 14 kg loaded, heavier and calmer,
  holds its spot in wind) and `guns-app/src/quad/hands.rs`. On glass and on the television remote, one
  thumb points where it should go and height clears the ground and roofs automatically.
- `Fire::updraught` throws a drone up and tips it over strong flames before its computer catches itself.
  Thick smoke blinds the ordinary camera; prolonged radiant heat (`Fire::heat_at`) blinks the lamp ring,
  turns the drone away to land on the roof, and makes it sulk for 10 seconds (never destroyed).
- Heat view runs in the last pass (`Finish` / `develop.wgsl`) from `Fire::cells` (heat, coals and place)
  and `Life::warm_spots` (people, animals, engines and drones): snow black, warm bodies grey, fire and
  hidden coals under roofs glowing white through smoke, with one small cross in the middle and no words.
- The hose drone pulls a smooth 40 m sagging, swinging line, pulls back at its end, pours 4 L/s into
  burning roof patches (`Stream::Hose`), and leans against `Jet::push`.
- Up to six bag drones follow the leader's trail 5 m apart like geese with 20 L cloth bags (`Stream::Bag`),
  drop over a spot or along a front at one press, peel off in wide banked return arcs, refill in 4 s on
  the roof and rejoin automatically. Full bulging bags and limp empty bags are told apart by shape alone.
- Batteries last 90 seconds in the cold (lamp collar shifting white to amber); when one heads home, a
  charged reserve lifts off the roof in the same breath so nobody waits.

## What was seen, and what is still weak
Three rounds of full-size `guns fire-drones` (`1280x720`, `mac` and `tv`):
- Round 1 caught drones floating above the pickup roof, bags hanging below the skids, a sharp kink in the
  40 m hose after uncoiling, mid-grey thermal snow and a hard halo boundary around fire hotspots, plus
  spruce trees blocking low camera angles.
- Round 2 lengthened the landing skids to 0.34 m around a rugged slate-canvas water bag, added smooth
  catenary draping and 12 Verlet passes, and tightened the thermal hotspots; it revealed a daylight snow
  shadow-edge band and an inverted headlight cone at night.
- Round 3 anchored skids flush onto the cab roof crown, smoothed the hose with two Laplacian passes before
  Catmull-Rom subdivision, and fixed night thermal snow and shadow edges. Both `mac` and `tv` match cleanly.

Still weak:
- In daylight heat view, direct sunlit snow still shows slightly brighter grey pools than deeply shadowed
  snow; a material temperature channel in the scene pass would make daytime snow uniformly black.
- On a short-cab pickup the rear six bag drones extend back over the open bed until `blaze/engine.rs`
  provides the full-length fire engine roof.
- Until `guns-render/src/life/blaze.rs` replaces the puff stand-in and draws the shed, the fire reads as
  bright puffs without walls and the 4 L/s hose stream is faint against snow.
- Frame time on Apple TV and MacBook Air was not measured here (software rendering only).

## Prove it
- `cargo test --locked --profile quick -p guns-app --lib blaze::`: one-thumb child flight, updraught throw
  and 10 s heat sulk, 3 rounds of 6 bags putting out a small shed fire and 5 rounds only slowing a big one,
  heat view finding hidden coals with no flame, 40 m hose sag/tension/recoil lean, and 90 s battery hot-swap.
- `guns fire-drones OUT 1280x720 mac` and `tv`: ten views covering roof row, take-off, goose line behind
  and below against smoke, drops, updraught, 40 m hose, and day, night and town heat views.
- `python3 tools/gate`, `cargo clippy --locked --workspace --all-targets --profile quick -- --deny warnings`,
  and `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`.
