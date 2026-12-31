title: Press the rally doors and carry the race colours over the wings
area: world
rank: 95
size: 2h
state: underway
needs: rally-compaction
skills: graphics rust
files: core/crates/guns-models/src/living/driven/seven.rs core/crates/guns-render/src/shaders/life/body.wgsl core/crates/guns-tools/src/drive.rs
branch: native-rally-road
---

## Why

Flat sheets carry the number and bands above the doors. They float
off the body at a shallow angle and stop at the wing seams. The bonnet
still has the shadow of the lamps now mounted in the grille.

## Good looks like

Shape the door between the wheel openings. Fit a pull above the
pocket. Follow the metal with the paint and keep the number legible
from both sides. Hold the body and cabin to 2,900 triangles.

## Prove it

Check the surface normals and panel joins. Read the ink and backing
from the rendered doors. Inspect both ends and the side in sun and
at night, then check the moving car on the stage and run the gate.

- drive OUT 960x540 seward panels rally doors
- drive OUT 960x540 seward panels rally
- drive OUT 960x540 seward panels rally night
- rally OUT 960x540 chase contact

## Review

The first sweep left a sliver of red ahead of the front wheel and
a highlight jumped at the wing seam. The final sweep turns over
the rear arch and ends inside the front opening. Both number boards
face the viewer. In the green channel the ink and backing read 18 and
119 on the left, 31 and 202 on the right. The number remained visible
under the road film at the finish.

Checked both door close-ups, six views each in sun and darkness, and
five stage pictures. The renders use software. All 34 model tests
passed at 2,900 triangles including the cabin. The full gate and
unsigned television package check passed.
