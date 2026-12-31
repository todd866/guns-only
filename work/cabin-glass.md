title: Read road instruments through curved glass and clear the driver's eyeline
area: world
rank: 99
size: 1h
state: underway
needs: stage-tail
skills: rust
files: core/crates/guns-app/src/rally/page.rs core/crates/guns-app/src/wheels/page.rs core/crates/guns-render/src/overlay.rs core/crates/guns-render/src/shaders/overlay.wgsl core/crates/guns-models/src/living/driven.rs core/crates/guns-models/src/living/driven/works.rs core/crates/guns-models/src/living/driven/gloves.rs core/crates/guns-render/src/shaders/life/body.wgsl core/crates/guns-app/src/wheels/view.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/src/app.rs core/crates/guns-app/src/radio/page.rs core/crates/guns-models/src/living/shape.rs core/crates/guns-render/src/life/mod.rs
branch: integration/rally-device
---
## Why
Driving from the seat needs a clear windscreen and legible gauges. Controls should pick up light from their edges.
## Good looks like
No floating duplicate speedometer over a working dashboard. Read each bend over trees and sky. Keep the map selection visible from across the room.
## Prove it
Inspect day and night cockpit, route book, rally and split views. Check vehicle and overlay budgets.
