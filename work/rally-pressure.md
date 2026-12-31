title: Let a driver brush the brake on a gravel shoulder without a kick
area: world
rank: 96
size: 2h
state: underway
needs: rally-grain
skills: rust lean
files: core/crates/guns-flight/src/car/mod.rs core/crates/guns-flight/tests/coast_grip.rs core/lean/Tread.lean core/crates/guns-flight/src/car/tread_vectors.rs
branch: native-rally-road
---

## Why

With two tyres on loose gravel and two on firm road, the slightest
pressure on the left pedal restores all the drive trimmed on the
verge. Deeper in the bend a spinning wheel can enter the landing
routine without leaving the road. Lifting the left foot can also
give the rim back torque still being taken by the brake.

## Good looks like

Ease out the drive correction with brake pressure. Count the pressure
as it releases. Let a powered wheel pass through rolling speed on
its way from wheelspin to braking without a second push.

## Prove it

Turn both ways with one side on gravel and sample each percentage
point of brake pressure from the same moving car. Compare a released
pedal with a barely touched one while the pressure falls. Follow a
spinning tyre through rolling speed in both directions. Check the
proofs, generated examples, car tests, stage replay and full gate.

## Review

At 15 m/s on entry, a trace of brake on the left bend changed pull
from 5,925 N to 7,338 N. With the split correction fading out by
half pressure, both readings are 5,925 N. The first pass still added
1,091 N near full braking as a spinning wheel entered landing recovery.
With a signed tread speed through the crossover, all 100 increases
of pressure reduced pull in each direction. The largest step was
137 N. The forward and reverse tests reached braking slip without
a false landing. Equal residual pressure produced equal rim speeds.

The proof and generated examples agreed. The stage and ghost matched
with 290 ticks of overlapping pedals, no resets and a time of 165.16 s.
The full gate and unsigned television package check passed. These
figures are simulation measurements.
