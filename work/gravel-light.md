title: Read the loose crown and washboard from the driver's seat
area: world
rank: 99
size: 1h
state: underway
needs: gravel-balance
skills: rust, graphics
files: core/crates/guns-core/src/lib.rs core/crates/guns-flight/src/car/mod.rs core/crates/guns-world/src/gravel.rs core/crates/guns-app/src/wheels/under.rs core/crates/guns-render/src/shaders/land/made.wgsl core/crates/guns-tools/src/drive.rs
branch: integration/rally-device
---
## Why
The springs feel the gravel before the driver can read it. Show the road profile under the tyres on both machines.
## Good looks like
Broken stone follows the loose crown. Ruts stay visible past the bonnet. Ripple shading fades before aliasing.
## Prove it
Compare the same cockpit and two-driver bends, check washboard response and verify the signed TV build.
