title: Keep the tread turning over the rough side of a crest
area: world
rank: 96
size: 2h
state: underway
needs: rally-brake
skills: rust lean
files: core/crates/guns-flight/src/car/mod.rs core/crates/guns-flight/tests/car.rs core/lean/Tread.lean core/crates/guns-flight/src/car/tread_vectors.rs
branch: native-rally-couch
---

## Why

A front tyre lost 27 m/s of tread speed in one tick when a shallow
rut caught the car after a jump. Slamming on the brake at the same
instant lost even more. Both changes were too fast for the grip
available on loose ground.

## Good looks like

Keep spin through the rebound. Spend drive torque once. Releasing
the throttle or braking should bring the tread back to road speed
over time. Keep manual handbrake lock and pitch control in flight.

## Prove it

Check the spin bounds against the generated examples. Drive both
ways, leave gravel for paving, and run the rally car and buggy over
three road textures with power, lift and brake. Repeat the stage on
all controls, check the hairpin and run the full gate.

## Review

A first attempt sent ordinary wheelspin through the jump recovery
path. The remote then moved sideways at 2.63 m/s through the pass
hairpin, above the existing 2.5 limit. Keeping the drive and ground
impulses separate brought that back to 1.63. Touch measured 1.26.

On the roughest landing the largest change in tread speed over one
tick fell from 27.00 to 3.52 m/s on power and from 27.94 to 3.72
when braking on the rebound. The buggy on power went from 11.65
to 3.44. Ten landings and the forward and reverse releases passed.
All thirty stage runs finished without a reset. The five replay
marks kept their speeds and times. Dust trails stayed close to the
tyres on the straight and the arrows remained visible in both bends.

The first full run caught sluggish rear wheelspin in the coupe on
entry to gravel. Giving the rolling tread slightly less effective
inertia than the airborne driveline restored the brake tap and
launch tests without changing the peak landing figures.
