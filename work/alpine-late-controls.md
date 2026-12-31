title: Keep short turns and climbs faithful when a picture arrives late
area: speed
rank: 91
size: 2h
state: done
needs: alpine-charter-touch
skills: rust, web
files: apps/web/controls.js apps/web/test-alpine.mjs core/crates/guns-web/src/lib.rs core/crates/guns-web/src/snow.rs tools/qa/alpine-input.test.mjs tools/qa/alpine-input.mjs tools/qa/alpine-cadence.mjs docs/game/alyeska.md
---
## Why

Steering and height inputs should last as long as the player holds them inside a simulated step. A single late press can claim a whole frame. A short touch on a height button can outlive the thumb. Reports of long gaps give little evidence about where the time went.

## Good looks like

Account for the time before a single key press or release. Remember height controls across pictures, swipes and cancellations. Preserve ordinary flight and driving. Measure frame delivery separately from game work.

## Prove it

Replay timed inputs through the real browser game. Compare a complete hold with short presses in a delayed frame. Check the landing, the included ski run and other snow sports, and inspect the slowest frames.

## Done

028a19058. A quarter-frame press under a 400 ms stall now yields 0.21145 m/s instead of 0.84581 on the test sled. The key, button and swipe agree at 0.16041 after release. Cancellation gives 0.33541. Flew both three-tip charters through 415 credits, both guests and an included ski run. Recovered a miss and reproduced a 75 credit hard landing with and without screenshots. Also checked both gate runs and lift returns, four landed grabs, speed wing and the eleven-gate powered replay. Emulated touch, silent browser and Metal. The new sampler separates callback intervals from refresh times. First audio press still took 164 to 367 ms. Seventeen browser tests, 922 library tests including 339 winter, 81 integration tests, both lints, demo and seven reference pictures passed. Two earlier dogfight failures remain in the full gate.
