title: Give the Turnagain Tourer a long roof and its own cabin
area: world
rank: 74
size: 4h
state: underway
needs:
skills: rust, graphics
files: core/crates/guns-life/src/picture.rs core/crates/guns-models/src/living/ core/crates/guns-render/src/life/ core/crates/guns-render/src/shaders/life/body.wgsl core/crates/guns-tools/src/drive.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/tests/road.rs
branch: native-longroof
---
## Why

The Tourer used a sealed shell outside and borrowed the rally interior
when the driver switched cameras. Its wheels lacked visible suspension load.

## Good looks like

The same two rows, roof rails and rear shelf appear through the glass
and from the seat. The arches follow the two axles. The red stop lights
and white reversing lights respond independently on the tailgate.

## Prove it

Run the model tests and the road tests. Capture seward panels tourer
and seward lamps tourer night. Compare the driver's view, both ends,
the side, the brake pedal and reverse.

## Review

The TV branch already includes the coachlight prerequisite in 91c3e529.

Share the Northline tyre and barrel under a split-spoke wheel. Use
the existing instrument cluster with the Tourer's steering position.
Wheel deflection reads the existing spring loads. Handling is unchanged.

The first curved nose left a sharp change of light along the bonnet.
Match the wing and bonnet stations to the glazing and front panel.
Carry their shared normals around the corner. The sun now crosses
the front wing as one highlight. Check the two recessed projectors
and the tapered rear lights at the same camera positions.

The high brake strip previously lit up with the night running lights.
Keep the centre position strip steady and the high strip dark until
braking. The lower reflectors are passive. Compare idle, stop and back.
