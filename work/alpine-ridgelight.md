title: Smooth moving silhouettes and light the distant ridges
area: world
rank: 96
size: 2h
state: done
needs: alpine-swipes
skills: rust, web
files: core/crates/guns-render/src/alpine.rs core/crates/guns-render/src/shaders/alpine.wgsl tools/qa/alpine-timing.mjs
---
## Why

Single samples break the distant trees and poles into dots. Fine crown and rock patterns sparkle when their details shrink below a pixel.

## Good looks like

Smooth the scene before drawing the instruments. Keep the shadow atlas single sampled and leave a bounded path for large displays. Filter small details using projected size and bring out the sides of mountain gullies.

## Prove it

Compare the same mountain views and GPU timings. Check a resize across the sample limit, a storm and the one-sample path.

## Done

8b300df7 passed 106 winter and 7 renderer tests, 38 offscreen renders, Web and verified signed Mac builds. Metal public lap and lift passed. Same park view went from 6.29 to 6.88 ms median GPU, 9.18 fps overall, 4 samples at 1366 and phone, 1 at 2200x1200, no sky flecks in the regression patch. Wing lap passed on 84ba1d19. Lint, demo and pictures passed, two baseline dogfight tests failed.
