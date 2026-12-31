title: Supply the lookouts on the Seward Highway
area: world
rank: 64
size: 2h
state: underway
needs: alaska-map
skills: rust
files: core/crates/guns-app/src/wheels/ core/crates/guns-models/src/living/ core/crates/guns-render/src/land/
branch: native-road-stops
---
## Why

The first fuel station gives a driver a reason to pull over and a place to go next.

## Good looks like

Stop at the covered pumps, follow the arrow to a lookout and walk up to the timber kiosk.
Each stop has a different load. A saved drive remembers the cargo and finished runs.
Drivers who stay on the highway can pass every job.

## Prove it

From core, run the road integration tests and the wheels unit tests. Use
`target/quick/guns drive OUT 960x540 seward supplies` for the pumps and lookout,
and omit `supplies` for the highway, map and split screen.

## Observed

The controller script drove from the default start to the first pump without a hit.
All four loads survived a save and reload and were handed in on foot. Six offscreen
pictures at 960 × 540 showed clear asphalt at departure, the tanker and canopy clear
of trees, the kiosk beside the marsh, and distinct labels on the Bird Point map.
The two-player view marks the supply directions for the first driver.

The full gate found two failures in the dogfight suite. Both also fail on the
unchanged starting build, in scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
