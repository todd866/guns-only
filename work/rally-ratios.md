title: Drive the rally wheels and instruments from the same five gears
area: world
rank: 98
size: 2h
state: underway
needs: rally-outcrops
skills: rust
files: core/crates/guns-flight/src/car/mod.rs core/crates/guns-flight/src/car/gearbox.rs core/crates/guns-app/src/wheels/motor.rs core/crates/guns-flight/src/car/gear_vectors.rs core/lean/Gearbox.lean core/crates/guns-tools/src/drive.rs
branch: native-rally-road
---

## Why

The car shows fourth gear through a 27 mph hairpin. Its dashboard
changes gear with each picture while the axles pull as though the
car has just one ratio.

## Good looks like

Choose the ratio at the fixed driving tick. Carry torque through
each change, keep the car in gear across a jump or a handbrake turn
and keep steering scrub from revving the engine. Leave other
vehicles alone.

## Prove it

Check the shift boundaries and the shape of the power cut with
lean --run core/lean/Gearbox.lean and compare with gear_vectors.rs.
Drive through all five gears and back on a flat road. Compare
force at the tyres during the first change and read the gear at
30, 60 and 120 pictures per second. Check the hairpin in
rally OUT 1152x648 cockpit and run the full gate.

## Review

First change on the flat took tyre force from 10,438 N to 8,698 N
and back to 10,565 N in twelve ticks. The three instrument rates
agreed on the way up to fifth and back to first. The cockpit run
showed second at 12.3 m/s and 5,073 rpm through the 810 m hairpin.
It finished in 2:45.4. The earlier software run showed fourth
at the same bend and finished in 2:45.2.

Lean produced the checked vectors exactly. The full gate and
unsigned television package check passed. No device timing taken.
