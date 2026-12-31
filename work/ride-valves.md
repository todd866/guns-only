title: Keep the rally car and buggy planted over ruts and jumps
area: world
rank: 95
size: 3h
state: underway
needs: fuel-driveways
skills: rust
files: core/crates/guns-flight/src/car/makes.rs core/crates/guns-flight/src/car/mod.rs core/crates/guns-flight/src/car/tread_vectors.rs core/crates/guns-flight/tests/car.rs core/lean/Tread.lean
branch: native-driving-cadence
---

## Why

A soft setting for the rough track spends too much suspension travel
when the driver carries speed over a crest.

## Good looks like

Let the wheels follow a short ridge. Keep the body off the ground on
a drop. Each corner responds to its own travel and returns to normal
even on a bank. Keep low speed steering, braking and pitch control.

## Prove it

Regenerate the tread vectors. Run the flight car and library tests,
the rally replay with a ghost, and the full worker gate. Check both
sides of the car at three speeds and three drop heights.

## Review

Each corner retains up to 280 mm of gap and bleeds off 4 mm per
contact substep. The valve is fully open to its usual setting after
70 contact substeps at most. Lean checks the bound, recovery and
25 mm ripple threshold. The generated examples match Rust. A shaft
speed sweep checks sign, monotonicity, slow motion and closed ports.

Measured at 120 Hz, across one right track ridge at 12, 20 and 28 m/s,
the rally car had 26 unloaded wheel samples against 31 before. The
buggy had 34 against 45. The mirrored runs agreed. The tallies count
each wheel below 1 N separately. Over the 0.8 m flat drop the rally
car rebounded at 0.87 m/s against 1.30, with the floor clearance
estimate up from 56 to 120 mm. Buggy rebound rose slightly from
0.87 to 0.89 m/s with peak load unchanged at 3.88 times weight.

The Hatcher Pass replay recorded a fresh ghost and retained it to
the finish. Inspected all five captures from the start to 3056 m,
including the gravel bend and the two switchbacks. Changed physics
can invalidate older input tapes at their first divergent split.
The car and flight library suites passed 41 and 68 tests respectively.

The worker passed the full gate. The unsigned tvOS Release build
matched all 63 package files. No device installation or FPS claim.
