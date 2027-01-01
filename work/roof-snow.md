title: Snow lies on roofs instead of painting them white
area: world
rank: 60
size: 3h
state: done
needs:
skills: rust, wgsl
files: core/crates/guns-render/src/land/buildings.rs core/crates/guns-render/src/shaders/buildings.wgsl
---
## Why

From the road a winter roof is a flat white sheet with a knife edge. Real snow is half a metre thick, rounded at the eaves, sags a little over
them and melts back from a warm chimney. It is the first thing you see in every street of Girdwood and at the resort.

## Good looks like

Near the eye the snow has depth: a blanket over the ridge and down both sides, thinnest at the top, with a rounded edge at the eaves and gables.
Its thickness wanders slowly, so two houses side by side differ. A bare dark ring stands round each chimney. On some steep metal roofs it has
slid off one side and lies along the wall. Far off it is as it is now. In summer nothing changes.

A shape that works: depth × slow noise × `sqrt(1 - (1 - e/w)²)`, with e the distance from the edge and w 0.42 m at the eaves and 0.36 m at the
gables, and 0.10 m of sag past the eaves. The idea is from an open project that draws a city in Blender (MIT, Prithvi-Web); no code is taken.

## Prove it

Pictures before and after of a street in Girdwood and the resort, near and at 200 m, by day and at dusk, on `tv` and `mac`; look at each at full
size. The Apple TV budget in budgets.md holds, measured with `guns time`. No gap between snow and roof from below, none through a wall.

## Done

Snow with rounded eaves on the nearest roofs (land/roofs.rs, roof_snow.wgsl). guns drive at town and at the resort, tv and mac, looked at. Lint clean, tests pass. Television frame +0.3 to +0.6 ms of 13 in town, with the parked cars, by paired runs.
