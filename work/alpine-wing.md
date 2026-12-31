title: Fly the speed wing through touchdown
area: world
rank: 71
size: 2h
state: done
branch: job/alpine-wing
needs: alpine-park
skills: rust, flight
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-flight/src/snow.rs docs/game/alyeska.md apps/web/test-alpine.mjs
---
## Why

Crossing the line in flight freezes the pilot in midair.

## Good looks like

Read clearance and descent, make a controlled approach, touch down and return by lift.

## Prove it

Fly a course using player controls. Check overshoots and inspect flight and landing pictures.

## Done

Christmas and Refinery Park wing laps settled and returned by lift. 24 winter and 16 snow tests passed. Metal browser lap recorded 87.7 s aloft, 45.9 m peak clearance and zero falls. Inspected wide and narrow captures. Web and signed Mac builds passed. Full gate passed lints and demo with two baseline dogfight failures.
