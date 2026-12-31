title: Bring the gravel stage and quiet driving controls to the television
area: world
rank: 95
size: 4h
state: underway
needs: rally-stage
skills: graphics rust lean
files: core/crates/guns-models/src/living/driven.rs core/crates/guns-app/src/app.rs core/crates/guns-app/src/course/page.rs core/crates/guns-app/src/diagram.rs core/crates/guns-app/src/hud.rs core/crates/guns-app/src/rally/boards.rs core/crates/guns-app/src/rally/guest.rs core/crates/guns-app/src/rally/hands.rs core/crates/guns-app/src/rally/mod.rs core/crates/guns-app/src/rally/page.rs core/crates/guns-app/src/rally/racer.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/src/wheels/page.rs core/crates/guns-app/src/wheels/under.rs core/crates/guns-app/tests/rally.rs core/crates/guns-flight/src/car/makes.rs core/crates/guns-flight/src/car/mod.rs core/crates/guns-flight/src/car/traction_vectors.rs core/crates/guns-flight/src/car/tread_vectors.rs core/crates/guns-flight/tests/car.rs core/crates/guns-flight/tests/coast_grip.rs core/crates/guns-life/src/picture.rs core/crates/guns-models/src/living/mod.rs core/crates/guns-models/src/living/props.rs core/crates/guns-render/src/land/mod.rs core/crates/guns-render/src/shaders/land/made.wgsl core/crates/guns-render/src/shaders/land/north.wgsl core/crates/guns-world/src/bevel.rs core/crates/guns-world/src/gravel.rs core/crates/guns-world/src/gravel_limits.rs core/crates/guns-world/src/lib.rs core/crates/guns-world/src/noise.rs core/crates/guns-world/src/shoulder.rs core/crates/guns-world/src/water.rs core/crates/guns-world/src/water_limits.rs core/lean/Gravel.lean core/lean/Shoulder.lean core/lean/Traction.lean core/lean/Tread.lean core/lean/Water.lean
branch: native-rally-couch
---

## Why

The television version still covered the road with button instructions.
Its suspension, steering and gravel contacts had fallen behind the stage.

## Good looks like

Light the start. Mark the hairpins with boards. Show the next turns
with arrows. Leave the handbrake in the guide, available from pause
or a press of the left stick. Keep the open map and both seats clear.

Both cars sample the same surface. Let a wheel that hangs over a rut
recover its speed on landing. Keep the shoulder loose and the tyre
lines packed. Let the rain gather where the tyres lose grip.

## Prove it

Repeat the whole stage with all five kinds of controls and three
skill levels. Check the guide at launch, in motion and on request.
Test the shared cars, the road edges, the driver on the second pad,
the race and the tow. Check the generated tyre and ground examples.
Compare the stage pictures from the same marks and run the full gate.

## Review

In the 960 by 540 software replay the bottom banner and both corner
guides are gone at the first turn. Two clear tyre lines run through
each lane. The yellow boards point into the left hairpin and back
right on the hillside. The cloth at both gates now has closed elbows.
The snow shows broken patches of rock across the valley. The seven
flight pictures were unchanged. These images cannot measure TV speed.

All thirty scripted stage runs finished without a reset. The full
suite caught a test that assumed the water jet was the last model.
The chevron now follows it. The test checks the index of all 160
models and the end of the list.
