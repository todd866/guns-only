title: Slide out a missed landing and get up on the runout
area: world
rank: 81
size: 2h
state: done
needs: alpine-switch
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/park.rs core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/sound.rs core/crates/guns-app/src/wheels/winter/tests.rs tools/qa/alpine-grabs.mjs apps/web/test-alpine.mjs docs/game/alyeska.md
---
## Why

A bad landing freezes the skier. The checkpoint can send the player back over a jump already judged.

## Good looks like

The rider sheds speed and kicks up snow, then gets back up on a clear landing. A fall costs time, ends the chain and cannot be scored twice.

## Prove it

Miss a real jump on both kinds of equipment. Check contact, sound, recovery, rival and payment through the rest of the lap.

## Done

f8bb7ae6. 73 winter tests. Four silent Metal journeys. Both sports slid through the snow and stood on the landing, then won 300 to 200. Heard one nearby landing after a fall and four in close company. Populated lap measured 60 fps. Web and signed Mac builds passed. Lints, demo and pictures passed. Full gate stops at dogfight as before.
