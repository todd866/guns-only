title: Do nothing when nothing moves
area: speed
rank: 256
size: 2h
state: done
needs:
skills: rust
files: core/crates/guns-app/src/pace.rs core/crates/guns-app/src/screen.rs
---
## Why

Most of the time people are reading a still page on a laptop on their knees.

## Good looks like

A page that is not moving is drawn once and then not again until something changes. No effect on flying or on the first picture after a press.

## Prove it

Pictures drawn a minute while reading, before and after; response to a press within one frame.

## Reading on Metal

At 384 × 216 on an offscreen Apple M5 Metal layer, fly free, press Menu and
count successful presentations from Screen::show at simulated 60 Hz. The
previous screen drew on all 20 sampled idle ticks (3,600 per minute at that
rate). With the change, one more picture settled after Menu, then none of
3,600 consecutive idle ticks drew a picture. Down drew the new selection on
the same tick. Menu drew flight on the same tick and flight drew again on the
next. This counts pictures, not power consumption or elapsed wall time.

## Done

18 tests for screen, pacing and space passed. Offscreen Metal drew 20 of 20 idle ticks before and 0 of 3600 settled ticks after. Down and resume each drew immediately. Quick gate passed.
