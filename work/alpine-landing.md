title: Fly the final approach on a heli ski job
area: world
rank: 81
size: 2h
state: done
branch: job/alpine-landing
needs: alpine-party
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/motor.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/economy.rs core/crates/guns-app/src/wheels/winter/sound.rs core/crates/guns-app/src/wheels/winter/tests.rs apps/web/test-alpine.mjs
---
## Why

The flight currently snaps every surviving pilot onto the drop and pays even when they miss the pad.

## Good looks like

Line up over a marked pad, control the descent and earn the fare on touchdown. Passengers can still skip the ride and ski down.

## Prove it

Play a clean charter, a missed approach, a hard landing and the included ride. Check pilot controls and rotor audio in the browser.

## Done

9fac9e94. All 38 winter tests passed on the worker. Silent headless web pilot recovery, maximum tips, hard landing and passenger journeys passed with balances 200, 415, 45 and 70. Inspected 390 and 1366 captures in both appearance settings. Web and Mac Release built, checked package and codesign. Local gate, worker lints and demo passed. Full tests stopped at two dogfight failures reproduced on baseline.
