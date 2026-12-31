title: Push across flats and read the next turn
area: world
rank: 73
size: 2h
state: done
branch: job/alpine-traverse
needs: alpine-meadow
skills: rust, flight
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-tools/src/drive.rs docs/game/alyeska.md
---
## Why

Tucking cannot get a stopped rider moving across a flat. The next gate can disappear around a turn.

## Good looks like

Use the forward control to push off at low speed, ease into a tuck, and follow the line around bends on either sport.

## Prove it

Ride the trails using discrete inputs, stop and restart on flat ground and inspect rendered turns.

## Done

27 winter tests passed. All 16 gate course, weather and sport combinations finished with no falls or stalls. Metal keyboard replays read the marker and cleared 3/3 on both skis and board. Inspected both screen sizes. Web and signed Mac builds passed. Full gate passed lints and demo with two baseline dogfight failures.
