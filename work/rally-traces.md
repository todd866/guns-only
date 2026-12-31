title: Follow the four tyres through a gravel slide
area: world
rank: 95
size: 2h
state: underway
needs: rally-pressure
skills: graphics rust
files: core/crates/guns-app/src/wheels/trail.rs core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/shaders/life/shade.wgsl core/crates/guns-tools/src/drive.rs core/crates/guns-app/src/wheels/mod.rs
branch: native-rally-road
---

## Why

The stage shows where traffic has passed but a car can slide across
the bend without leaving its own tracks. On pavement, rigid black
rectangles cover the road texture and can separate at speed.

## Good looks like

Connect loaded tread samples on the bank. Leave a faint compacted
line on loose ground and a stronger cut when a tyre scrubs. Let
pavement show through the rubber. Break the path when a wheel lifts,
the surface changes or the car resets. Fade old marks within a fixed
budget. Keep room for both players and for the shadows of the cars.

## Prove it

Repeat a short handbrake pull on the stage. Compare exactly the same
camera and pose with the marks alone removed. Inspect the normal
chase replay with dust and instruments. Run the trail tests and gate.

- rally OUT 960x540 chase tracks
- rally OUT 1152x648

## Review

The rolling line is faint. Behind the short handbrake pull the two
darker cuts cross the worn lanes and the loose stones remain visible.
At 960 by 540, with dust removed from both pictures, 42,201 colour
channels darkened by more than five levels on approach, 65,508 in
the slide and 24,646 at the apex. The regular chase replay reached
the finish with dust and instruments.

Each player keeps up to 420 pieces. They fade with age and before
eviction. They change the appearance of the surface only. All six
trail checks, the full gate and the unsigned television package check
passed. The pictures use the software renderer.
