title: Fit the stage car with competition windows and a high stop lamp
area: world
rank: 95
size: 2h
state: underway
needs: ride-valves
skills: rust graphics
files: core/crates/guns-models/src/living/driven/seven.rs core/crates/guns-render/src/shaders/life/body.wgsl core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/tests/road.rs core/crates/guns-tools/src/drive.rs
branch: native-driving-cadence
---

## Why

The driver's helmet and cage look exposed from the roadside. The wing
obscures the upper part of the rear window at shallow viewing angles.

## Good looks like

Keep the seals, heated screen, sliding door vents, parked blades and
sun strip on their curved panels. Light a high stop lamp above the
wing on the brake. Keep it dark on parked cars and when reversing.
Stay within the body budget and preserve the driver's view.

## Prove it

Inspect guns drive OUT 960x540 seward panels rally from all six angles.
Append glass to sample the three working stop lights and both reverse
lights from the same camera. Run model, road and full workspace tests.

## Review

Inspected the six Seward views on the worker software renderer. Lowered
the side vent below the visor and checked the view past the wing. In
the cockpit comparison six colour channels changed by more than eight
levels and none by more than 35. Body geometry remains at 2,900 triangles.

The 960 by 540 glass replay checked three stop lights and two reverse
lights. Mean red in the high lamp rose from 36 to 143 under braking
and fell to 39 on release. Reversing alone measured 37. The road
tests cover the parked car and the other seat. The full worker gate
passed, including tests, lints and demo. These stills do not measure
on-device frame time.

The unsigned tvOS Release build passed with 63 matching package files.
