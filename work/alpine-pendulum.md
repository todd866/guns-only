title: Let the pilot shift weight and swing under the speed wing
area: world
rank: 106
size: 3h
state: done
needs: alpine-touch
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/wing.rs core/crates/guns-app/src/wheels/winter/wing/ core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/pendulum.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-tools/src/drive.rs tools/qa/alpine-descent.mjs docs/game/alyeska.md
---
## Why

The canopy deforms as the wind changes, yet the skis stay parallel in a bank. A toggle pull and release should travel through the harness, knees and bindings.

## Good looks like

The legs lag a change of bank, respond independently to gusts and settle back in trim. The pilot reaches for the snow in time to land and can still set a single ski down on the cable. Keep the actual flight path, hoop test and forecast in agreement.

## Prove it

Trace the loaded bindings in opposite turns and under a gust. Look from the helmet, behind and in two panes. Fly the complete Skyline event, land and ride back. Compare the approach, timings and builds.

## Done

Runtime d7296c5e, replay 243d544b. In 28 matched storm frames the hand leads the bank, the inside tip rises and the boots swing wide. Three two-pad pictures show opposite banks and the other pilot passing through the second view. The paired trace measured 15 to 18 cm of ski lead. Both riders still led the previous turn 22 ticks after reversing. Binding, joint length, steel clearance, tip visibility, gust, release, independent feedback and cable checks passed.

All 237 resort, 20 snow physics, nine mountain renderer and eight snow audio tests passed. Reviewed the 59 resort pictures. Eight airborne wing shots changed, including the approach and flare. All seven demo pictures matched. Web, Mac release, package, signature, quick gate and workspace lint passed. The full gate still has both dogfight failures recorded on alpine-chugach.

Silent browser runs covered a storm practice, Skyline, a free-flight flare, both chair returns and resizing. Skyline logged 8 of 9 gates, 130 m on the tow, two flights, no falls and 9 m from centre for 1620 points and 32 credits. The salute did not pay again. Free flight went 40.3 m long. Checked phone and laptop pictures in both appearances. Two timed hardware samples averaged 60 fps, with longer gaps during resizing.
