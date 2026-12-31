title: Stand on the launch deck and celebrate a Skyline landing
area: world
rank: 90
size: 2h
state: done
needs: alpine-descent
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/ tools/qa/alpine-descent.mjs
---
## Why

Both riders need to stand on the same launch deck. On landing the results cover the rider and the crowd.

## Good looks like

Frame both athletes on the launch platform, then show the skier against the cheering crowd and landing circle with a legible score breakdown.

## Prove it

Verify both starts, landing and lift return. Inspect the spectator reaction and the score in a live run.

## Done

40556bd8. All 88 winter and 4 snow sound tests passed including both launch lanes and camera bounds. Silent headless Chromium Apple Metal ran summit through lift return, 8 of 9 gates, 130 m on cable, 8.1 m from centre, 1668 points, +33 credits. Inspected 390x844 and 1366x768 dark and light captures. Web launcher ranges, release Mac package and signature verified. Lints, demo, pictures pass. Full suite still stops on baseline dogfight failures.
