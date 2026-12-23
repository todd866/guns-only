---
title: The two-seat trainer, inside and out
area: teaching
rank: 189
size: 3h
state: done
needs:
skills: rust, models
files: core/crates/guns-flight/src/trainer/, core/crates/guns-app/src/flight/trainer.rs, core/crates/guns-app/src/craft.rs, core/assets/models/
branch: native-trainer
---
## Why

Flight school is flown in something with no computer: it stalls, it needs trimming, and it lands fast.

## Good looks like

A small supersonic two-seater of our own shape, with the instructor behind. It flies to published figures, shows round dials and no glass, shakes well before it stalls, and costs no more to draw than the jet. Stick, thumb and keys all fly it. Another of its kind can fly beside it.

## Prove it

`cargo test -p guns-flight --test trainer -- --nocapture`, `cargo test -p guns-app --test trainer --test school`, and the pictures of `guns trainer app`.

## Left open

Its sound is still the jet's. Fuel flow at idle and cruise is a quarter low, and how hard the stick is to pull is a guess.
