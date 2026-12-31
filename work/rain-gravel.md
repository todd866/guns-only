title: Read the wet gravel surface from the driving seat
area: world
rank: 99
size: 1h
state: underway
needs: gravel-view
skills: graphics, rust
files: core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/shaders/life/body.wgsl core/crates/guns-world/src/gravel.rs core/crates/guns-render/src/shaders/land/made.wgsl core/crates/guns-app/src/wheels/under.rs core/crates/guns-tools/src/drive.rs
branch: integration/rally-device
---
## Why
Free drive reduces gravel grip in squalls while the same road still looks dry.
## Good looks like
Wet aggregate darkens, packed paths reflect the sky in broken patches and loose shoulders stay rough. Dry stages and airstrips retain their old surface.
## Prove it
Compare the same road and lighting with the film switched off and on. Brake from 72 km/h in the packed lines and on displaced gravel with both dry and wet contacts.
