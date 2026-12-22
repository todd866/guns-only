title: Take off, and come back round the circuit to land
area: missions
rank: 0
size: 3h
state: underway
needs:
skills: rust, flight
files: core/crates/guns-app/src/circuit.rs core/crates/guns-app/src/runway.rs core/crates/guns-app/src/flight.rs core/crates/guns-app/src/hands.rs core/crates/guns-app/src/hud.rs
branch: native-landing
---
## Why

Every chapter begins on a runway and most end on one.

## Good looks like

Take-off, overhead break, landing and a graded touchdown, with help through the hands and the display that can be switched off.

## Prove it

`cargo test -p guns-app --test landing`, and pictures of each part.
