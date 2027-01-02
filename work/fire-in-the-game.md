title: A shed burns beside the road
area: world
rank: 40
size: 1h
state: done
needs: fire-core
skills: rust
files: core/crates/guns-app/src/blaze/mod.rs core/crates/guns-app/src/blaze/tests.rs core/crates/guns-tools/src/fire.rs core/crates/guns-render/src/life/blaze.rs
---
## Why
The engine, the drones and the aircraft are built side by side. They need the same fire in the same place from
the first day, or nobody can ever fight it together.

## Good looks like
- `App::blaze` holds one `Blaze`: where it burns (`Site`), the fire, the water in the air, and what came of it
  (`outcome`). The game moves it on by one tick after everybody has had their turn, so water poured in a tick
  flies in the same one.
- `Life::show_fire` is the only thing that draws it. Today that is puffs, as a stand-in; whoever makes it look
  like fire changes that file and nobody who calls it.
- `blaze/engine.rs`, `blaze/drones.rs` and `blaze/air.rs` wait for the three ways.

## Prove it
- `cargo test --locked --profile quick -p guns-app --lib blaze::`: a shed that nobody helps is lost after six
  minutes; with one hose from the first moment nearly all of it stands.
- `guns fire OUT 1280x720 mac` draws it from the road and from close by at five moments.
