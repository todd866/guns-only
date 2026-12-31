title: Balance the rally car on both pedals
area: world
rank: 96
size: 2h
state: underway
needs: rally-lever
skills: rust lean
files: core/crates/guns-flight/src/car/mod.rs core/crates/guns-app/src/rally/hands.rs core/crates/guns-flight/tests/car.rs core/crates/guns-app/src/wheels/hands.rs core/crates/guns-flight/tests/tow.rs core/lean/Tread.lean core/crates/guns-flight/src/car/tread_vectors.rs core/crates/guns-app/tests/rally.rs
branch: native-rally-road
---

## Why

Subtracting the two triggers makes equal pressure read as coasting.
That loses the driver's chance to put weight on the front tyres while
keeping the rear axle under power through a gravel turn.

## Good looks like

Keep service pressure and engine demand independent in a bend. At a
hard stop the brakes win. Keep reverse deliberate. Preserve one-trigger
driving and keep old tapes with an empty third lever on the shared
pedal. The ghost must reproduce both pedals and every split.

## Prove it

Run the flight car tests and the app rally, front and hand tests.
Run lean --run lean/Tread.lean from core and compare the generated
vectors. Check the front and rear force signs, both directions of a
gravel bend and a standing start after braking with both triggers.
Run the full gate and check the unsigned TV package.

## Review

With 48 percent throttle the gravel car turned about 15 degrees in
0.55 s. Adding 24 percent brake gave about 17 degrees and increased
front load in both directions. On level pavement at 48 percent power
and 40 percent brake, both fronts braked and both rears drove.
Both triggers fully down stopped the car from 22.56 m/s in 28.31 m.
It held still and took off again without shifting into reverse.

On the pass the driver kept power and service pressure together
for 295 ticks. The run took 165.22 s with no recovery. The saved
ghost repeated all splits and the final car state exactly. Lean
reproduced the Rust cases. The full gate and unsigned TV package
check passed. No device performance run.
