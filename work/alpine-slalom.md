title: Race local skiers and snowboarders through the gates
area: world
rank: 81
size: 2h
state: done
branch: job/alpine-slalom
needs: alpine-locals
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/park.rs core/crates/guns-app/src/wheels/winter/economy.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/traverse.rs core/crates/guns-app/src/wheels/winter/tests.rs apps/web/test-alpine.mjs
---
## Why

The pace rider crosses the course at constant speed and ignores terrain and gates.

## Good looks like

A local turns through the same gates on the same equipment. Show split times and settle a wager on elapsed time with a visible cost for missing gates.

## Prove it

Race both sports in both weathers on all four courses. Exercise the wager and lift return in the browser.

## Done

3e1c4dcb. All 48 winter tests passed including 96 gate runs and braking after the line. Silent web ski win and snowboard loss cleared all gates at 60 fps and returned on the lift. Inspected results at 390 and 1366 in both appearance settings. Mac Release package and signature verified. Earlier b9d04045 lints and demo passed, full tests stopped at the same two baseline dogfight failures.
