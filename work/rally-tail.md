title: Show brake pressure on the kart and finish the rally tail
area: world
rank: 94
size: 2h
state: underway
needs: rally-overrun
skills: graphics rust
files: core/crates/guns-tools/src/drive.rs core/crates/guns-models/src/living/driven/seven.rs core/crates/guns-render/src/shaders/life/body.wgsl core/crates/guns-models/src/living/driven.rs
branch: native-rally-road
---

## Why

A kart shares the rally lens shader but its lamps lie outside the
rally car's reflectors. Neither light comes on even under heavy
braking. Up close the exhaust ends in a flat disc and the recovery
strap looks like two loose strips.

## Good looks like

Keep the kart lights on the guard. The brake must light both of them.
Give the rally car separate reflector cups under the red lenses,
filter them at distance and keep reverse independent. Turn the fabric
back into the bumper and give the metal pipe a real bore. Hold the
body to its existing triangle budget.

## Prove it

Use the same camera at rest, driving, braking and on release. Sample
both sides of the rendered image. Check reverse separately and look
under the bumper. Run the model tests, chase replay and full gate.

- drive OUT 960x540 seward panels rally tail
- drive OUT 960x540 seward panels kart tail
- rally OUT 1152x648

## Review

The original kart stayed dark under 65 percent brake pressure.
At the same pressure both red samples now rose from 116 to 223 on an
eight-bit scale and returned to 116 on release. The rally pair rose
from 130–132 to 253 and returned to 131–134. White lamps lit only
in reverse. Checked both close angles, the start, gravel, hairpin,
hillside and finish from the stage replay.

The body including the cabin has 2,900 triangles. All 33 model tests
and the full gate passed. The images are offscreen software renders.
