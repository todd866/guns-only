title: Carry the forest edge across the valley without repeating bands
area: world
rank: 103
size: 3h
state: done
needs: alpine-treeline
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/forest.rs core/crates/guns-app/src/wheels/winter/hill.rs core/crates/guns-app/src/wheels/winter/hill/fringe.rs core/crates/guns-app/src/wheels/winter/hill/woods.rs core/crates/guns-render/src/shaders/alpine.wgsl core/crates/guns-render/src/alpine.rs tools/qa/alpine-valley.py docs/game/alyeska-art.md work/alpine-grove-light.md
---
## Why

On the right of glide, the same coarse texture runs from the nearby flank into the far bank. The trees and snow below the first lip read as two unrelated layers.

## Good looks like

Keep the measured ridge and shoreline. Vary the edge of grouped spruce with elevation, aspect and shelter. Match the last drawn crowns to the scale and colour of the slope below. Carry the same sun direction into distant snow breaks and soften contrast with distance. Break up the regular shelves of snow on the nearest spruce. Reuse the existing stand locations and canopy shading when blending them into the slope. Preserve open trails, cable corridors and the landing strip.

## Prove it

Compare glide, park and chair-view, then play valley and the treeline web journey at full speed in both weathers. Watch for repeating strips, floating trees, shimmering snow and sudden changes in crown density. Check that distant haze leaves the near run legible. Report texture memory, first load, moving bytes and GPU time for solo and split views. Follow docs/game/alyeska-art.md.

## Done

Game f73e5171 against d8acd921. Reviewed the 15 composition views, 12 approach views, 59 smaller scenes, 120-frame valley flight and 96-frame two-rider chair crossing. The cutoff above the first lip now gives way to clumps with snow in the gaps. Some pointed silhouettes and distant bands remain. See alpine-grove-light and docs/game/alyeska-art.md. Passed 318 focused checks, workspace lints, web build, demo, seven unchanged reference pictures, release build, 63 package files and signature. The full suite repeated the two earlier dogfight failures in scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot. Silent hardware play covered both weathers and seats, four landings, a 1000 to 200 win with no falls and a chair return. Across three paired runs at 1366 by 768 the 18 new steady samples averaged 59.60 to 60.03 fps individually, worst frame p95 18.5 ms and p99 18.7 ms. A resize saw 466.7 ms. The static vertex buffer grew 7,685,820 bytes and first transfer grew 2,082. Shade texture storage stayed fixed. Median storm wing GPU time rose from 7.80 to 12.52 ms. Keep alpine-wing-timing open. No device result for Apple TV.
