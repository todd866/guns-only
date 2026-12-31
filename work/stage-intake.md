title: Shape the stage car intake and fit a stone guard
area: world
rank: 95
size: 1h
state: underway
needs: stage-glazing
skills: rust graphics
files: core/crates/guns-models/src/living/driven/seven.rs core/crates/guns-models/src/living/shape.rs core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/shaders/life/body.wgsl
branch: native-driving-cadence
---

## Why

The flat rails and square front ducts look like a fence in roadside views.

## Good looks like

A swept cooling opening with a continuous guard, recessed fins and
shadow at the rim. Preserve the four spots and the body triangle budget.

## Prove it

Compare all six body views on the worker. Test the mesh seams, front
normals and material mapping. Run the full gate.

## Review

Inspected bow, profile, stern, gate, chase and seat at 960 by 540 on
the worker software renderer. The first view exposed the white band
across the bonnet return. The final car carries both stripe colours
around the fold and meets all seven brow stations. In the cockpit
comparison with 26d9524a7, seven RGB channels out of 1,555,200 changed
by more than eight levels and none changed by more than 35. No chase
channel changed by more than eight. These stills do not verify motion
or device frame time.

The 37 model tests and the material mapping check passed. Body and
cabin stayed at 2,900 triangles. The worker passed the full gate and
the unsigned tvOS Release package matched all 63 files.
