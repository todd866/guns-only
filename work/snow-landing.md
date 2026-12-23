title: Land in loose snow, ahead of your own cloud
area: helicopters
rank: 190
size: 3h
state: done
needs:
skills: rust, words
files: core/crates/guns-app/src/scene/snow.rs, core/crates/guns-app/src/helo.rs, core/crates/guns-render/src/lib.rs
branch: native-snow
---
## Why

A helicopter makes its own weather. Keep moving and it stays behind; slow down and it catches you.

## Good looks like

Two to three minutes, three clearings, one thumb. Look once, come down without stopping, touch as the snow arrives, sit still, straight up, and on. Going round is one press, costs nothing and is never remarked on. Nobody can crash it or be stuck in it.

## Prove it

`cargo test -p guns-app --test snow -- --nocapture`, and the pictures of `guns helo scene snow`.
