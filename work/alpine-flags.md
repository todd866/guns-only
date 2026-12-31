title: Read the jump and gate from the slope
area: world
rank: 81
size: 2h
state: done
needs: alpine-traffic
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/course.rs core/crates/guns-app/src/wheels/winter/mod.rs docs/game/alyeska.md core/crates/guns-render/src/alpine.rs core/crates/guns-render/src/shaders/alpine.wgsl
---
## Why

Flat rectangles on one side of a pole make the gate ambiguous. At the park, riders lose track of which jump they are approaching.

## Good looks like

Gate panels extend out from the scored opening. Numbered flags mark both edges of each jump. The finish works for the wing and the chase camera.

## Prove it

Inspect real approaches, landings and finishes in motion. Verify the openings and play through a race and a park lap.

## Done

c87fce0c. 69 winter tests. Checked 38 winter renders and five silent Apple Metal journeys. Both numbers readable on approach, finish dye under the board, all three gates clear on skis and in snowfall. Park sample 59.95 fps. Web and signed Mac builds passed. Lints, demo and picture pairs passed. Full suite stops in dogfight as on baseline.
