title: Throw powder off a loaded edge
area: world
rank: 74
size: 2h
state: done
branch: job/alpine-spray
needs: alpine-traverse
skills: rust, flight, rendering
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-render/src/alpine.rs core/crates/guns-render/src/shaders/alpine.wgsl core/crates/guns-tools/src/drive.rs apps/web/test-alpine.mjs
---
## Why

Opaque snow triangles stick to the rider and disappear on take-off. Tracks bridge short hops.

## Good looks like

Loose snow arcs from the loaded edge and drifts behind the rider. Braking and touchdown leave different patterns. Tracks follow the slope and stop at a lip.

## Prove it

Compare powder and packed snow, both edges, jump and landing in motion and split view. Check renderer and game builds.

## Done

66e617a1. All 29 winter tests passed including track gaps, powder decay and 100 guide bookings. Inspected storm, brake, landing, ski carve and split view among 38 worker renders. Web and Mac release built, package and signature verified. Silent Apple Metal replay cleared 3 gates in 23.03 s, 60 FPS median downhill, chair returned. Local gate passed after spelling correction. Clippy and full demo passed. Full test suite still fails two baseline dogfight tests scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
