title: Give Girdwood a forest edge and separate the valley from the far wall
area: world
rank: 104
size: 3h
state: done
needs: alpine-snowpack
skills: art, rust
files: core/crates/guns-render/src/shaders/alpine.wgsl core/crates/guns-render/src/alpine.rs core/crates/guns-app/src/wheels/winter/hill.rs core/crates/guns-app/src/wheels/winter/hill/ core/crates/guns-app/src/wheels/winter/forest.rs core/crates/guns-render/src/upload.rs tools/qa/alpine-treeline.mjs apps/web/test-alpine.mjs docs/game/alyeska-art.md
---
## Why

The forest repeats in a regular scatter. The inlet and lower slopes can merge into mottled grey in chase view.

## Good looks like

Use the existing terrain and air perspective to separate the near stand, open lift corridor, distant forest, inlet and ridge. Build irregular glades and broad tree-shadow groups. Match the silhouettes in the tram reference without changing the route or terrain under the rider.

## Prove it

Inspect the valley pan, glide, park, chair-view and dual-tow in the reference set. Check the far silhouette through the whole pan, valley light in both weathers, split cameras and measured hardware cost. Use docs/game/alyeska-art.md.

## Done

Runtime 156740cc, playtest fcc2850b. Checked 15 matched 1080p views, 12 valley views and the full 120-frame flight. Reviewed the two tow cameras and both weathers. Lift corridors stayed open. All 292 focused tests passed, the 7 reference pictures matched and web and Mac Release built. Silent Apple Metal 3 runs at 1366 by 768 reached 59.9 to 60.0 fps with 18.1 to 18.5 ms frame p95 across solo and paired runs. Clear flight median opaque time rose from 8.72 to 12.39 ms. The vertex buffer and static shade together saved 3.34 MB. Four scored jumps, zero falls, 1000 to 200, plus five credits and a return by chair. Apple TV unmeasured. Full gate passed lints and demo and repeated the two earlier dogfight failures in scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
