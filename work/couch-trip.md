title: Carry both players from the tug to the hoist and back
area: missions
rank: 10
size: 3h
state: open
needs: couch-view
skills: rust, testing
files: core/crates/guns-app/src/app.rs core/crates/guns-app/tests/crew.rs
---
## Why

The children need to choose the next game from the world.

## Good looks like

Use two nearby points and the existing tow and crew games. Either child offers, the other accepts or declines. Keep a return point, both seats and one changed yard object through completion or early exit.

## Prove it

Script tow, walk, decline once, accept rescue, swap, retry and return. Assert both seats, the changed object and immediate movement without opening the catalogue.
