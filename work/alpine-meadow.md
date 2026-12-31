title: Give the wing a clear landing meadow
area: world
rank: 72
size: 2h
state: done
branch: job/alpine-meadow
needs: alpine-wing
skills: rust, flight
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-tools/src/drive.rs core/crates/guns-render/
---
## Why

On the park approach the pilot flies through a sapling and loses all depth cues at the edge of the forest.

## Good looks like

A continuous cut through the woods with visible boundaries, snow markings and a wind indicator that matches the simulation.

## Prove it

Inspect the downhill view from altitude and the last metres through touchdown. Replay a complete flight.

## Done

25 winter tests passed. Inspected approach and landing renders and both screen sizes. Metal Web flight landed 4.3 m from centre and returned by lift. Web and signed Mac builds passed. Full gate lints and demo passed with two existing dogfight failures.
