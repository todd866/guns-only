title: Keep the climb, carry a gravel slide and let fog roll through the trees
area: world
rank: 98
size: 1h
state: underway
needs: stage-film
skills: rust
files: core/crates/guns-app/src/app.rs core/crates/guns-app/src/career.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/src/when.rs core/crates/guns-app/tests/front.rs core/crates/guns-app/tests/road.rs core/crates/guns-flight/src/car/mod.rs core/crates/guns-flight/tests/car.rs core/crates/guns-render/src/land/mod.rs core/crates/guns-render/src/land/paint.rs core/crates/guns-render/src/land/plants.rs core/crates/guns-tools/src/drive.rs
branch: integration/rally-device
---

## Why

The moving sun was uprooting the entire forest every frame. Leaving a
mountain outing also destroyed both buggies. Releasing a short pull on
loose gravel made the rack try to straighten the car straight away.

## Good looks like

Keep the forest and update its shadows separately. Clear the low fog
above the valley. Preserve both cars on a return visit within a session,
with the original base save and the deliberate road recovery intact.
Let a short pull carry into a powered arc and let countersteer catch it.

## Prove it

Run the front, road, car and rally tests and the full gate. Compare
`guns drive DIR 1280x720 seward woods pictures` on both revisions.
Check plant counts and CPU preparation separately from presentation time.

## Observed

At Bird Creek both runs loaded 128,166 plants and submitted 18,400 scenery
instances. The clear view kept the same trees and road. In mist the ridges
and distant traffic receded while nearby cars and lane markings stayed clear.
The pass return is held for this session. The permanent save still belongs
to the home world. Old stage times survive the change of replay rules.
