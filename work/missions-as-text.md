title: Missions read from text
area: tools
rank: 264
size: 3h
state: open
needs: mission-engine
skills: rust
files: core/crates/guns-app/src/mission/list.rs core/crates/guns-app/src/mission/
---
## Why

A writer should be able to add a mission without a compiler error.

## Good looks like

`list.rs` becomes a text file in the style of `words.txt`, read with `include_str!`, same missions, clear errors with line numbers, checked by `tools/gate`. Update `content.md`. Talk to whoever last changed `list.rs` first.

## Prove it

The missions are equal field by field to the constants they replace; five broken files give five clear errors.
