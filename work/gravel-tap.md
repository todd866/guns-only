title: Keep a short handbrake press through the next rally turn
area: world
rank: 98
size: 1h
state: underway
needs: woods-clock
skills: rust
files: core/crates/guns-app/src/rally/hands.rs
branch: integration/rally-device
---

## Why

A driver can press and release the lever between two pictures. The pad
remembers the press but the rally car only looked at the held button.

## Good looks like

On a deliberate turn, carry a tap for eight physics ticks. Leave a longer
pull in the driver's hands. Let go on the catch, a lift of the steering,
braking, a pause or a change of hands. Record what reached the tyres.

## Prove it

Send a press that ends between pictures through both pad buttons. Compare
the slide left and right against coasting and a longer pull. Check that the
car settles and no press returns after the driver catches it.
