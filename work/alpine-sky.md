title: Fly a speed wing race against the locals
area: world
rank: 81
size: 2h
state: done
branch: job/alpine-sky
needs: alpine-slalom
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/park.rs core/crates/guns-app/src/wheels/winter/economy.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/wing.rs core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/traverse.rs core/crates/guns-app/src/wheels/winter/tests.rs apps/web/test-alpine.mjs
---
## Why

The wing opponent skis along a fixed path. A posted time can pay a skier who never deployed a canopy.

## Good looks like

Fly alongside a distinct local pilot. Both need real flight and a settled landing to win. Keep the park landing marks and judge flight separately from tricks and gates.

## Prove it

Exercise the races on each course, the flight requirement, the payout and the return trip.

## Done

Game 702df814, tests 23f28eeb. All 50 winter tests including 60 pilot combinations passed. Silent web speed wing win and loss paid after landing and both returned by lift. Checked light and dark renders at 390 and 1366. Mac Release package and signature verified. Lints and demo passed. Full tests stopped at the same two baseline dogfight failures.
