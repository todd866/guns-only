title: Keep the light on the rock as the car turns
area: world
rank: 94
size: 1h
state: underway
needs: rally-pressing
skills: graphics rust
files: core/crates/guns-render/src/shaders/land/north.wgsl core/crates/guns-render/src/shaders/land/grass.wgsl
branch: native-rally-road
---

## Why

Pairs of dark and light pixels form steps across the rocks above the
hairpin. The same pattern runs down the slope at the next right.
Willow tops repeat at one height beside the gravel.

## Good looks like

Give the rock a slope in world space that holds still as the eye
moves. Let fine cuts fade with distance. Break up the height and
spread of the willow beds without adding draws or samples.

## Prove it

Compare the chase and cockpit replays of rally OUT 1152x648.
On the hairpin compare mean absolute differences in eight-bit luma
between horizontal neighbours starting on even and odd columns.
Use the rock from (312,6) up to but excluding (492,100). Repeat
at (923,110) to (1117,182) on the hillside. Inspect the snow,
shrubs and road at all five points. Run the full gate.

## Review

The first cut removed the checkerboard but left long bands where
the bedding ran parallel to the slope. Giving the projection more
weight along the ground shortened the bands. Before and after the
change, even and odd column differences were 2.00 and 6.18 then
5.31 and 5.40 at the hairpin. On the next hillside they were
2.14 and 4.97 then 3.98 and 3.98. These are software renders using
the television preset. They do not measure device performance.

Checked the five chase and five cockpit pictures, including the
turn boards against the snow. The full gate passed. The unsigned
television build passed its package check with 63 matching files.
