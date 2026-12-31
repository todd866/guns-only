title: Build a glove and shell sleeve that hold up at arm’s length
area: people
rank: 101
size: 3h
state: done
needs: alpine-art
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/athlete/glove.rs core/crates/guns-app/src/wheels/winter/athlete/tailor.rs core/crates/guns-app/src/wheels/winter/athlete/tailor/ core/crates/guns-app/src/wheels/winter/athlete/surface.rs core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-render/src/alpine.rs core/crates/guns-render/src/shaders/alpine.wgsl tools/winter/ apps/web/test-alpine.mjs tools/qa/alpine-timing.mjs tools/qa/alpine-grabs.mjs docs/game/alyeska-art.md work/alpine-equipment.md
---
## Why

The helmet camera sees the six-sided cuff, flat glove panels and gaps that disappear at chase distance.

## Good looks like

Fit a rounded cuff, thumb web, knuckle pads and compressed elbow to the current pose. Author an editable reference in Blender and compare it with the runtime mesh. Keep the existing wrist, grip and pole positions. Use a separate level of detail for distant riders.

## Prove it

Compare visor-tip, visor-tail, edge-view and two-helmets at native size. Verify both stances and the pole, board, ski and wing grips through a full motion. Measure the change in uploaded bytes and frame time. Use docs/game/alyeska-art.md.

## Done

On b7cf2b21, compared the 15 matched 1080p views against 0d794f2a. At full size the two helmets, edge approach and tip and tail grabs show a rounded overlapping cuff, sewn panels and light across the fingers. The game fingers are more angular than the editable Blender study. A small fleck still shows through the tail in both builds. See alpine-equipment. Reviewed 59 standard captures, 38 grab views and 28 hand views. The wrists reel has 312 frames at 24 fps. Both stances across ski, board and wing passed 1,188 hand pose checks. Each helmet pane adds 44,064 bytes of geometry. Silent hardware web tests on Metal at 1366 by 768 gave 60.07 then 60.00 fps on the approach, 18.1 then 18.2 ms p95 frame interval and 1,378,456 then 1,422,456 bytes median moving upload. Captured a 150 point nose grab through release and landing. Tested touch in both orientations and a four jump ski run with late recovery and payout. Web build, Mac Release package and signature, 284 focused tests, workspace lints, demo and seven picture matches passed. Full gate repeats the earlier scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot failures in dogfight. No device acceptance or publication.
