title: Places with names, shared by missions
area: tools
rank: 266
size: 2h
state: open
needs: alaska-map mission-engine
skills: rust
files: core/crates/guns-app/src/mission/list.rs core/crates/guns-world/src/
---
## Why

Six missions will mean the same hill, and should mean the same hill.

## Good looks like

One text file of named places on the real map: name, east, north, what must be true of it. Missions refer to names. Heights are read from the ground.

## Prove it

A test that each place is what it says: on land, near water, sees the river. A picture from above with the names.
