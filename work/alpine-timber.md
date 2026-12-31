title: Break up the spruce silhouettes along the lower runs
area: world
rank: 75
size: 2h
state: done
branch: job/alpine-timber
needs: alpine-spray
skills: rust, rendering
files: core/crates/guns-app/src/wheels/winter/forest.rs core/crates/guns-app/src/wheels/winter/hill.rs core/crates/guns-render/src/alpine.rs core/crates/guns-render/src/shaders/alpine.wgsl
---
## Why

Young trees at the finish look like two stacked cones. Mature trees have large gaps between branches.

## Good looks like

Spruce have irregular crowns, shaded needles and snow caught on branches. Preserve the clearing, the sightlines through the gates and the smooth descent.

## Prove it

Compare the same finish before and after, inspect split views and measure the cost during a storm run.

## Done

Game c10313a1. 29 winter and 3 renderer tests passed, including opposing views. Inspected chair, park, split and storm finish across 38 worker renders and silent browser runs. Paired Metal runs both averaged 60 FPS from acceleration to finish, worst gap 18.8 ms versus 18.7 ms. The startup interval still hitches. Web and Mac release built and package verified. Local gate, lints and demo passed. Full suite still fails baseline dogfight tests scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
