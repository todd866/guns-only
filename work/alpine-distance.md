title: Keep distant riders light enough for the two-player descent
area: speed
rank: 101
size: 2h
state: done
needs: alpine-chase
skills: rust, art
files: core/crates/guns-app/src/wheels/winter/traffic.rs core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/distance.rs core/crates/guns-app/src/wheels/winter/athlete/distance/equipment.rs core/crates/guns-tools/src/drive.rs docs/game/alyeska-art.md
---
## Why

At 15b48c0f a fully dressed chase rider gained 42,984 bytes. On the clear two-player park run the median moving upload rose by 515,808 bytes. The same traffic can appear in both camera passes. A rider down the hill can be smaller than the near rider's glove.

## Good looks like

Spend the full mesh on nearby riders. Keep moving elbows, loaded knees, boots, ski and board outlines, pole plants and the rider's colours legible farther down the run. Simplify fine parts when they become too small to see. Select detail for each camera and keep the shadow attached. Watch an approach and departure through the change. Preserve guest behaviour, spacing, movement, control and the nearest rider's clothing.

## Prove it

Compare the snowpack and treeline journeys against 15b48c0f using docs/game/alyeska-art.md. Record moving bytes, GPU time and frame intervals on the same hardware. Beat the clear split park reference of 3,480,464 median moving bytes. Check the storm flight against the 18.5 ms frame p95 target. Inspect a moving pass by a nearby guest and the different viewing distances of both panes. Verify projected size, shadow visibility, traffic order, bindings and ski contact.

## Done

Game build 2bc11b4e. The 324-frame pass keeps the teal skier’s knees, pole tips and skis aligned on departure and return. The first reduced helmet spread its yellow stripe around the head. Corrected and retested. At most 200 pixels changed at 960 by 540 and frames 265 to 281 matched. Inspected 15 fixed 1080p and 59 smaller views, both helmet and chase, clear and snow. The simpler pack is visible when enlarged. Passed 265 resort, 20 snow, 12 renderer and 8 audio tests, web, workspace lints, Mac release and signature, demo and seven picture comparisons. The silent hardware browser ran two controllers through both park landings, a tip grab race with four jumps, the chair and the return. At 1366 by 768 clear split median moving bytes fell from 3,480,896 to 2,450,776 at 60 fps. Opaque GPU median rose from 12.32 to 13.43 ms. Storm wing frame p95 was 18.6 ms against 18.5, tracked in alpine-wing-timing. Resize gap 317.1 ms. No TV hardware run. Full gate still reports the two previous dogfight failures scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
