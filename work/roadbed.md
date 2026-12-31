title: Join the Seward Highway and let the driver feel the shoulder
area: world
rank: 74
size: 3h
state: underway
needs: treeline
skills: rust, graphics
files: core/crates/guns-life/src/trips.rs core/crates/guns-world/src/roads.rs core/crates/guns-app/src/wheels/ core/crates/guns-app/tests/road.rs core/crates/guns-flight/src/car/mod.rs core/crates/guns-render/src/land/made.rs core/crates/guns-render/src/shaders/land/made.wgsl
branch: native-roadbed
---
## Why

At South Bay a wedge of grass crossed the carriageway. Two sections of
the same highway ended at different angles. The car started astride a
divider and the paint inferred a third lane from the paved shoulder.

## Good looks like

On a gentle bend, adjoining sections of equal width share the cut used
by the wheels and the drawing. The driver starts and recovers in the
right lane. The shoulder grooves load the springs without a sudden loss
of grip, with feedback at the hands of the player whose tyres cross.

## Prove it

Sample the packed triangles across twelve metres of road at South Bay.
Check the right lane against the map, a loaded tyre against a stationary
one and a smooth lane against a grooved shoulder. Drive to Beluga Point.
Compare the highway from the side and from the driver's seat in Seward.

## Review

The South Bay test caught 45 uncovered positions before the change and
none afterward in 19,521 samples. In the side view the triangular strip
of earth under the sill disappeared. From behind, the dashed divider
now lies to the left of the car and the grooves are visible beyond the
white edge stripe. The shoulder test checks contact, spring travel and
feedback output. Hardware vibration still needs a controller check.
