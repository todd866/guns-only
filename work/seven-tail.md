title: Close the boot lid and make the rally coupe's rear lights legible
area: world
rank: 74
size: 2h
state: underway
needs: works-cockpit
skills: rust, graphics
files: core/crates/guns-render/src/shaders/life/body.wgsl core/crates/guns-models/src/living/ core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/tests/road.rs core/crates/guns-tools/src/drive.rs
branch: native-seven-tail
---
## Why

In the chase camera the boot lid ends above the rear panel. The lamps
are flat rectangles and the reversing switch has no visible effect outside.

## Good looks like

Carry the racing stripe over the fold. Catch sky across the moulded lenses.
Keep brake pressure, night running lights and the reverse switch independent.
The second player can see the first player's reversing lamps.

## Prove it

Compare seward panels rally with the old stern and gate views. Use seward
lamps night to accelerate, brake and back up with the camera held behind the
car. Run the road, model and renderer tests.

## Review

From directly behind the car the cage was visible through the missing fold.
The stripes now run all the way down to the lip. In a rear quarter view the
reflections bend over the top of the lenses. The first stop image was nearly
white, so the revised lenses limit the brightest red emission. The amber
sections are passive. Reverse lights show the gear without casting a beam.
