title: Unwind digital steering promptly when catching a gravel slide
area: world
rank: 99
size: 1h
state: underway
needs: rally-cabin
skills: rust
files: core/crates/guns-app/src/wheels/hands.rs core/crates/guns-app/src/rally/hands.rs core/lean/Pedals.lean core/crates/guns-app/src/wheels/pedal_vectors.rs
branch: integration/rally-device
---
## Why
Pressing the opposite key or D-pad direction takes much longer to reach centre than letting go. A driver catching the rear can spend the first quarter second still steering into the bend.
## Good looks like
Release and reversal unwind at the same rate until centre. Spend the remainder of the tick turning in at the usual speed. Preserve the physical rack and analogue stick.
## Prove it
Compare release and reversal over both signs and several speeds. Measure the vehicle response after a pull, check recorded input and replay the rally runs.
