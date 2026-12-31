title: Fly a whole charter with both thumbs and see the rotor and tail
area: people
rank: 93
size: 2h
state: done
needs: alpine-charter-camera
skills: rust, art, web
files: core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/view/start.rs core/crates/guns-app/src/wheels/winter/view/deck.rs core/crates/guns-app/src/wheels/winter/start_camera.rs core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/motor.rs core/crates/guns-app/src/wheels/winter/economy.rs apps/web/controls.js apps/web/test-alpine.mjs core/crates/guns-app/src/app.rs core/crates/guns-core/src/input.rs core/crates/guns-web/src/lib.rs tools/qa/alpine-charter.mjs tools/qa/alpine-input.test.mjs docs/game/alyeska.md
---
## Why

The narrow preview cuts off the tail. A second thumb touching the offer while the first flies silently loses the tap. The buttons say speed even though the pilot changes height.

## Good looks like

Keep the aircraft inside the frame at the start and turn into the chase without a cut. Show height controls for pilots and none for passengers. Let a pilot accept an offer without lifting the steering thumb. A drag, cancellation or third contact should never book a tip. Keep each crew distinct on a shared screen. Rest the skids on a level departure deck with steel supports that follow the slope.

## Prove it

Use touch input alone from the start through a fully tipped landing to skiing. Check the receipt, both passengers, the view on narrow and wide screens and two pilots using the same pad. Check that a second touch outside the offer cannot reset, start or jump. Run the picture, controller, packaging and game checks.

## Done

90ebf7138. Flew from the charter link with one thumb held throughout three offers, then landed 1.5 m off centre and watched two guests leave. The wallet went from 120 to 415 with one job and one pass. The ski run consumed just the pass. The keyboard flight landed 0.7 m off centre. All eight silent browser journeys passed on Metal, including hover recovery, the 75 credit crash and the passenger fare. Reviewed narrow and wide light and dark captures and two-pad software renders. One crew per view, both rotors and tails in frame, level deck on braced supports. Touch was emulated. The two paid flights had a 60 fps median, with gaps as long as 1.1 s on the separate recovery and crash cases. All 13 input tests and 922 library tests passed, including 339 winter tests. Also passed 81 integration tests, lints, demo, seven reference pictures and release package checks on Mac and TV. Full gate still reports the same two unrelated dogfight failures as the earlier build.
