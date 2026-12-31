title: Drive a sustained gravel powerslide without a handbrake
area: world
rank: 99
size: 3h
state: underway
needs: ratio-drag
skills: rust graphics
files: core/crates/guns-app/src/rally/guest.rs core/crates/guns-app/tests/rally.rs core/crates/guns-flight/src/car/mod.rs core/crates/guns-flight/tests/car.rs core/crates/guns-app/src/career.rs core/crates/guns-app/src/wheels/trail.rs core/crates/guns-app/src/wheels/view.rs core/crates/guns-tools/src/drive.rs
branch: integration/rally-device
---
## Why
The steering rack was catching a deliberate slide even when the driver held power into the turn.
## Good looks like
Let a driver rotate the rally car, hold the angle with the throttle and accelerate through a common exit gate. Show the loose surface at the rear tyres and follow the exit with the chase camera.
## Prove it
Compare both directions, opposite lock and exit speed. Verify Hatcher Pass through a pad replay, full stage, split screen and chase captures.
