title: Shape the coastal pickup at eye level
area: world
rank: 73
size: 3h
state: underway
needs: coast-grip
skills: rust, graphics
files: core/crates/guns-app/src/wheels/mod.rs core/crates/guns-life/src/picture.rs core/crates/guns-models/src/living/ core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/shaders/life/ core/crates/guns-tools/src/drive.rs
branch: native-sculpt-pickup
---
## Why

A blank bumper, square lamps and flat panels stand out at the height of
the driver's eyes. The last cab also exceeded the per-part triangle budget.

## Good looks like

Model the nose and bed fittings as separate assemblies. Shape the bumper,
hood and guard lips with continuous lighting across rolled surfaces.
Preserve the sharp shut lines. Give brushed hardware its own reflected
sky, separate from the finish on the paint and glass.

Put a small contact shadow under each loaded wheel. Undo its rotation
so the patch stays under the axle while the rim turns.

## Prove it

Compare bow, stern, profile and gate from the drive picture tool with
seward panels. Check the near model limits and the working stop lamps.
