title: Share mountain vertices and measure the cost of a ski frame
area: world
rank: 81
size: 2h
state: done
needs: alpine-requests
skills: rust, web
files: core/crates/guns-render/src/alpine.rs core/crates/guns-app/src/wheels/winter/hill.rs apps/web/test-alpine.mjs tools/qa/alpine-timing.mjs
---
## Why

The snowy terrain uploads six full vertices per cell and repeats the same transform at adjacent corners.

## Good looks like

Keep every crease and jump mark. Share terrain vertices, measure draw costs and check a full descent.

## Prove it

Compare the same scene on Metal and check the tile boundaries, material seams, finish and lift.

## Done

Runtime 60aa6d4f, probe 8bd55483. On Apple Metal 1366x768 against 21aec015 static buffers dropped from 98.16 to 35.33 MB and median mountain GPU pass from 7.21 to 5.83 ms. Loaded browser only 6.26 fps. Silent park lap, four landings and chair return passed. Mac Release package and signature verified. 52 winter and 5 renderer tests, demo, lints and budgets passed. Full tests stopped at baseline dogfight target.
