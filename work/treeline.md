title: Reflect the local tree line in vehicle glass and paint
area: world
rank: 74
size: 2h
state: underway
needs: stage-seven
skills: rust, graphics
files: core/crates/guns-render/src/land/skyline.rs core/crates/guns-render/src/land/mod.rs core/crates/guns-render/src/lib.rs core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/shaders/life/body.wgsl core/crates/guns-models/src/living/driven/seven.rs
branch: native-treeline
---
## Why

A fixed reflection of distant hills gives no sense of passing through trees.

## Good looks like

Glass and paint pick up the ridge and canopy around the car. Racing stripes
follow the shape of the door. An open pass has more sky in the windows.
Turning the camera leaves the scenery anchored around the vehicle.

## Prove it

Check continuity through north and occlusion by the taller tree. Compare
Seward panel views on the truck and rally car and drive Hatcher Pass.

## Review

On the wooded road, the blue stripe now catches the sky along its top edge,
and the rear quarter window goes from blue to silver around the car. The
pickup windscreen remains fairly uniform from the front. This is a silhouette
of trees and terrain shared near the closest car, with no reflected traffic
or buildings. The first normal packing overshot unit length, corrected by
using the same truncation as the rest of the mesh. All model tests passed.
