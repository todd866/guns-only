title: Fly from the ridge through the lift course and land in town
area: world
rank: 90
size: 3h
state: done
needs: alpine-frame
skills: rust, web
files: core/assets/sound/skyline.md core/assets/sound/skyline.pcm core/crates/guns-app/src/wheels/winter/ core/crates/guns-audio/src/heard.rs core/crates/guns-audio/src/snow.rs core/crates/guns-audio/tests/sound.rs apps/web/test-alpine.mjs tools/qa/alpine-descent.mjs docs/game/alyeska.md
---
## Why

A speed wing can carry you through a whole mountain of scored obstacles and a precision landing in front of the lodge.

## Good looks like

Bank through hoops, skim the lift cable, ride the snow and open the wing for a town finish. Read the local air in the moving cloth and see and hear the crowd react.

## Prove it

Fly the course on the same clock as the game. Test misses, a cable ride, the landing, wind and a return to the start. Render the canopy and the town.

## Done

5076183c. All 87 winter and 4 snow sound tests passed, including 8640 poses, gusts, both weather forecasts and recovery. Silent headless Chromium Apple Metal completed Skyline with eight gates, 130 m on cable, relaunch, nine metres off centre, 1621 points, 32 credits, crowd and lift return. Skis, board, wing and locals also passed. Release Mac package and codesign verified. Web built. Lints, demo and picture checks passed. Full suite still fails in dogfight, reproduced on baseline.
