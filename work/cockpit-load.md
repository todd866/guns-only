title: Keep the driver's eyes steady on corrugated gravel
area: world
rank: 99
size: 1h
state: underway
needs: rally-boom
skills: rust graphics
files: core/crates/guns-app/src/wheels/view.rs
branch: integration/rally-device
---
## Why
Filtering acceleration into a position offset amplified corrugations in the driving seat.
## Good looks like
The harness absorbs high frequency bumps while sustained braking and cornering remain perceptible. The view stays inside the cage after a hit.
## Prove it
Drive a 6 Hz, 16 mm sinusoid at 30, 50, 60 and 120 Hz. Hold combined lateral and braking loads, hit a step in velocity and measure recovery.
