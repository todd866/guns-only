title: See the working edges and hands from the rider's eye
area: world
rank: 81
size: 2h
state: done
needs: alpine-grabs
skills: rust, web
files: core/crates/guns-app/src/app.rs core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/tests.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/wing.rs apps/web/test-alpine.mjs docs/game/alyeska.md
---
## Why

The rider disappears from their own view. The hill has no visible reference for where the skis, board or brake hands are going.

## Good looks like

See equipment and hands respond to real turns, compression and take-off. Keep the line ahead visible and the other player's view independent.

## Prove it

Check sightlines on different slopes, seats and screens. Ride on skis, board and wing, return on the lift and inspect the pictures.

## Done

34d9c4d7. 63 winter tests passed. Four silent Metal journeys showed both grips in flight, a ski tip and board nose grab, and a phone view change without reset. The same corner opened help back on the road. Laptop and phone instruments fit. Mac Release package and signature verified. Lints and demo passed. Two existing dogfight failures remain.
