title: Balance the rally car on both pedals in free drive
area: world
rank: 94
size: 1h
state: underway
needs: rally-pressure
skills: rust lean
files: core/crates/guns-app/src/wheels/hands.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/src/rally/hands.rs core/crates/guns-app/tests/road.rs core/lean/Pedals.lean core/crates/guns-app/src/wheels/pedal_vectors.rs
branch: native-rally-road
---

## Why

On a timed stage a driver can keep the engine pulling and use the
brake to turn. On the same road in free drive equal triggers coasted.

## Good looks like

Give both drivers the stage pedal response. Let hard braking cut
power. Keep the delay before reverse and one lever for towing and
the helm. Clear brake pressure requests when the driver leaves.

## Prove it

Drive two rally cars on different pedals. Check the exact cubic
ramps against the generated examples. Replay a stage, change inputs,
try reverse and run the full gate.

## Review

The two-driver road test measured 60% drive on both cars at 8.6 m/s,
with 40% and 60% service pressure respectively. Under full brake the
first car cut power and slowed to 6.90 m/s while the other accelerated
to 9.53 m/s. These are simulation measurements. The exact pedal proofs
passed and all eleven generated examples matched. All 36 selected input
tests passed including the tape round trip and reverse delay. The full
gate and unsigned television package passed with 63 matching files.
