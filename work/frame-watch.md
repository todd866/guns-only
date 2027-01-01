title: Say which change made it slower
area: speed
rank: 254
size: 2h
state: done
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

## Done

All six timing checks passed on hardware, including a 120-frame canyon run at 1536 by 998. Comparing the run with itself flagged nothing. Drawing the scene twice was flagged at 9.55 to 30.51 ms median under load. The numbers show detection, not a performance baseline. Tests also reject software devices and differing workloads. Quick gate passed.

Brought over to the one line of work on 31 December 2026. Here, where there is no graphics card, the five file-and-comparison tests pass and the tools' unit tests pass (8, with 8 that need a card left out). The hardware check above is the one made when the job was first done; it was not run again.
