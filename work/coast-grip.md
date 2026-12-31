title: Brake into a wet bend on the coast highway
area: world
rank: 72
size: 3h
state: underway
needs: coachwork
skills: rust, graphics
files: core/crates/guns-app/src/rally/ core/crates/guns-models/src/living/ core/crates/guns-app/src/app.rs core/crates/guns-flight/src/car/ core/crates/guns-flight/tests/coast_grip.rs core/crates/guns-app/src/wheels/ core/crates/guns-app/tests/road.rs core/crates/guns-render/src/ core/crates/guns-tools/src/drive.rs
branch: native-coast-grip
---
## Why

Full braking used the spinning tyre limit at every corner. Steering
faded as the nose loaded up and the road looked dry through a squall.

## Good looks like

Each tyre responds to its own load and builds lateral force as it
rolls. Brake pressure rises over 65 ms. Braking and cornering share
the same traction limit. A short brake tap closes the throttle.
The handbrake can still swing the rear around on gravel.

The same weather drives pavement sheen, tyre spray and available grip.
Both local views share that weather. The road reflects an approximation
of the sky, with a rougher reflection in the wheel tracks. Nearby grass,
soil and gravel use the fine ground detail from the shared world branch.

The pickup carries a braced bed guard, a high stop strip and a step
bumper. Stop lamps follow service pressure independently in each car.

Body shadows follow a rounded footprint, with soft edges under the cab
and contact darkening under the chassis even in cloud.

The scripted rally driver predicts the same speed-dependent wheel travel
as the driver on keys, including the quicker release to centre.

Remote pace control feeds in power from a standstill, backs off boost in
a tightening bend and leaves the handbrake to the driver. The intermediate
remote drive previously kept spinning out at the 842 m restart. Run the
rally tests for all five control schemes and three levels of experience.

## Prove it

Run the car and coast_grip tests in guns-flight, the guns-app road tests,
and the workspace gate. Compare dry and squall shots with the drive
picture tool using seward grip. Brake from 25 m/s on flat ground, with
and without steering. Compare all six vehicles on both surfaces. The
numbers describe game behaviour, not measured performance of a real car.
