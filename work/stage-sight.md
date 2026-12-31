title: Let the driver look through bends on the rally stage
area: world
rank: 95
size: 2h
state: underway
needs: pass-willow
skills: rust lean
files: core/crates/guns-app/src/hud.rs core/crates/guns-app/src/rally/mod.rs core/crates/guns-app/src/rally/hands.rs core/crates/guns-app/src/rally/flick_limits.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/src/wheels/view.rs core/crates/guns-app/tests/rally.rs core/lean/Hairpin.lean
branch: native-driving-cadence
---

## Why

The rally controls read a glance but never pass it to the camera.
The driver's view stays locked on the bonnet in a switchback.

## Good looks like

Let pad and keyboard drivers look around from the seat and behind
the car. When hands are free, glance a little into the approaching
bend. Keep steering, the ghost and other cameras independent.

## Prove it

Check left and right bends, manual takeover, returning to centre,
a recovery, a camera change and replay consistency. Check the pad
and keys, validate the Lean vectors and inspect both rally cameras.

## Review

Rally now routes the driver's own right stick or I J K L through
the existing seat and chase filters. The illustrated pad guide
points an eye at the right stick. Inspected road, guide, release
and resume. No added text on the road. This does not use a webcam.

With the pad guest on Hatcher Pass, 663 frames had the centreline
18 m ahead between 10 and 55 degrees from the nose at over 8 m/s.
Mean absolute horizontal error fell from 17.30 degrees at the nose
to 6.16 degrees through the seat camera. Peak automatic yaw was
11.98 left and 12.00 right. The upper bound and manual release
match Hairpin.lean. The chase boom was allowed to settle on the
starting grade before testing that the view returned to centre.

All 22 active rally tests passed. Inspected both software replays
at five marks. Times and speeds matched, and no chase RGB channel
changed by more than eight levels from 9c61089e1. The worker full
gate and unsigned tvOS Release package check passed with 63 matching
files. No device motion or comfort test.
