title: Light the ends of distant spruce stands above the inlet
area: world
rank: 110
size: 2h
state: done
needs: alpine-forest-edge
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/forest.rs core/crates/guns-render/src/shaders/alpine.wgsl tools/qa/alpine-timber.mjs tools/qa/alpine-valley.py docs/game/alyeska-art.md
---
## Why

In ski-park at f73e5171, look above the right lip marker towards the water. The individual spruce tips run into the valley, but on the far bank their bases merge into dark bands. From ski-close some trees on the opposite side of the clearing still look triangular.

## Good looks like

Give each distant group a sunward edge and a short blue shadow on the snow behind it. Base both on the same stand. Keep snow between the crowns as a view flattens across the valley. Vary the outline where a clump is large enough to show the straight faces of the smaller trees. Preserve the shoreline, landing view and treeless gullies.

## Prove it

Compare ski-close, ski-park, glide and upper-wing with f73e5171. Review the whole valley flight at speed and inspect the largest changes reported by tools/qa/alpine-valley.py at native size. Keep stationary shadows from crawling over the snow as the camera moves. Check both panes in the treeline and snowpack journeys. Report frame intervals, GPU samples, static bytes and moving uploads.

## Done

At c821fc37 the snow shows through above the right park marker and light follows the edge of the stands. Compared ski-close, ski-park, glide and upper-wing with f73e5171 and 0e2cc485. Reviewed both panes, the five-second flight at 24 fps and the largest changes at native size. The broad shadows stayed with the slope. Tiny tips still flash against the brighter snow. Isolated the three-sided trees and recorded the two follow-up studies in docs/game/alyeska-art.md and alpine-fringe. All 160 sampled edge, spray and landing rows matched. Eleven hardware browser sessions passed including the paired wing, jump, chair and helmet grab. Steady frame p95 and p99 peaked at 18.5 and 18.7 ms. One launch had an 833 ms gap. Web, Mac and unsigned generic TV builds passed, as did 355 targeted tests and seven reference images. The full gate stopped on two dogfight tests that also fail on 0e2cc485.
