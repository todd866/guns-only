title: Feather the rear tyres into a gravel hairpin
area: world
rank: 97
size: 2h
state: underway
needs: rally-rebound
skills: rust lean
files: core/crates/guns-flight/src/car/mod.rs core/crates/guns-flight/tests/car.rs core/lean/Tread.lean core/crates/guns-flight/src/car/tread_vectors.rs
branch: native-rally-couch
---

## Why

A tap stopped both rear rims from almost 20 m/s in a single tick.
Tread inertia already mattered in the air and on release. Give it
the same weight when the driver first pulls the lever.

## Good looks like

A tap tightens the line a little. A longer pull can break the rear
away. Both tyres can still lock, then pick up speed on release.
Preserve grip when parked and let each tyre respond to its own load.

## Prove it

Bound the brake impulse and the tread response to contact in Lean.
Compare the generated cases with Rust. Measure each direction of
travel, both turns and several pull lengths. Drive the pass with all
five controls, check the hairpin and run the full gate.

## Review

The previous rear rim stopped from 19.81 m/s in one tick. At close
to 20 m/s on gravel, both directions now take 12 ticks. The first
forward tick slows the tread from 19.82 to 18.08 m/s. Surface and
load affect the result. A single tap rolls free again within 0.15 s.

In a right bend entered at 17 m/s the nose turned 16.1 degrees
coasting, 17.4 after three ticks on the lever, 20.7 after twelve
and 22.9 after thirty. The left bend followed the same order.
After 1.6 s on the throttle all eight exits were within one degree
of the direction of travel.

The pad recovered both rear tyres eight frames after release.
The remote and touch locked for 18 and 17 ticks respectively in
the pass hairpin. All thirty stage runs repeated without a reset.
The five ordinary replay pictures matched the preceding build
byte for byte. The deliberate lever pulls are separate tests.
Both Lean bounds, eleven generated cases and the full gate passed.
