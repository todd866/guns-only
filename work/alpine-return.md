title: Make the return to Alyeska readable on a phone
area: world
rank: 77
size: 2h
state: done
branch: job/alpine-return
needs: alpine-arrival
skills: rust, web
files: core/crates/guns-app/src/wheels/page.rs core/crates/guns-app/src/wheels/atlas.rs core/crates/guns-app/src/wheels/mod.rs apps/web/test-alpine.mjs
---
## Why

Leaving the park puts road controls on top of the location and speedometer.

## Good looks like

Players can read the road instruments and return through Routes with touch and keys.

## Prove it

Inspect phone and laptop captures and play the return journey with the same wallet.

## Done

14e521c4. The phone and keyboard trips both reached Snow, returned on a board, spent 15 credits and left without a second download. Inspected phone and laptop pictures. Mac and web built, package and signature verified. Saved car test and 29 winter tests passed before the final map sizing adjustment. Lints and demo passed. Same two existing dogfight failures.
