title: Give the coast pickup open arches and a finished cab
area: world
rank: 71
size: 2h
state: underway
needs: tideline-kart
skills: rust, graphics
files: core/crates/guns-app/src/wheels/mod.rs core/crates/guns-life/src/picture.rs core/crates/guns-models/src/living/ core/crates/guns-render/src/shaders/life/body.wgsl
branch: native-headlook
---
## Why

A camera that can turn to the side reveals blank panels across the
wheels, a bare passenger door and windows without any curvature.

## Good looks like

The pickup has real wheel openings, a formed bonnet, a ribbed bed,
running boards and separate glass seals. Look across the cab for
the armrest, door handle and dash trim. The kart sits behind a rolled
nose with visible tie rods. Its driver wears a helmet with a visor.

## Prove it

Run the living model checks, render seward cabin-tv and seward kart, and
compare at matched angles. Check the panel and tyre triangle counts.
The reflection uses a sky and horizon approximation. It cannot show
an accurate reflection of a passing car or a roadside building.
