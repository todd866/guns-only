title: Ride through the timing line and stop across the slope
area: world
rank: 98
size: 3h
state: done
needs: alpine-boxes
skills: rust, flight, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-tools/src/drive.rs tools/qa/alpine-runout.mjs tools/qa/alpine-boxes.mjs tools/qa/alpine-grabs.mjs docs/game/alyeska.md
---
## Why

The clock stops at the finish. A skier still moving at speed should keep going, turn across the slope and throw snow.

## Good looks like

Keep control of each seat. Give the two sports different stops with a continuous shift of weight and an uphill edge. Show the rider through the spray, let the snow settle and keep the results legible. Keep the exact crossing time, score, payout and immediate option to ride the lift.

## Prove it

Cross fast and slow with both sports, including switch and split views. Follow the feet, arms and equipment through the stop. Watch the edge, spray and camera. Check the score, chair and sound from a browser lap as well as the full tests and renders.

## Done

Runtime ed9b0300. The clock freezes at the stripe while the uphill edge sets and the legs absorb the stop. Reviewed 46 pictures and seven seconds of motion. The board and both skis stay visible, the shoulders unwind after a 180 out, and the spray clears below the rider in each split pane. Measured steel clearance from the drawn snow between 4 and 13 millimetres in the sampled turns. Only the score view changed among 59 resort pictures. All 180 resort, 20 snow and seven alpine renderer tests passed. Four silent browser laps across the box and jump lines reached the chair. Stops lasted 1.47 to 1.60 seconds with no extra payment. Checked both appearances at phone and laptop sizes. The browser sample averaged 59.95 pictures a second on Apple Metal. Web build, signed Mac release, 63 package files, lints, demo and pictures passed. The full gate repeated the earlier dogfight failures scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
