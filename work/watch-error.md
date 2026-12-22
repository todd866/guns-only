title: Your watch is wrong by as much as you made it
area: pages
rank: 38
size: 2h
state: open
needs: pages-engine
skills: rust
files: core/crates/guns-app/src/career.rs core/crates/guns-app/src/clock.rs
story: chapter-01
---
## Why

A tap in the first five minutes follows the player from then on.

## Good looks like

The tap's error is kept in seconds; the watch on the frame's edge shows true story time plus that error, everywhere. Four seconds if they never tap.

## Prove it

Tests: early, on time, late, never. The error survives a saved game.
