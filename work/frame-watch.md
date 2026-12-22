title: Say which change made it slower
area: speed
rank: 254
size: 2h
state: open
needs:
skills: rust, tools
files: core/crates/guns-tools/src/timing.rs tools/
---
## Why

With many people drawing things, the frame rate will die of small cuts.

## Good looks like

`guns time` can write its numbers to a file and compare with an earlier one, naming each view that became more than 5% slower, and refuses to judge on a software device.

## Prove it

Compare a run with itself, and with one where a pass is drawn twice.
