title: Carry a gravel slide on the throttle
area: world
rank: 98
size: 1h
state: underway
needs: thrown-gravel
skills: rust
files: core/crates/guns-flight/src/car/mod.rs core/crates/guns-flight/src/car/traction_vectors.rs core/crates/guns-flight/tests/car.rs core/lean/Traction.lean core/crates/guns-app/src/career.rs
branch: integration/rally-device
---

## Why

At 90 km/h a brief lift starts a slide, but feeding in power can leave
less angle than staying on maintenance throttle.

## Good looks like

Move some of the front axle's drive rearwards on loose ground while
the driver holds the bend. Leave braking, recovery and split grip alone.
Keep previous times and retire incompatible ghost inputs.

## Prove it

Check conserved drive and limits against Lean. Compare both directions
at three speeds, including a short countersteer and straight recovery.
Run the stage tests and measure two views on the TV.
