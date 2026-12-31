title: Race two local drivers over Hatcher Pass
area: world
rank: 98
size: 2h
state: underway
needs: stage-sight
skills: rust
files: core/crates/guns-app/src/app.rs core/crates/guns-app/src/rally/mod.rs core/crates/guns-app/src/rally/page.rs core/crates/guns-app/src/wheels/together.rs core/crates/guns-app/tests/front.rs core/crates/guns-tools/src/drive.rs docs/game/couch.md
branch: native-driving-cadence
---

## Why

A rally invitation should keep both controllers and both views on the road.

## Good looks like

Each car gets its own controls, camera, route signs and time. The rival appears
as a ghost. Both drivers can take the fastest line. Wait for both finishers
before offering a rematch. Keep solo records separate.

## Prove it

Run the front and rally suites, inspect the two views in the duel pictures
and check the television package. Try a late join, reconnect, finish, restart
and return to the base.

## Review

Both hosts invited from the base. Two scripted pad drivers reached the flags,
recorded distinct times and restarted together. The late arrival got separate
lights and reconnected without resetting the first run. Front and rally
suites passed 87 tests with four ignored. In the software pictures the two
views showed the same lights, a chase camera beside a cockpit, a ghost
through the windscreen and the faster time in green. The full gate and
device play are separate checks.
