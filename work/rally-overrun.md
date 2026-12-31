title: Let the driven wheels slow the car progressively on lift
area: world
rank: 96
size: 2h
state: underway
needs: rally-contact
skills: rust lean
files: core/crates/guns-flight/src/car/mod.rs core/crates/guns-flight/tests/coast_grip.rs core/lean/Traction.lean core/crates/guns-flight/src/car/traction_vectors.rs
branch: native-rally-road
---

## Why

Every tyre received a quarter of the engine drag. Even the free front
axle of a rear-drive car slowed the engine. Lifting midway through a
bend gave the rally car an abrupt pitch input in the final part of the
pedal travel.

## Good looks like

Use the driven axle split in both torque directions. Let the car turn
in progressively as the driver lifts. Free the tyres to catch a slide
on snow and retain steering under heavy braking. Keep service pressure
immediate, even when the driver brushes the brake during a lift.

## Prove it

Measure both turn directions on gravel and pavement from 19 m/s.
Check coasting force at both axles in forward and reverse. Test the
snow slide, the wet and dry stops, the stage and its replay. Check the
Lean proof and compare its generated tests with the committed vectors.

## Review

Before the change, half the engine drag reached the front axle in all
six cars. The rally car now sends 44 percent there in both directions,
the coupe, pickup and kart zero. On the 19 m/s gravel and paved turns
the peak change in longitudinal tyre force divided by mass fell from
1.275–1.280 to 0.541–0.546 m/s² per tick. A first attempt overloaded
the pickup's rear tyres on snow. Easing drag as they slide restored
the catch. The 90 km/h rally stops were 33.43 m dry and 36.74 m wet.

All 60 car and coast tests passed. The stage and ghost agreed on every
split and the end state after 165.15 s, with 290 ticks of pedal overlap
and no resets. The generated cases and full gate passed. These are
simulation results. The clutch release curve is a handling choice.
