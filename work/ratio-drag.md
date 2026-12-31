title: Balance a gravel turn on engine braking through each ratio
area: world
rank: 99
size: 2h
state: underway
needs: gravel-carry
skills: rust lean
files: core/crates/guns-app/src/career.rs core/crates/guns-flight/src/car/gearbox.rs core/crates/guns-flight/src/car/mod.rs core/crates/guns-flight/tests/car.rs core/crates/guns-flight/tests/coast_grip.rs core/lean/Gearbox.lean core/crates/guns-flight/src/car/gear_vectors.rs
branch: integration/rally-device
---
## Why
The same lift in a short gear and a long gear currently gives identical engine drag.
## Good looks like
Load the front tyres by lifting before a hairpin. Feel less drag in the fast sweepers. Keep a continuous response through shifts and preserve braking and parking.
## Prove it
Compare left and right gravel corner traces across all five gears. Check shift endpoints, Lean bounds, generated vectors and full driving regressions.
