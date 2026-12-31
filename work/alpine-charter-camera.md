title: Keep the helicopter above the instruments on the way to the pad
area: people
rank: 93
size: 1h
state: done
needs: alpine-charter-guests
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/tests.rs
---
## Why

In a filmed run with all three tips the helicopter drops behind the instruments for two seconds while the camera climbs above the pad. The landing still looks right in a single frame.

## Good looks like

Follow the aircraft as the camera swings overhead. Keep the direction of the controls, the measured landing and both guests in view.

## Prove it

Check the skids and rotor through the transition in landscape, split screen and portrait. Replay the charter with the offers and follow it onto the snow.

## Done

The original camera lost the aircraft during the swing above the pad. A new projection test reproduced that loss and passed on f8dd23685 at each tick of the approach for all runs, three screen shapes and both aircraft activities. Examined the recorded flight, including the full turn over the pad, a landing 0.6 metres off centre and the free run. The replay, separate desktop run and portrait viewport all went from 120 to 415. Recovered a 12 metre miss and checked a hard landing and passenger ride. All 919 library tests including 336 winter tests, the six snow tests and park entry passed. Seven picture pairs matched. Both releases matched 63 files. The Mac signature verified. Two earlier air combat failures remain in the full gate.
