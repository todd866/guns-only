title: Keep the shadow on the road as the rally car rolls and jumps
area: world
rank: 94
size: 2h
state: underway
needs: rally-pair-hud
skills: graphics rust
files: core/crates/guns-render/src/life/road.rs core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/shaders/life/shade.wgsl core/crates/guns-tools/src/drive.rs core/crates/guns-flight/src/car/mod.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/tests/road.rs
branch: native-rally-road
---

## Why

A bright strip under the rear of the car makes the tyres look detached
on gravel. With fewer than two loaded wheels the shadow can follow the
body into the air.

## Good looks like

Keep a loaded tyre's imprint at the point of contact and aim it along
the road. Occlude the sky under the rubber and both overhangs. Continue
the suspension rays to the road past full extension. Use that distance
only for drawing and leave no tread marks in flight.

## Prove it

Compare the low camera at five points along the stage, then watch the
same patch of road during a drop. Check the banked receiver, lifted
tyres, buggy suspension and the full gate.

- rally OUT 960x540 chase contact
- drive OUT 960x540 seward panels rally drop

## Review

The full gate passed. Times and speeds matched at all five stage
captures. At the start the changed pixels were confined to rows 292
through 462 of 540, counting luminance differences over three levels.
The drop showed zero loaded tyres at 1.16 to 1.27 metres clearance,
zero at 0.59 to 0.70 and all four at zero. Each projected shadow uses
a local plane, so a sharp break in the slope can still clip its edge.
