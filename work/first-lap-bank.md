title: The first lap with keys was steeper than the card allows
area: teaching
rank: 640
size: 2h
state: done
needs:
skills: rust, flying
files: core/crates/guns-app/src/flight/trainer.rs core/crates/guns-app/src/mission/closed.rs core/crates/guns-app/tests/closed.rs
---
## Why

In the laps of the runway a beginner at the keyboard is judged on his bank in the last turn: 45 degrees and no more. The first lap comes out
steeper than the two after it, by luck of the moment he begins.

## What was found

Twelve starts a sixtieth of a second apart gave 42 to 50 degrees in the first lap and 41 to 45 in the others. The test asks for less than 48 in each lap
and used to hold because its one start was a good one. It stays as it is.
Mended by putting a small error of width right on the way down, as anybody would. Whoever pulls far too tight still pays for it.
The first pull-up begins about 80 feet lower than the second and 6 knots slower, and he comes out 0.14 miles closer to the runway: so the last turn has to be tighter.

## Good looks like

The first lap is as wide as the others for whoever flies it alike, from any start. The lesson, the card's numbers and the trainer's flight stay as they are.

## Prove it

Twelve starts a sixtieth of a second apart with keys: 42 to 43 degrees in every lap. `tests/closed.rs` passes unchanged.
