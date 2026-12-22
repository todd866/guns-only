title: Old saves always open
area: testing
rank: 262
size: 2h
state: open
needs: mission-engine
skills: rust, testing
files: core/crates/guns-app/src/career.rs core/crates/guns-app/tests/
---
## Why

Somebody will be half way through the book when we rename a thing near its start.

## Good looks like

A saved game from each published version is kept as a test file, and every build must open it with nothing lost. Written down: how to change the save safely.

## Prove it

The test, and a rename done on purpose that it catches.
