title: Pull a late flip around with a grab and spot the landing
area: world
rank: 90
size: 2h
state: done
needs: alpine-highway
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/ tools/qa/alpine-grabs.mjs apps/web/test-alpine.mjs docs/game/alyeska.md
---
## Why

A flip always takes the same time, even when the athlete draws both knees to the chest. The flip readout shows the yaw of the spin. Once a player starts a late flip no input can save it.

## Good looks like

Tucking for a grab speeds the flip, opening slows it, and the instrument shows actual rotation and whether a grab can still rescue it. Keep an impossibly late flip a miss.

## Prove it

Compare a held tuck to a release at the same launch, check predictions against touchdown for skis and board, and play through scoring and recovery in the browser.

## Done

Runtime c9c79403. 94 winter and 4 snow audio tests passed. Silent Metal browser contests scored double front nose and double back left tip at 1050 each, late front nose at 600, all three with no falls and lift return. Spin contest and ski spill passed. Mac Release built, package and signature verified. Web launcher checked. Quick checks, lints, demo and pictures passed. Full tests retain the two baseline dogfight failures.
