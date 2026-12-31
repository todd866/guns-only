title: Follow curved drift sectors between paired flags
area: world
rank: 99
size: 1h
state: underway
needs: roadside-events
skills: rust
files: core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/src/wheels/events.rs core/crates/guns-app/tests/road.rs core/crates/guns-life/src/picture.rs core/crates/guns-models/src/living/mod.rs core/crates/guns-models/src/living/props.rs core/crates/guns-tools/src/drive.rs
branch: integration/rally-device
---
## Why
Drivers need to see where a slide will count before they turn in.
## Good looks like
Both directions follow the through road from the first tall banners to the last pair. Short flags follow the curve.
## Prove it
Enter each signed sector in a rally car using pad inputs, score and leave under power.
