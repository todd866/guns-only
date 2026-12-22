title: Play a radio exchange in order
area: tools
rank: 268
size: 2h
state: open
needs: mission-engine
skills: rust
files: core/crates/guns-app/src/mission/words.rs core/crates/guns-app/src/mission/words.txt
---
## Why

People answer each other. Today a moment is one line.

## Good looks like

Moments named `radio.x.1`, `radio.x.2` are said in turn at the pace of speech, can be overtaken by something urgent, and never two at once. The format is in `content.md`.

## Prove it

Tests of order, interruption and a missing turn; the example file played as text.
