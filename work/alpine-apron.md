title: Make the landing legible from the first lip
area: world
rank: 105
size: 3h
state: done
needs: alpine-balance-arm
skills: art, rust, web
files: core/crates/guns-render/src/shaders/alpine.wgsl core/crates/guns-app/src/wheels/winter/hill.rs core/crates/guns-render/src/alpine.rs core/crates/guns-tools/src/drive.rs core/crates/guns-tools/src/drive/apron.rs tools/qa/alpine-cuts.mjs tools/qa/alpine-snowpack.mjs docs/game/alyeska-art.md
---
## Why

At 27c79f2d, look down the run in the balance capture before the rider leaves the first kicker. The foreground has narrow grooves but there is little to judge the shape of the landing by except the dye. The old cuts and broken ribs are already in the shader. They disappear at the distance where the rider has to choose a line. At the apex the dark side of the jacket merges with the trees.

## Good looks like

Keep the close grooves and the wear beneath them fixed to the ground. Let broad patches of scoured hardpack and brushed snow at the edges of the landing carry the relief after the individual teeth disappear. Keep intact snow outside the worn line. Light the glove and cuff from the snow below and the sunward edge of the jacket from the same sun as the hill. Keep the landing dye and hand legible without an outline.

## Prove it

Follow From start to switch in docs/game/alyeska-art.md. Use the same hands, lens, inputs, exposure and weather as the reference. Compare 235, 246, 271 and 273 at game size before zooming. Ride the full sequence on skis and a board, clear and storm, from both cameras. Check that old marks never move with the lens, the active edge is easy to follow and the contact shadow clears the lip. Inspect the far view in glide. Measure the opaque pass and frame intervals during the solo and paired snowpack journeys on the same graphics hardware.

## Done

At 0e2cc485, the worn centre interrupts the parallel grooming at the lip. Old edge cuts carry over the landing and the new shadow meets the board on contact. The dark forest still hides part of the arm. In four separate views changing the forest light opened gaps, while adding a second tier to the outer crowns left the nearby angular trees untouched.

Compared 160 matched frames and two 320-frame films against 27c79f2d. Contact and powder traces matched. The shader check passed 272 sections on Metal. Eleven headless journeys covered the park, both paid contests, the return lift, wing flight and resizing. The flight scored 1,679 with no falls. Turn, jump and flight samples at 1366 by 768 reached 18.5 ms at p95 and 18.7 ms at p99. The clear split turn cost 13.14 ms on the GPU against 12.81 ms previously. Startup and resize gaps reached 865.8 and 467.8 ms. See the art notes for the paired readings.

Web, Mac and unsigned television releases built. No television measurement. All seven reference pictures matched and 354 distinct winter, physics, renderer and audio checks passed. The full gate stopped at the same two dogfight failures as the reference. The quick gate, lints and demo passed.
