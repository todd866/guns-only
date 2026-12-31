title: Show the mitten closing over the board through a full Indy
area: people
rank: 110
size: 3h
state: done
needs: alpine-jacket
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/athlete/glove.rs core/crates/guns-app/src/wheels/winter/athlete/tailor/mitten.rs core/crates/guns-app/src/wheels/winter/athlete/helmet.rs core/crates/guns-app/src/wheels/winter/athlete/helmet/sight/ core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-render/src/shaders/alpine.wgsl tools/qa/alpine-grabs.mjs docs/game/alyeska-art.md
---
## Why

In park at d1b0052b the dark glove, trousers and board edge merge against each other. From the helmet the fingers bend at hard corners. The player should be able to tell when a grab is secure with the score hidden.

## Good looks like

Wrap the padded fingers around the edge while the thumb stays on the opposite face. Compress the pad and narrow the shadow at the contact point, with soft light from the snow under the arm. Open the hand before it clears the edge. Drive both views from the same solved grip and existing hold timing. Preserve the score, landing sightline and release controls.

## Prove it

Repeat From start to switch and Hands in helmet view in docs/game/alyeska-art.md. Compare the same reach, first touch, hold, release and touchdown from chase and helmet in both stances. Review at playing size and frame by frame. Check a missed grab and an early release for a floating shadow. Cover the board and ski grips with the contact and depth tests. Record upload size and frame times in hands and two-player snowpack on the same hardware.

## Done

Game 80c90bee. Reviewed 52 matched moments and two 136-frame replays, including switch entry and a miss. The fingers and thumb load opposite faces and release before the wrist lifts. The helmet glove averaged 92.8% visible across 648 views, up from 82.6% at 92f5dbeb. The knee crosses more gently and a new test bounds its motion relative to the boot. The 540 earned 640 with the hold and 540 with a 20-tick miss, both landing at 1369. The rider still opens too quickly and needs more weight on landing. See alpine-grab-weight.

All 841 game, audio, flight and render library tests passed. Silent Chromium on Apple Metal passed hands, snowpack, grabs, tipski, sightline and powered. Both park runs landed four jumps, won 550–200, paid five credits and returned by lift. The powered wing made 11 gates and finished on skis. Median moving bytes fell from 1,168,264 to 1,159,320 solo and 3,395,700 to 3,393,356 in paired snow. Frame p95 went from 18.5 to 18.3 ms solo and held 18.4 ms paired. Solo GPU median rose from 8.98 to 13.96 ms on the shared Mac. Verified the web package, signed Mac release and unsigned tvOS package. No device run. Lints, demo and seven picture comparisons passed. The full gate still stops at the same two dogfight failures as the reference.
