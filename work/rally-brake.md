title: Let a remote driver brake through a gravel hairpin
area: world
rank: 95
size: 2h
state: underway
needs: rally-couch
skills: rust lean
files: core/crates/guns-app/src/rally/flick_limits.rs core/crates/guns-world/src/roads.rs core/crates/guns-app/src/wheels/under.rs core/crates/guns-render/src/land/made.rs core/crates/guns-app/src/rally/mod.rs core/crates/guns-app/src/rally/hands.rs core/crates/guns-app/tests/rally.rs core/lean/Hairpin.lean
branch: native-rally-couch
---

## Why

Full steering and a held brake on the remote or phone can trade
all four service brakes for locked rears until the car turns sideways.

## Good looks like

Keep a deliberate flick of the tail. Holding the brake must still
slow the car. Let the rear wheels catch up before another flick.
Keep full handbrake control on the pad and keyboard.

## Prove it

Measure the braking turn both ways and drive out of the Hatcher
hairpin. Check both assisted controls, brake release, replay and
all five controls over the stage. Run the full gate.

## Review

At 18 m/s on level gravel the remote held both rears for 77 of
90 ticks. It now holds them for 17, with the service brake on for
all 90. Speed lost rose from 4.29 to 5.27 m/s in either direction.
The pad and keyboard can still hold the rear wheels indefinitely.

The inside tyre also found a steep bank near 835 m. Both the wheel
and the picture now follow a longer, gentler fill on gravel roads.
A trial limit of one radian per second was wrong for this hairpin.
At 6 m/s the rack and wheelbase allow 1.62 radians per second.
Capping the steering made the remote run wide on a later turn and
cost a reset. Keep direct steering. Check lateral speed, tilt, exit
speed and position as well as rotation. Remote and touch peaked at
1.40 and 1.37 radians per second and drove out without recovery.
All thirty standard runs finished without a reset and repeated
to the tick. In the five stage pictures the boards remain visible,
the road meets its shoulders and the button guide stays out of view.
