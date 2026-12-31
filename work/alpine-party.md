title: Let each guide client ski their own turns
area: world
rank: 80
size: 2h
state: done
branch: job/alpine-party
needs: alpine-receipt
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/clients.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/economy.rs core/crates/guns-app/src/wheels/winter/tests.rs core/crates/guns-app/src/wheels/winter/mod.rs apps/web/test-alpine.mjs
---
## Why

Clients copy the guide's stance and slide across the snow when stopped. Players cannot tell where their speed commits the party to the cliff.

## Good looks like

Each guest carves and lands independently. The party stops with the guide. A visible approach and a clear speed check give players time to earn the bonus or turn it down.

## Prove it

Check guest motion and a stopped party. Replay the safe line, a claim and the bonus. Inspect the guide journey in the browser.

## Done

2f2459a9. All 34 winter tests and app lints passed. Web and Mac built, package and signature verified. Silent Metal browser runs finished with 25 credits after the fall, 390 after slowing down, and 175 plus a redeemed pass on a normal shift. Inspected both guests in portrait and laptop captures. Before the camera adjustment the full gate passed lints and demo with the same two dogfight test failures.
