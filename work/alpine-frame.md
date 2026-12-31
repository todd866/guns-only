title: Keep the rider above the gate needle through uphill turns
area: world
rank: 80
size: 2h
state: done
needs: alpine-plume
skills: rust
files: core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/tests.rs tools/qa/alpine-slide.mjs
---
## Why

The downhill camera looks up the hill so far on a hard turn that the board drops behind the gate needle.

## Good looks like

Keep the feet and tails above the instruments through a full turn. Preserve the helmet and wing views.

## Prove it

Turn uphill on skis and a board. Check near and far terrain, fast and slow approaches and both panes.

## Done

ada2c91e. 80 winter tests passed including hairpin projection on five runs and three screen shapes. Web build, lints, demo and pictures passed. Full suite stops at dogfight. Silent Metal run queued for visual check.
