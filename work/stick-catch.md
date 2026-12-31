title: Catch a sliding rally car with a smaller thumb movement
area: world
rank: 99
size: 1h
state: underway
needs: rally-catch
skills: rust
files: core/crates/guns-app/src/wheels/hands.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/src/rally/hands.rs core/crates/guns-app/src/rally/mod.rs core/lean/Pedals.lean core/crates/guns-app/src/wheels/pedal_vectors.rs
branch: integration/rally-device
---
## Why
The normal stick response leaves little authority in the middle of the travel when the rear steps out, especially with the added high-speed softening in free drive.
## Good looks like
Keep the normal response until the driver steers against a slide on gravel. Fade the extra leverage away with the slide, before recording steering for replay.
## Prove it
Check command bounds, neutral and full lock, surface transitions, mirrored slides, both seats and replay. Run the scripted stage with all control types.
