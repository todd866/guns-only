title: Guide visitors, work a shift and land a park line
area: world
rank: 66
size: 4h
state: done
branch: job/alpine-polish
needs:
skills: rust, flight
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-render/src/ core/crates/guns-app/src/app.rs core/crates/guns-app/src/sound.rs core/crates/guns-audio/src/synth.rs core/crates/guns-tools/src/drive.rs docs/game/alyeska.md
---
## Why

A rider should see where the next jump leads, feel a landing and want another lap.

## Good looks like

Recognisable slopes, expressive turns and tricks, readable split views and clean sound on snow and in flight.

## Prove it

Replay park and wing sessions, compare frames, check desktop and small displays, and run the snow and road tests.

## Done

On bb59d4a7 all 14 resort tests passed, including 100 guide bookings and a timed flip. The snow suite passed all 16 tests. Inspected the park, lift country, wing, split views, six transport and guide activities, cliff fall and claim. The party stays visible behind the guide and the side view follows the fall. A silent browser run on Apple Metal at 1280 by 720 saved the one-star review and 25 credits through reload. Verified the Mac release package and signature. The content gate and targeted lints passed. The full gate on 4723add0 passed lints and demo but reproduced two baseline dogfight failures, scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot. No television hardware test.
