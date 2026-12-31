title: Keep the packed line visible into the next gravel bend
area: world
rank: 99
size: 1h
state: underway
needs: stick-catch
skills: graphics, rust
files: core/crates/guns-render/src/shaders/land/made.wgsl core/crates/guns-world/src/gravel.rs
branch: integration/rally-device
---
## Why
Gravel loses the driving line as the camera looks along the road. The fallback highlights the centre of a lane instead of the wheel paths.
## Good looks like
Use the tyre survey across the road. Filter the packed and loose bands at the width of a pixel, even in a grazing view. Let snow wear along that line as well.
## Prove it
Compare projected coverage with the actual tyre function, validate both shader precisions and inspect hairpins from the seat, behind and in split screen.
