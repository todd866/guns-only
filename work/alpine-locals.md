title: Ride and score against three local park regulars
area: world
rank: 81
size: 2h
state: done
branch: job/alpine-locals
needs: alpine-kickers
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/park.rs core/crates/guns-app/src/wheels/winter/economy.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/tests.rs apps/web/test-alpine.mjs
---
## Why

Three opponents perform the same animation and post scores that do not match their tricks.

## Good looks like

Each local rides a recognisable line. Both riders use the same snow physics and judging. Wagers follow the two actual scorecards.

## Prove it

Test all three locals on both sports and weathers. Compare a win, a loss and a draw, and check the lift return.

## Done

b5b44531. All 45 winter tests passed, including three opponents in both lanes, both weathers and both sports. Silent browser win, loss and draw each verified both wallets and the lift return. Inspected scorecards at 390 and 1366 in light and dark settings. Mac Release package and signature verified. Lints and demo passed. Full tests stopped at the same two baseline dogfight failures.
