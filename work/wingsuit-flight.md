title: How a wingsuit flies
area: world
rank: 62
size: 2h
state: open
needs:
skills: rust, flight
files: core/crates/guns-flight/src/
---
## Why

The run down to the Knik needs somebody in the air with no aeroplane round them, and nothing here flies like that yet.

## Good looks like

A small model of its own in `guns-flight`. You are always coming down. Speed is what you trade for a flatter glide or a turn, a stall lets you drop, and a canopy opens over a second or two and then flies slowly and lands on two feet. It takes the ring's pitch and roll and one press for the canopy, and nothing else. Its numbers (glide, sinking and forward speeds, canopy opening height) come from public sources, in `docs/game/facts.md`, each saying how sure we are.

Not wanted: a run, a page or a menu line. That is `wingsuit`.

## Prove it

Tests fly it by script: the best glide and the speeds match the sources within what is written beside them, a dive buys a flare, the canopy lands softly from its height, and the same hands give the same flight.
