title: Hear a racer pass and a guide party follow
area: world
rank: 81
size: 2h
state: done
needs: alpine-input
skills: rust, sound
files: core/crates/guns-app/src/wheels/winter/sound.rs core/crates/guns-app/src/wheels/winter/tests.rs core/crates/guns-audio/src/snow.rs core/crates/guns-audio/src/heard.rs core/crates/guns-audio/tests/sound.rs core/crates/guns-audio/examples/hear.rs apps/web/test-alpine.mjs tools/qa/alpine-input.mjs docs/game/alyeska.md
---
## Why

Only the player leaves a sound on snow. An overtaking board and a party following behind have no audible position.

## Good looks like

Let the player hear contact, flight and touchdown from either side. Keep the player's own feedback separate. Preserve silent practice, replay and split play.

## Prove it

Check a passing rider, take-off, a guide party, stereo energy, sample rates, pause and a silent browser journey.

## Done

2d27a0c7. 54 winter tests, 40 audio and worklet tests and old capture replay passed. Four silent Metal journeys checked both guide channels, four nearby board landings, a wing race, lift silence and a throttle press during a stall. Mac Release package and signature verified. Lints and demo passed. Full tests stopped at the existing dogfight target.
