title: Absorb the mountain through the legs and land relative to the slope
area: world
rank: 91
size: 2h
state: done
needs: alpine-berms
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-flight/src/snow.rs tools/qa/alpine-grabs.mjs
---
## Why

The rider responds to landings using world vertical speed change and ignores terrain loading between jumps.

## Good looks like

Bend into compressions, extend over rolls and settle after slope-relative touchdowns while keeping the bindings planted.

## Prove it

Exercise the contact solver, verify joint travel with both sports and inspect actual slopes, jumps and recoveries.

## Done

Runtime 2211a893 passed 101 winter, 17 snow solver and 5 sound tests. Web and Mac builds, signature, lint, demo and render comparisons passed. Silent hardware runs completed public lap, wing, ski and board grabs and spin contest across attempts. Park transition steps below 7 mm. Revised capture timing passed skis and spin, board paid but repeat lift check timed out at 5 fps. Existing two dogfight failures remain.
