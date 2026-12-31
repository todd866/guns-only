title: Keep two children in the yard
area: world
rank: 6
size: 3h
state: open
needs: couch-offer
skills: rust, testing
files: core/crates/guns-app/src/foot/ core/crates/guns-app/tests/foot.rs
---
## Why

Two assigned controllers still need two people to move around the same place.

## Good looks like

Use a bounded piece of the existing yard. Give each child an independent position and the ability to point out the tug. Neither can move the other. Leave the camera work for the next card.

## Prove it

Replay two different paths, idle the first child for ten seconds, disconnect and rejoin the second. Assert both positions and seat ownership throughout.
