title: Do nothing when nothing moves
area: speed
rank: 256
size: 2h
state: open
needs: pages-engine
skills: rust
files: core/crates/guns-app/src/pace.rs core/crates/guns-app/src/screen.rs
---
## Why

Most of the time people are reading a still page on a laptop on their knees.

## Good looks like

A page that is not moving is drawn once and then not again until something changes. No effect on flying or on the first picture after a press.

## Prove it

Pictures drawn a minute while reading, before and after; response to a press within one frame.
