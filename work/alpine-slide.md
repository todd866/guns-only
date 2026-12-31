title: Fall on an open run and ski away from the slide
area: world
rank: 100
size: 3h
state: done
needs: alpine-breath
skills: rust, flight, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-tools/src/drive.rs apps/web/test-alpine.mjs tools/qa/alpine-slide.mjs docs/game/alyeska.md
---
## Why

A missed jump at Refinery has a landing and a recovery. Elsewhere a small fall drops the rider back at an old checkpoint. Even at the park, a cloud of snow hides the push off the ground.

## Good looks like

Slide on the open slope, catch the fall on one side, pull the equipment under the hips and ride away from that spot. Keep the recovery visible and the snow attached to the sliding rider. Preserve the option to reset on a free run, the one fall penalty, separate seats, earned scores and missed gates. Keep checkpoint recovery for terrain exits, unsafe landings, jobs and other activities.

## Prove it

Show real falls, push and restart on skis and a board. Include both players, park tricks, racing, storm, a missed gate and checkpoint fallbacks. Check body contact, continuity, clock, competing riders, skid sound and a complete lap on a real browser.

## Done

Runtime 9677b5eb. All 200 resort, 20 snow physics and eight alpine renderer tests passed, including storm and clear falls, a race, missed gates, one penalty, independent seats, checkpoint exits, contact, cuff overlap and bends through 155 degrees. Inspected 86 fall stills, 59 resort views and a 120 frame replay. The low glove takes the weight, the jacket folds over the elbow and the gear comes back under the rider before the next jump. Both riders stay visible at the finish. Silent browser laps with skis and board recovered in about 1.2 seconds, jumped again and returned by chair. Both park contests counted one fall and paid five credits after a 300 to 200 win. Checked the slow chair, helmet, edge changes and both appearances at 390 by 844 and 1366 by 768. The first ski contest reported an invalid WebGPU texture during the finish capture. A full repeat passed unchanged. The 1366 by 768 sample averaged 60 pictures a second on Apple Metal. Web build, signed Mac package with 63 matching files, lints, demo and seven unchanged flight views passed. The full gate repeated two earlier dogfight failures, scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
