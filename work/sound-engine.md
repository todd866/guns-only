title: The jet's sound, made from numbers
area: sound
rank: 0
size: 3h
state: underway
needs:
skills: rust, sound
files: core/crates/guns-audio/ apps/web/ apps/apple/
branch: native-sound
---
## Why

A silent jet is a drawing of a jet, and a false one is worse.

## Good looks like

Engine, wind, strain and warnings on Mac, Apple TV and web, with no recordings. **Held back until it sounds real**, so do not merge it because its tests pass.

## Prove it

`cargo test -p guns-audio`; the sounds written to files and measured; then somebody listens and says so.
