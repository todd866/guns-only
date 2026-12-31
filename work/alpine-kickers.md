title: Shape terrain park jumps and dye the take-off and landing
area: world
rank: 81
size: 2h
state: done
branch: job/alpine-kickers
needs: alpine-shuttle
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/hill.rs core/crates/guns-app/src/wheels/winter/park.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/tests.rs core/crates/guns-render/src/alpine.rs core/crates/guns-render/src/shaders/alpine.wgsl apps/web/test-alpine.mjs
---
## Why

It is hard to see where the snow rises or where to land. Every line across the park hits the same jump.

## Good looks like

The centre line still carries a full trick run. Both sides have a visible ride around. Dye conforms to each take-off and landing.

## Prove it

Ride the park down the centre and the sides. Inspect approach and landing at speed and check the paid contest.

## Done

d1658d50. All 43 winter tests passed including both bypass lanes on skis and board. Silent web contest scored 1870 with four landings, 30 credits won and lift return. Snowfall at 390 width showed four landings with no falls. Inspected light and dark scorecards at 390 and 1366. Mac Release package and signature verified. Lints and demo passed. Full tests stopped on the same two baseline dogfight failures.
