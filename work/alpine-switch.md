title: Look downhill and carve on the correct edge after a half turn
area: world
rank: 81
size: 2h
state: done
needs: alpine-flags
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/tests.rs tools/qa/alpine-grabs.mjs apps/web/test-alpine.mjs docs/game/alyeska.md
---
## Why

After a half turn the rider looks back up the hill and banks away from the turn.

## Good looks like

The rider looks over the leading shoulder, loads the downhill turn and keeps the same feet in the bindings. The next jump explains the switch bonus.

## Prove it

Land four half turns in sequence on skis and board. Verify stance, edge sign, equipment, scores and the view through the helmet.

## Done

2daf59bc. 71 winter tests. Both sports linked four half turns for 1870 points, no falls and a 30 credit win. Chase captures show gaze downhill and poles clear, helmet shows the run ahead. Five silent Metal journeys passed, free lap sample 59.96 fps. Web and signed Mac builds passed. Lints, demo and pictures passed. Full suite stops at the two known dogfight failures.
