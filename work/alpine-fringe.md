title: Keep the tiny spruce tips steady in the wing approach
area: world
rank: 109
size: 2h
state: open
needs: alpine-grove-light
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/hill/fringe.rs core/crates/guns-render/src/shaders/alpine.wgsl tools/qa/alpine-valley.py docs/game/alyeska-art.md
---
## Why

At c821fc37 the snow shows through the forest above the right park marker. In motion a tiny tree can blink off against that snow. Around frame 4 of the valley flight look near (821, 234). A separate render without the three-sided trees nearly eliminated that change.

## Good looks like

Follow individual groups from the chair to the high wing camera. Keep their position, varying heights and dark feet. As the tips get narrower than a pixel, let their light and shade blend into the local stand. Keep the snow visible between groups, the shore bare and the lower branches sharp. No sudden switch, frosted outlines or dots moving with the viewer.

## Prove it

Repeat Lighting the far bank in docs/game/alyeska-art.md. Compare c821fc37 with the candidate over all 120 frames. Aim to bring the lower strip reversal p99 back below 8 luma levels while keeping the bank spread near 90. Inspect the worst five-frame runs and the full flight at speed. Check the same bank at one and four samples per pixel. Time treeline on hardware in clear, storm and split, and report moving uploads and static bytes.
