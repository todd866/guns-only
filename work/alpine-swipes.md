title: Keep a thumb turn or push that starts and ends between pictures
area: world
rank: 95
size: 1h
state: done
needs: alpine-skate
skills: web, rust
files: apps/web/controls.js apps/web/test-alpine.mjs core/crates/guns-web/src/lib.rs tools/qa/alpine-input.mjs tools/qa/alpine-input.test.mjs
---
## Why

A phone loses a short steering stroke when both the move and the lift arrive before the next picture.

## Good looks like

Replay thumb steering in time order with taps and keys. Release or cancel returns to neutral. Retain the simulation clock limit and other seats' actions.

## Prove it

Test a complete touch push during a missed picture in the running game, compare against the previous build, and repeat keyboard and booking checks.

## Done

ca1b150b. Five input tests passed. Silent Metal browser test reproduced a dropped touch push on 4433b8fe and measured 0.846 m/s across a 507 ms gap after the change, matching keyboard. Returned to idle. Four taps bought a ticket and 15 CR wager. Web build, lint, demo and pictures passed. Full suite still fails in dogfight.
