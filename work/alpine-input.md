title: Keep rapid keyboard and touch actions in order at Alyeska
area: world
rank: 81
size: 2h
state: done
needs: alpine-mesh
skills: rust, web
files: core/crates/guns-app/src/app.rs core/crates/guns-app/src/clock.rs tools/qa/alpine-input.test.mjs apps/web/controls.js apps/web/main.js apps/web/test-alpine.mjs core/crates/guns-web/src/lib.rs tools/qa/alpine-input.mjs
---
## Why

A slow display combines two direction presses and loses the first tap location. A guide can end up buying the wrong activity after a shift.

## Good looks like

Read short actions in order before drawing. Keep held steering, pause, exit, split controls and ordinary driving intact.

## Prove it

Start a paid run with several actions inside one frame. Verify touch positions and wallet, and complete the guide to snowboard journey.

## Done

Web 63894d7f and QA 31bfe784. Apple Metal silent tests passed. Four touch taps paid one ticket and stake, rapid guide controls paid and rated Kit then redeemed the free ride. 59.9 to 60.1 FPS during the guide run. Sled accelerated to 0.775 m/s and returned to idle across a 310 ms stall. Three controls tests, 55 clock and winter tests, web and workspace lints, demo and budgets passed. Full suite stopped at the existing dogfight target.
