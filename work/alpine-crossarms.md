title: Keep chair sway and roller sounds on the rope at low frame rates
area: world
rank: 91
size: 2h
state: done
needs: alpine-suspension
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-audio/src/ core/crates/guns-audio/tests/sound.rs apps/web/test-alpine.mjs tools/qa/alpine-lift.mjs
---
## Why

A frame can skip all three short contacts at a tower. Chairs and riders pass rigidly through the change in cable direction.

## Good looks like

A chair rocks under its grip through the tower and settles between spans. Audio reproduces three distinct wheel contacts even with sparse pictures.

## Prove it

Check both lanes, shared chair, waveform timing at several device and picture rates, lift return and park playtests.

## Done

Runtime ad2002ba passed 102 winter tests and 7 snow audio tests including measured roller triplets at sparse picture rates. Web and signed Mac builds, lints, demo and render comparison passed. Hardware park and public runs returned via lift with slow pictures. Slalom cleared three gates and returned on retry, 10.49 fps under load. Full suite retains two existing dogfight failures.
