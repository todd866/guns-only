title: Show the controls on the pad and the following car in the mirrors
area: world
rank: 95
size: 2h
state: underway
needs: rally-panels
skills: graphics rust
files: core/crates/guns-models/src/living/shape.rs core/crates/guns-models/src/living/driven/works.rs core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/shaders/life/body.wgsl core/crates/guns-tools/src/drive.rs core/crates/guns-app/src/hud.rs core/crates/guns-app/src/diagram.rs
branch: native-rally-couch
---

## Why

A table makes the driver translate button names into places on the pad.
The passenger mirror misses most of a car coming up alongside.

## Good looks like

Keep the stage start clear. Show a controller with dashboard symbols when
asked and return to the unobstructed road. Keep both adjacent lanes in
view from the driver's seat. Use the existing traffic list and skyline.
Let the driver see the shape of the rim, dash and instrument glass.

## Prove it

Run the rally and model tests. Replay the following with the guns tool.

- rally OUT 1152x648 cockpit controls
- rally OUT 1152x648 cockpit
- drive OUT 960x540 seward panels rally mirrors
- drive OUT 1152x648 seward panels rally night
- drive OUT 960x540 seward panels coupe passing

Check both mirrors empty, with traffic at two distances and clear again.
Check that the guide opens and closes without leaving text on the road.

## Review

The pad replay starts with the lights, opens the symbol guide with
Options and returns to the lights. Both that guide and the small L3
guide pass the cockpit check for zero text. The stage replay reached
the finish. At nine metres the adjacent car changed 16,608 channels
on the left and 13,757 on the right in the mirror crops. Both returned
to zero on departure. These are approximate traffic reflections.

The full gate and unsigned TV Release package check passed. No device
performance result is implied by the offscreen runs.
