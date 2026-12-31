# RC Odyssey in Free Drive

Open the road book with D-pad Up or Tab, select Events, choose Vegas RC and confirm. The event puts the host in the electric buggy. A second driver can keep their car. The first launch starts the clock for both seats. Cross the three gates in sequence. Leave the painted lane anywhere to explore.

The buggy is also in the normal vehicle cycle after Jade. Its save key is `odyssey`. RC runs in the shared simulation with ordinary traffic, weather, terrain and split-screen cameras. The browser game and its saves remain separate.

## World scale

The Pacific map compresses travel between landmarks from the Arctic shore to Baja, with Las Vegas inland. Keep the approach to each destination in driving metres so that corners, braking distances and passing room feel consistent. On the Pacific map, turn north at the Las Vegas junction and follow the driveway 160 metres to the RC start. The final gate is another 110 metres up the course. The Alaska map retains the closed airstrip course.

The timer and runway shader share the anchor and gates in `core/crates/guns-world/src/base.rs`. Landmark placements and collision footprints live in `core/crates/guns-app/src/wheels/odyssey.rs`.

## Art

Regenerate the four packed meshes from the existing buggy asset with
`blender -b --factory-startup --python-exit-code 1 -P tools/art/rc_odyssey.py`.
The body and wheel each have a full mesh and a simplified mesh. The engine handles steering, wheel travel, rotation and paint per vehicle. No web runtime or additional asset download is required.
