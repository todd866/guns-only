title: Balance a rally slide while unwinding the steering
area: world
rank: 99
size: 1h
state: underway
needs: gravel-power
skills: rust
files: core/crates/guns-flight/src/car/mod.rs core/crates/guns-flight/tests/car.rs core/crates/guns-app/src/career.rs core/lean/Traction.lean core/crates/guns-flight/src/car/traction_vectors.rs
branch: integration/rally-device
---
## Why
Releasing the stick through centre during a gravel slide should leave time to balance the car on throttle.
## Good looks like
A driver can carry a short slide on power, catch it sooner with opposite lock and straighten without a pendulum swing.
## Prove it
Replay the same short pull in both directions at several speeds. Measure entry, carry and recovery alongside the existing road and rally tests.
