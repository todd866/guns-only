title: Keep the other driver and the road in sight through the pass
area: world
rank: 98
size: 1h
state: underway
needs: stage-budget
skills: rust
files: core/crates/guns-app/src/app.rs core/crates/guns-app/src/rally/page.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/tests/rally.rs core/crates/guns-models/src/living/driven.rs core/crates/guns-render/src/land/mod.rs core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/shaders/land/made.wgsl core/crates/guns-render/src/shaders/life/body.wgsl core/crates/guns-tools/src/drive.rs
branch: integration/rally-device
---

## Why

The chase car sees a blue outline even when the driver ahead is well clear.
The cockpit repeats the speed over the driving hand. Two drivers skip the
road closure that keeps ordinary traffic off a solo stage.

## Good looks like

Show the live rival with glass, a driver and contact shadows. Let the cars
pass through each other without blocking either camera. Keep the blue shell
for a saved run. Light the gravel banks along the surveyed wheel paths on Mac.

## Prove it

Use `guns drive DIR 1280x720 seward film mac 26 10` for ten seconds of the
two-driver trial at 50 pictures a second. Use `tv` at 3840x2160 to inspect
the shared television scale. The offscreen sequence checks motion and
composition only. It does not measure presentation time on the device.

## Observed

The old chase view at 30.3 seconds showed a green traffic car cutting
through the rally car. The driver's view had a wall of dust and one red
lamp. Both were clear on the same frame after the change. The other driver
remained visible through the bend. Both runs produced 500 pictures and
the same distances at each second. At 720p the instruments still have
stepped edges and the shrubs repeat. Check the cost of drawing the full
second car on the television before release.
