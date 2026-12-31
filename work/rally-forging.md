title: Show the moving wheel around a fixed brake and let the guards flex
area: world
rank: 94
size: 2h
state: underway
needs: rally-optics
skills: graphics rust
files: core/crates/guns-models/src/living/driven/seven.rs core/crates/guns-models/src/living/shape.rs core/crates/guns-render/src/shaders/life/body.wgsl core/crates/guns-render/src/life/mod.rs core/crates/guns-tools/src/drive.rs core/crates/guns-models/src/living/driven/north.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-render/src/shaders/life/pose.wgsl core/crates/guns-app/tests/road.rs
branch: native-rally-road
---

## Why

The rally wheel reads as flat strips against a brown disc. In the
chase view the four rubber guards stick out at the same angle on
the start line and in a fast gravel bend.

## Good looks like

Give the forging a dish, two returns and a bevel on each spoke.
Carry the light round the rim without a seam. The slots turn with
the rotor and the bridge follows only the steering and suspension.
The guard rails stay fixed as the rubber lifts with speed and spray.
Keep the controls, geometry limits and driving model intact.

## Prove it

Run the model and road tests, the full gate and the TV package check.
Check both front wheels close up in the tools below, the face in
motion, both other cars using the caliper and the whole car on stage.

- drive OUT 960x540 seward panels rally wheels
- drive OUT 800x450 seward panels coupe wheels
- drive OUT 800x450 seward panels tourer wheels
- drive OUT 1152x648 seward panels rally
- rally OUT 1152x648

## Review

The three close views showed a satin face between bright bevels,
a recessed centre and a red bridge that stays upright as the slots
and spokes turn. The same bridge cleared the coupe and tourer rims.
The guard tips showed below the sill at rest and lifted on the pass.
The replay reached the finish. The body uses 2,894 triangles and
each rally wheel and brake together use 686.

All 32 model tests and the full gate passed. With the paired jet
changes applied, 57 front, 49 road and 18 rally tests passed. Four
optional surveys were skipped. The native package is a separate check.
