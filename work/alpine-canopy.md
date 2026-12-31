title: Read a passing gust across the wing and see the pilot pull into a turn
area: world
rank: 90
size: 2h
state: done
needs: alpine-impact
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/ tools/qa/alpine-descent.mjs
---
## Why

All sixteen cells share a pressure reading at ski level. Both hands wait for the bank angle before steering. A gust or quick reversal is hard to read.

## Good looks like

Read the flow across the span. Show the unloaded side soften and recover, with the pilot pulling a toggle before the bank builds. Keep the landing forecast, cable ride and other seat consistent.

## Prove it

Exercise crosswind, a reversal, a deep brake and a recovery. Inspect the canopy on the launch, over the valley and on approach. Finish the stunt course, land and ride the lift.

## Done

Runtime 0fd2e954. 97 winter tests and 4 snow sound tests passed. Silent Metal runs covered storm steering, flare and release, Skyline 8 of 9 with 130 m cable and landing 8.1 m from centre, open flight and helmet final. Race missed its timing under load and passed on unchanged retry with 15 credits won. Web entry, Mac package and signature, lints, demo and pictures passed. Full suite retains the two known dogfight failures.
