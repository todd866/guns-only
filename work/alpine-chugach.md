title: Read the valley walls and inlet from the upper bowl
area: world
rank: 104
size: 3h
state: done
needs: alpine-entourage
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/hill.rs core/crates/guns-app/src/wheels/winter/hill/relief.rs core/crates/guns-render/src/shaders/alpine.wgsl core/crates/guns-render/src/alpine.rs core/crates/guns-tools/src/drive.rs tools/qa/alpine-timing.mjs apps/web/test-alpine.mjs docs/game/alyeska.md
---
## Why

On the high traverse the opposite face fades to flat blue and the town blends into the inlet. Give a skier or a pilot a clear read of the valley.

## Good looks like

Break up the ridges and show the snow gullies, dark rock, low woods and water at their own distances. Preserve the real outline of the valley, the weather and visibility of the course. Avoid shimmer on a moving camera. Leave ski contact, gates, wind and scoring alone.

## Prove it

Compare matched clear and storm views, a moving glide, a close run and two players. Check the fast park entry, timings and graphics budgets. Fly the course, ride a slope and verify both builds.

## Done

Runtime 7b278555. Reviewed the twelve vista angles, 59 resort frames, two matching 120-frame glides and the browser views. In clear weather the far ridge shows dark outcrops, snow gullies and a reflected shore. Snow obscures the far wall before it obscures the next gate. The ground under the skier uses the original surface. The distant silhouette still follows the coarser mesh.

The fast park entry fetched 8,280,323 bytes. The relief texture took 5,592,404 bytes on the graphics card. All eleven levels uploaded once across the clear to storm switch and four surface sizes. In headless Chromium on Apple Metal at 1366 by 768, the glide averaged 60.02 fps with an opaque pass of 7.08 ms median and 11.60 ms at the 95th percentile. At the park start the same figures were 60.01 fps, 5.83 and 9.24 ms. The 95th percentile frame interval was 18.0 ms in flight and 18.6 ms at the start, just over the 18.5 ms target there. No phone or television hardware timing.

All 235 resort, 20 snow physics, nine resort renderer and eight snow audio tests passed. Web and Mac release builds, package contents, signature, lints and demo passed. Seven standard flight pictures matched. The full test run still fails scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot in dogfight.
