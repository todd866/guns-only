title: Hear a sliding edge break loose on hard snow
area: world
rank: 80
size: 2h
state: done
needs: alpine-glide
skills: rust
files: core/crates/guns-flight/src/snow.rs core/crates/guns-audio/src/heard.rs core/crates/guns-audio/src/snow.rs core/crates/guns-audio/tests/sound.rs core/crates/guns-app/src/wheels/winter/sound.rs core/crates/guns-app/src/wheels/winter/tests.rs docs/game/alyeska.md apps/web/test-alpine.mjs tools/qa/alpine-slide.mjs
---
## Why

Two turns with equal pressure sound identical even when one rider is skidding across the fall line.

## Good looks like

The chatter of a sliding edge rises with lost grip and fades on powder or take-off. Skis and boards sound different.

## Prove it

Compare matched turns and sliding stops, render at three rates and run a silent park lap.

## Done

e36e237e. 77 resort tests, 16 physics tests and three audio tests passed. Silent Metal hard turns measured zero straight then 0.62 on skis and 0.41 on the board. Free lap and contest returned by lift. Web and signed Mac builds verified. Lints and demo passed. Full suite stops at dogfight.
