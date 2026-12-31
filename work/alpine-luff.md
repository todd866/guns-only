title: Feel the speed wing lose lift and refill after deep brake
area: world
rank: 98
size: 3h
state: done
needs: alpine-stomp
skills: rust, flight, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-flight/src/snow.rs core/crates/guns-tools/src/drive.rs tools/qa/alpine-descent.mjs apps/web/test-alpine.mjs docs/game/alyeska.md
---
## Why

A deep brake loses lift, but the canopy still holds its shape. The pilot has little warning beyond a timer and the sink reading.

## Good looks like

A short flare keeps a taut wing. A stalled wing softens and tucks at the tips, the pilot swings under it, and the fabric sounds loose. On release, see the wing surge and take the load again. Keep both sets of hands and feet attached. Follow the actual flow over each half.

## Prove it

Compare a short flare with a stall and recovery, on a straight line and in a gust. Check both views, the flight path, a complete lap and a Skyline attempt.

## Done

Runtime 58cadcbb. The tips fold independently as the wing stalls. The pilot swings forward on the lines, then back as the wing fills. Wind, hoop contact and the five-second landing forecast share the same canopy angles as the visible ribs. The 120 Hz brake test narrowed the span from 4.23 m to 3.12 m with at most 3.1 cm vertical error at the three wind stations. Inspected the six-second replay, both cameras, the 59 resort pictures and phone and laptop views in light and dark. Passed 162 winter, 20 snow and seven rendering tests, lints, demo, pictures, the web build and the Mac release build with signature and 63 matching files. Silent Metal browser runs covered a gust, a full stall, a helmet lap and Skyline through the lift. Skyline scored 1613 with eight gates, 130 m on the cable, a second launch, a 9.1 m landing and 32 credits. The timing sample held 60 fps with an 18.2 ms 95th percentile. The full suite still reports the existing dogfight failures scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
