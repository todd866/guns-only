title: Choose a grab and see it through to landing
area: world
rank: 81
size: 2h
state: done
needs: alpine-regulars
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/park.rs core/crates/guns-app/src/wheels/winter/tests.rs core/crates/guns-app/src/wheels/winter/view.rs apps/web/test-alpine.mjs tools/qa/alpine-grabs.mjs docs/game/alyeska.md
---
## Why

The park gives every rider one grab. Each jump should give players a choice they can see on their equipment and on their scorecard.

## Good looks like

Pick a grip on the approach. Make the rider reach for the right edge and release before landing. Longer holds earn more without changing the spin chain.

## Prove it

Check hand contact in both stances, old and new scores, cancellation and a full four jump contest on snow.

## Done

Game 4ff47d7e, tests 3ae9ed27. 58 winter tests passed. Silent Metal runs showed opposite tip reaches and a tucked tail grab, two 550 to 200 wins and a tie with the stake returned. Phone and laptop cards fit. Mac Release package and signature verified. Lints and demo passed. Two existing dogfight failures remain.
