title: Knock down only the rails the bumper touches
area: world
rank: 99
size: 1h
state: underway
needs: valley-mirrors
skills: rust, graphics
files: core/crates/guns-app/src/app.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/src/wheels/fences.rs core/crates/guns-app/src/wheels/under.rs core/crates/guns-app/tests/road.rs core/crates/guns-core/src/frame.rs core/crates/guns-render/src/lib.rs core/crates/guns-render/src/land/mod.rs core/crates/guns-render/src/land/towns.rs core/crates/guns-render/src/shaders/land/buildings.wgsl core/crates/guns-render/src/shaders/land/land.wgsl core/crates/guns-tools/src/drive.rs
branch: integration/rally-device
---
## Why
The old gate hid rails around either camera. A parked vehicle could make a fence disappear.
## Good looks like
Hit a panel, see it fall in the direction of travel and leave a gap for both drivers and walkers.
## Prove it
Drive through a surveyed fence. Check both views, refresh the nearby collision cache and inspect the three stages of contact.
