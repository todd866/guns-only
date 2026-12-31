title: Carry the colour and shape of the tundra up the pass
area: world
rank: 94
size: 2h
state: underway
needs: rally-heath
skills: graphics rust
files: core/crates/guns-render/src/shaders/land/grass.wgsl core/crates/guns-render/src/shaders/land/north.wgsl core/crates/guns-render/src/shaders/land/land.wgsl core/crates/guns-tools/src/drive.rs core/crates/guns-render/src/land/mod.rs
branch: native-rally-couch
---

## Why

At road speed the pass is dotted with separate tufts and small
pyramids. The detail gives little sense of the scale of the valley.

## Good looks like

Gather the shrubs into uneven beds that can be seen across the bend.
Let broken slabs stand clear where the plants thin out. Keep the stone
and the finer edges together when the camera moves. Keep the road
and boards visible without spending more triangles.

## Prove it

Check the indexed faces close all the way round. Drive the stage in
both views and compare five marks with the earlier run. Check the
television build and the full gate.

## Review

The first tall sprays looked like spikes. Bringing the branches
in and using the existing sheet to break up the outline gives
low clumps. The soil under the main root darkens at close range.
Five indexed strips shape a stone where the near draw used to
skip that root. The field and close draws keep their index counts.

The chase and cockpit pictures at 12, 80, 810, 1510 and 3056 m
matched the earlier chase replay in time and speed. Both gates
and the hairpin boards are visible. The final full gate and the
unsigned television Release build passed, including the 63-file
package check. The software pictures cannot measure the cost of
the extra foliage shading on television hardware.
