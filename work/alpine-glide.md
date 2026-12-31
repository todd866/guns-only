title: See where the speed wing will touch snow
area: world
rank: 80
size: 2h
state: done
needs: alpine-recovery
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/wing.rs core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/tests.rs docs/game/alyeska.md apps/web/test-alpine.mjs tools/qa/alpine-final.mjs
---
## Why

Clearance and sink rate alone cannot tell a pilot whether the wing will reach the meadow or when to flare over a changing slope.

## Good looks like

A pilot in either pane can see the predicted touchdown if they release the controls. The cue follows the actual snow and updates after a turn or flare. The flight itself and the wager are unchanged.

## Prove it

Compare the estimate to real contact. Fly through approach, flare, rollout and lift in helmet and chase views.

## Done

fba6c3a3. 76 winter tests. Contact matched on the exact tick with and without crosswind. Four silent Metal journeys included a phone helmet approach, a chase landing four metres from centre and both race outcomes. Brackets visible through flare. Web and signed Mac builds passed. Lints, demo and picture pairs passed. Full suite stops at the known dogfight failures.
