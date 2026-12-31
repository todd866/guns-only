title: Open the park before loading the roads
area: world
rank: 76
size: 2h
state: done
branch: job/alpine-arrival
needs: alpine-timber
skills: rust, web
files: apps/web/index.html apps/web/main.js apps/web/pack.py apps/web/test-alpine.mjs core/crates/guns-app/src/app.rs core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-web/src/lib.rs core/crates/guns-app/tests/road.rs
---
## Why

A direct visit waits for all the roads and aircraft before the first ride.

## Good looks like

The ski run opens on the surveyed mountain with a small height pack. Leaving brings in the whole world with the same wallet and parked vehicle.

## Prove it

Compare a fresh visit and the same storm lap, inspect the mountain and leave for the road in a browser.

## Done

5ec60616. Web and Mac release built. Package and signature verified. Metal browser started in 2.3 s, 3 gates in 23.53 s at 59.9 FPS, paused and returned by lift, then exited with the same wallet. Phone simulation started in 2.0 s and passed start, reset and exit. Road loading still costs several seconds and its portrait labels overlap. All 29 winter tests and the saved car test passed. Lints and demo passed. Same baseline failures in scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
