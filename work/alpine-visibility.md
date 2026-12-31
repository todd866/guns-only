title: Build only moving geometry that can reach each resort camera or its shadows
area: world
rank: 92
size: 2h
state: done
needs: alpine-crossarms
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-render/src/alpine.rs tools/qa/alpine-timing.mjs
---
## Why

The moving stream rebuilds and uploads unseen chairs, flags and old tracks, with fresh buffers in each pane.

## Good looks like

Recycle moving storage and reject invisible objects before tessellation while preserving offscreen casters and split views.

## Prove it

Measure geometry counts against the same uncropped scenes. Exercise the edges of camera and shadow volumes and run a hardware lap.

## Done

Runtime d7a3baa6 and test 74369ea9 passed 103 winter and six renderer tests, web and signed Mac builds, lint, demo and render comparison. 48 views retained every potentially visible and shadow triangle, 1749114 to 782592 vertices. Silent hardware public lap and slalom passed, park uploads fell 27 percent. Game 7.1 fps between blank controls at 5.3 and 8.3, no frame speed claim. Two existing dogfight failures.
