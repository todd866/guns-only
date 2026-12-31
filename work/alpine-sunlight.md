title: Separate the materials on a moving rider
area: world
rank: 102
size: 3h
state: done
needs: alpine-handwear
skills: art, rust
files: core/crates/guns-render/src/alpine.rs core/crates/guns-render/src/shaders/alpine.wgsl core/crates/guns-app/src/wheels/winter/athlete/surface.rs core/crates/guns-app/src/wheels/winter/athlete/glove.rs core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/tailor.rs core/crates/guns-app/src/wheels/winter/athlete/tailor/mitten.rs core/crates/guns-tools/src/drive.rs docs/game/alyeska-art.md
---
## Why

A rubber cuff and a hard shell currently read as similar blocks of colour, even in low sunlight.

## Good looks like

Preserve the existing smooth garment normals and goggle coating. Anchor the seam and surface detail to the rider. Give a textile sleeve, leather palm, rubber trim and lacquered helmet separate highlight widths and a soft response to light from the snow. Keep details stable across pose changes.

## Prove it

Use docs/game/alyeska-art.md. Match a moving wrist in both cameras, clear and storm. Inspect edge crawling, shiny cloth, clipping, water and snow regressions and both players. Compare GPU time, texture storage and upload bytes.

## Done

Game d8acd921 against 3e1a4f0e. Checked 14 matched light views, 15 composition frames, 59 smaller views and the 256 frame grab reel. The storm ridge step fell from 33 to 5 while near gate contrast held at 142. No new textures. Passed 274 winter, 20 snow physics, 12 renderer and 8 snow audio checks, web, workspace lints, demo, seven reference pictures, Mac release, 63 package files and signature. The full gate still fails scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot as before. Silent hardware play covered split park, wing flight, both helmets, a four jump ski win at 1000 to 200 with zero falls and a lift return. Three alternating pairs at 1366 by 768 yielded 59.93 to 60.04 fps across 18 steady samples, worst frame p95 18.5 ms, p99 18.7 ms. Clear split median moving bytes rose 0.04 percent. Snowy split median GPU p95 rose from 13.37 to 15.53 ms and a separate resize took 200 ms. See docs/game/alyeska-art.md.
