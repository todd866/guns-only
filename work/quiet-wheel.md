title: Show both drivers the handbrake on the pad
area: world
rank: 95
size: 1h
state: underway
needs: rally-optics
skills: rust
files: core/crates/guns-app/src/hud.rs core/crates/guns-app/tests/road.rs core/crates/guns-tools/src/drive.rs
branch: native-driving-cadence
---

## Why

A second driver gets a written controls table even with a gamepad.

## Good looks like

Use the selected driver's actual bindings to choose the illustrated guide.

## Prove it

Exercise both seats with a labelled pad and a positional pad.

## Review

The split replay uses both Options buttons. At 960 by 540 the first
guide shows lettered buttons and the second places four dots above
the right stick. Both point from the parking brake symbol to the lower
button. Closing each guide returns to two unobscured vehicles. The
parked vehicle names and small action symbols remain.

The road test checks both layouts, zero guide text and resumption.
The worker passed workspace tests, lints and the demo. The first
card check lacked headings. The corrected card passed the quick gate
on the Mac and worker. Reproduce from core with the following command.

    ./gpu-env target/quick/guns drive ../target/quiet-guides 960x540 seward guides
