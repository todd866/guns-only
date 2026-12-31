title: Put the forest coupe's live gearbox and instruments in the car
area: world
rank: 74
size: 3h
state: underway
needs: roadbed
skills: rust, graphics
files: core/crates/guns-render/src/ core/crates/guns-models/src/living/driven/seven.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/src/wheels/motor.rs core/crates/guns-app/tests/road.rs core/crates/guns-life/src/picture.rs core/crates/guns-models/src/living/ core/crates/guns-tools/src/drive.rs
branch: native-works-cockpit
---
## Why

The driver sees an almost empty dashboard. Gauge faces run under the
dashboard lip and the wheel obscures part of the instrument cluster.

## Good looks like

The driver can see the current gear, engine speed and road speed, tell
where the steering wheel points and look into a bend. Keep the instruments
in the car, without a new layer of text over the road. Keep them out of
a second player's view and off parked cars.

## Prove it

Run the instrument and road tests and check the model budgets. Compare
seward cockpit and seward cockpit night, accelerating and turning with
head look. Check the normal outside view in seward panels rally.

## Review

The first daytime view clipped the outer dial marks. The revised rim
leaves the numbered scales visible straight ahead. A spoke crosses the
tachometer in a turn. The mirror catches the local skyline, not traffic.

At night the road was completely black. A pair of dipped beams now follows
the car in each pane. Once the sun is down its shadow no longer cuts across
the beams. The lane line remains visible during a turn and the tail lamps
are lit in chase view. This is direct local lighting without a shadow map
or headlight beams from other cars.
