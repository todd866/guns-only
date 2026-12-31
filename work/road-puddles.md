title: Read standing water and stop lamps on a wet road
area: world
rank: 90
size: 2h
state: underway
needs: rally-wake
skills: graphics rust
files: core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/src/wheels/together.rs core/crates/guns-render/src/camera.rs core/crates/guns-render/src/lib.rs core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/shaders/frame.wgsl core/crates/guns-render/src/shaders/land/made.wgsl core/crates/guns-tools/src/drive.rs
branch: native-driving-cadence
---

## Why

In a squall the pickup can lose grip on a low spot that looks much
like the rest of the lane. The bright tail lamps stop at the bumper.

## Good looks like

Let standing water reflect the sky where the tyres lose grip. Keep
the pool fixed to the survey as wind moves the ripples. Break up the
reflection across the aggregate and keep the paint legible. Reflect
both drivers' stop lamps on wet pavement using each car's own pressure
and pose. Leave dry roads alone.

## Prove it

Use drive OUT 960x540 seward grip reflections. Compare both sides of
the pickup on dry pavement and in rain, holding the vehicle and its
lenses fixed. Check the two occupied cars through a pilot change.
Run the full gate and the television package check.

## Review

Offscreen at 960 by 540 the fixed-camera comparison found 2,554
red pixels on the left and 2,376 on the right during the squall,
and zero on either side in the dry. The test samples the bottom
fifth of the picture. The seat test kept pressure separate and took
away the second pair while the pilot was airborne. The full gate
and unsigned television build passed with 63 matching files.
The reflections approximate the stop lenses on local road normals.
They do not trace occlusion from traffic between the car and the road.
