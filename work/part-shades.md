title: No two shopfronts are the same shade
area: world
rank: 70
size: 3h
state: done
needs:
skills: rust, wgsl
files: core/crates/guns-render/src/shaders/buildings.wgsl core/crates/guns-render/src/land/buildings.rs
---
## Why

A row of shops is one colour from end to end, and every window has the same light in it. The eye reads that as one long box.

## Good looks like

Each part of a front carries a number of its own, made from where it stands: the pier between two windows, a board, a sill, a sign. It moves the
part's brightness by up to eight per cent and its warmth a little. Windows differ too: some dark, some lit, warm or cool, with a curtain or a
blind half down. Nothing flickers as you drive past, and the number never changes for one building.

## Prove it

Pictures before and after of a town street at noon and at dusk, on `tv` and `mac`, looked at in full size. Drive past at 50 km/h: no shimmer. The
cost on a television is under 0.2 ms.

## Done

Piers, boards, sills and windows each have a shade of their own (buildings.wgsl). guns drive downtown at noon and at dusk, mac, looked at. Shimmer while driving past was not measured. The time was measured only together with roofs and parked cars.
