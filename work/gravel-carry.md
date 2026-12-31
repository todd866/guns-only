title: Balance a longer gravel slide on the throttle
area: world
rank: 99
size: 1h
state: underway
needs: breakaway-panels
skills: rust
files: core/lean/Traction.lean core/crates/guns-flight/src/car/traction_vectors.rs core/crates/guns-flight/src/car/mod.rs core/crates/guns-flight/tests/car.rs core/crates/guns-app/src/career.rs
branch: integration/rally-device
---
## Why
The driver should be able to balance a slide beyond the first half second, then choose when to catch it.
## Good looks like
Hold a controlled arc on loose gravel under power, unwind with opposite lock and retain control on exit. Preserve braking and paved steering.
## Prove it
Measure both directions at several speeds, compare lift and throttle, replay Hatcher Pass and check split screen.
