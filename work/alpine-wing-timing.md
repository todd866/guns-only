title: Measure frame pacing through storm flight and the split park turn
area: speed
rank: 104
size: 2h
state: open
needs: alpine-distance
skills: web, rust
files: tools/qa/alpine-timing.mjs tools/qa/alpine-treeline.mjs tools/qa/alpine-snowpack.mjs docs/game/alyeska-art.md
---
## Why

At 2bc11b4e, moving bytes fell on all six park and wing samples. The storm wing held 60 fps but the frame interval at the 95th percentile was 18.6 ms. This is 0.1 ms above the target. A 15b48c0f reference measured 18.2 ms in the same session and 18.6 ms in an earlier run. Opaque GPU time on the clear split run also rose in the paired sample.

## Good looks like

Diagnose where time goes during the same two journeys. Compare the CPU work, opaque GPU time and presentation intervals separately. Keep timing in the test harness and report the distribution across runs. Identify whether detail changes line up with slow frames. Keep the simulation, rider count, weather and render size fixed.

## Prove it

On the same hardware, alternate the reference and candidate order at least three times. Record the renderer, resolution, frames in each sample and the 95th and 99th percentiles. Keep cold starts and resizes separate. Preserve the ordinary playable HUD and silent audio graph. Compare with docs/game/budgets.md. Include an adverse run in the record if the readings disagree.
