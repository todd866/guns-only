title: Throw snow from the sliding edge and leave a broad skid mark
area: world
rank: 80
size: 2h
state: done
needs: alpine-skid
skills: rust
files: core/crates/guns-app/src/wheels/winter/spray.rs core/crates/guns-app/src/wheels/winter/sound.rs core/crates/guns-app/src/wheels/winter/mod.rs docs/game/alyeska.md
---
## Why

A sideways slide makes a sound but still cuts a straight narrow groove. Turning back across a skid can throw the plume the wrong way.

## Good looks like

The skid leaves a wider mark and pushes snow towards the sliding side. The two ski tracks draw together as the rider turns across the slope.

## Prove it

Compare both directions on skis and a board. Test flight gaps and the particle limit. Inspect hard turns on the mountain.

## Done

bc9e4d5d. 79 resort tests. Five silent Metal playtests included a hard turn on each sport, three gates clear in powder and four contest landings. Web and signed Mac builds, pictures, lints and demo passed. Full suite stops at dogfight.
