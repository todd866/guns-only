title: Pick up and deliver a cat skiing party
area: world
rank: 81
size: 2h
state: done
branch: job/alpine-shuttle
needs: alpine-landing
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/motor.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/economy.rs core/crates/guns-app/src/wheels/winter/sound.rs core/crates/guns-app/src/wheels/winter/tests.rs apps/web/test-alpine.mjs
---
## Why

The bus pays even when it drives straight past the skiers.

## Good looks like

Brake at marked stops, collect a party and deliver it to the top. Recover missed stops in reverse.

## Prove it

Drive all routes and verify a paid shuttle and free descent.

## Done

2203c58d game, 845839a7 tests. 41 winter tests passed, including all five routes in both weathers and missed pickup recovery. Silent web sled, groomer and shuttle trips paid 30, 45 and 60 credits and redeemed each ride. Inspected 390 and 1366 captures in both appearance settings. Mac Release package and signature verified. Lints and demo passed. Full suite stopped in dogfight. Worker privacy check passed on rerun after a test record correction.
