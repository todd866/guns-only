title: Give the occupied chair a recognisable frame and working restraint
area: world
rank: 106
size: 3h
state: done
needs: alpine-chairmates
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/chair.rs core/crates/guns-app/src/wheels/winter/village.rs core/crates/guns-app/src/wheels/winter/village/chair.rs core/crates/guns-app/src/wheels/winter/village/chair/pads.rs core/crates/guns-app/src/wheels/winter/village/platform.rs core/crates/guns-render/src/alpine.rs core/crates/guns-render/src/shaders/alpine.wgsl core/crates/guns-tools/src/drive.rs apps/web/test-alpine.mjs tools/qa/alpine-chair.mjs docs/game/alyeska-art.md docs/game/alyeska.md work/alpine-towers.md work/alpine-portrait.md work/alpine-lift-display.md work/alpine-balance-arm.md
---
## Why

In chair-ski the seat and back are two flat blocks. A rider's boots dangle under a bar with little indication of what holds it up.

## Good looks like

Model one occupied seat at full size. Round the cushion fronts, separate the pads, expose the tube rail and follow its joints to the hanger and rope grip. Let a hinged bar clear both laps as the chair loads and unloads. Keep the original seat height, foot contacts, sway pivot and chair spacing. Use the full model only where a camera can see those shapes.

## Prove it

Capture chair-ski, chair-pair and chair-view and a moving load and unload from both seats. Check a ski basket, the outside board edge and both helmets for contact with the hardware through maximum sway. Compare moving bytes and frame intervals on a full pair of chairs. Follow docs/game/alyeska-art.md.

## Done

At db4e67f2 the two riders sit on separate piped cushions. The grip follows the cable while the bar clears both helmets. Both board tails stay in view above the sloping upper platform. Checked the pole clips, the view past the boots, 168 terminal frames and 74 other game views. The banner partly hides the raised grip. Both controller arrivals, separate cameras and skips passed in silent hardware play. The skier landed four times and won 1,000 to 200. Both chair samples averaged 60 fps at 1366 by 768 with frame p95 of 18.2 and 18.3 ms. Median uploads grew by 354,672 bytes at the tower. Four fresh starts showed gaps of 882.5 and 165.0 ms here and 699.9 and 168.6 ms on f73e5171. The cause remains open. Web and signed Mac Release built. 283 winter, 20 snow physics, 8 snow audio and 12 renderer tests passed, including the check for whole passenger triangles at 2ddc8184. Lints, demo and seven picture comparisons passed. As on f73e5171 the full suite failed scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
