title: Land one tracked rover with a driver and a gunner
area: world
rank: 97
size: 1h
state: underway
needs: shared-cut
skills: rust
files: core/crates/guns-render/src/land/mod.rs core/crates/guns-render/src/land/clear.rs core/crates/guns-render/src/land/plants.rs tools/check-couch core/lean/Marines.lean core/lean/vectors/marines.txt apps/apple/Shared/Game.swift apps/apple/Shared/Log.swift core/crates/guns-ffi/src/abi.rs core/crates/guns-ffi/include/guns.h core/crates/guns-ffi/src/lib.rs core/crates/guns-ffi/tests/header.rs core/crates/guns-app/src/app.rs core/crates/guns-app/src/menu.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/src/wheels/page.rs core/crates/guns-app/src/wheels/together.rs core/crates/guns-app/src/wheels/marines.rs core/crates/guns-app/tests/front.rs core/crates/guns-life/src/picture.rs core/crates/guns-models/src/living/mod.rs core/crates/guns-models/src/living/lander.rs core/crates/guns-models/src/living/moraine.rs core/crates/guns-tools/src/drive.rs
branch: integration/rally-device
---

## Why

A pair on the couch wants to drive and operate the turret of one tank.
The tracked chassis had no body, crew or place to go.

## Good looks like

Leave a landing craft with robot Marines, defeat robot tanks and drones
and capture the settlement. Either walker can invite a gunner. Solo can
aim with the other stick or let the sight follow the nearest robot.

## Prove it

Exercise both seats from the base, return to the same walkers, drive the
mission on the loaded terrain and inspect both cameras.
