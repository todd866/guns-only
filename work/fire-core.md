title: One fire, for the engine, the drones and the aircraft
area: world
rank: 40
size: 3h
state: done
needs:
skills: rust
files: core/crates/guns-life/src/fire/mod.rs core/crates/guns-life/src/fire/site.rs core/crates/guns-life/src/fire/water.rs core/crates/guns-life/src/fire/look.rs core/crates/guns-life/src/fire/tests.rs
---
## Why
Fighting a fire is fun when the fire answers: it climbs, runs with the wind, hides in the coals and freezes
your own water under your wheels. If the engine, the drones and the aircraft each had a fire of their own,
two people on one sofa could not fight the same one.

## Good looks like
`guns-life/src/fire/` holds the fire and the water, without pictures, sound or controls:

- `Fire::new(seed, air, tuning)`, then `house(..)` or `hillside(..)`, `ignite(..)`, and `step()` once a tick.
- `Spray` carries water from a hose, a roof cannon, a drone's bag, a bucket or a tank. `Jet::aim` says where to
  point so that it lands on a place; `Jet::push` is what it does to whoever holds it.
- `slip` for wheels on frozen water, `updraught` for whatever flies over it, `heat_at` for whoever stands near.
- `flames`, `puffs`, `glows`, `patches` and `Yard::squares` are for the picture, and only read.
- `Tuning` makes it easier for a small child. Nobody changes the numbers inside for one activity alone.

## Prove it
`cargo test --locked --profile quick -p guns-life --lib fire::`

- A shed left alone is three quarters gone after five minutes. One person with a hose, 45 s late, has every
  flame down after about four minutes and loses 15 %. The same hose at the tips of the flames loses 39 %.
- Coals that were only splashed come back; soaked ones do not.
- On brush it goes 0.65 m/s on the level in still air, 1.15 up 15 degrees or before a wind of 6 m/s.
- It burns the same twice, and looking at it changes nothing.
- 1,600 squares of hillside with 273 of them burning cost 2.6 microseconds a tick on a laptop.

The times and the litres are judged by play, not measured at a real fire.
