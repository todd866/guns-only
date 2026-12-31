title: Ride through flexible Skyline obstacles
area: world
rank: 96
size: 3h
state: done
needs: alpine-ridgelight
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-tools/src/drive.rs tools/qa/alpine-descent.mjs docs/game/alyeska.md apps/web/test-alpine.mjs
---
## Why

Skyline counts a gate at the harness but flying through its rim feels exactly like open air. A skier can also run through the poles.

## Good looks like

Distinguish a clean line from a brush and a wide miss. A yielding obstacle moves at contact. The pilot braces on the struck side, recovers and can steer away. Credit each gate at most once.

## Prove it

Measure centre and edge passes, inspect the reaction, fly the course in both lanes and wind, then take the lift for a new lap.

## Done

4c7cad28 passed 113 winter, 17 snow and 7 renderer tests, 41 offscreen views, web and signed Mac builds. Inspecting the clip showed the left hand tuck, the tube bend and the sail refill. Six motion shots on 4fa8a912. Silent Metal run on d0d5ad74 caught the wingtip, ground 130 m, landed 8.9 m from centre, kept 137 credits through the lift and returned. Median 60 fps across the descent. The first run under load timed out with slow frames. Inspected phone and desktop light and dark captures. Lints, demo and pictures pass. Two baseline dogfight failures persist.
