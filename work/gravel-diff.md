title: Put rally power through the loaded tyre on gravel exits
area: world
rank: 95
size: 2h
state: underway
needs: stage-intake
skills: rust lean
files: core/crates/guns-flight/src/car/mod.rs core/crates/guns-flight/src/car/makes.rs core/crates/guns-flight/tests/car.rs core/lean/Traction.lean
branch: native-driving-cadence
---

## Why

The inside tyre spins as the throttle opens even with room on its
outside partner. The centre split cannot move torque across an axle.

## Good looks like

Spend existing drive on the slower tyre when the faster one runs
out of grip. Protect coasting, handbrake rotation and jumps.

## Prove it

Run identical gravel turns both ways with open and coupled axles.
Check force, work, speed and turn angle, and replay the Hatcher ghost.

## Review

A limited-slip clutch moves existing drive to the slower shaft only
when there is capacity after cornering. Lean proves the shaft power
bound in Traction.lean. Its generated Rust vectors match unchanged.
The Rust tests cover both directions, both sides, service pressure,
lever, grip, launch, unloading and landing.

For 1.5 seconds after a braked turn on gravel, integrate the positive
difference between inside and outside rim speeds across both axles.
Full power reduced this distance from 2.669 to 2.124 m left and 2.998
to 2.443 m right on the rally car. Exit speed rose 0.287 and 0.237 m/s
respectively, with 1.51 and 1.40 degrees less rotation. On the buggy,
the distances went from 3.432 to 2.116 m and 3.338 to 2.086 m.
The same open-axle comparison covers 65 and 85 percent power.

First pass drifted 3.47 m on the remote's banked restart. Blending
the coupling in over 4 to 8 m/s restored the original under-3 m test.
The worker passed 69 library, 42 car and 20 active rally tests plus
the full gate. The fresh Hatcher ghost survived through the 3056 m
finish, 2:46.2 on the clock. Old input tapes may diverge. The
unsigned tvOS Release build matched all 63 package files.
