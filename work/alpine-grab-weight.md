title: Give a park grab weight from take-off to landing
area: people
rank: 89
size: 3h
state: done
needs: alpine-grip-light
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/indy.rs core/crates/guns-app/src/wheels/winter/athlete/helmet.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-tools/src/drive/indy.rs
---
## Why

At 80c90bee the hold reads clearly in a still. At normal speed the rider folds in a few frames, freezes in the tuck for a full turn and barely yields on touchdown. The glove and board checks all pass.

On the first right 540, the head rises 597 mm relative to the boot midpoint between ticks 1347 and 1355. Between ticks 1207 and 1345 the free wrist stays at the same height relative to the shoulder. The hips sink 84 mm along the board normal from contact at 1369 to maximum compression at 1380. Use those readings to explain the picture. Judge the whole run before choosing a new curve.

## Good looks like

See the legs bring the board up, the back hand catch it, the free arm help check the turn and the hips take weight after contact. Follow the shoulder, head and glove through the release. Keep the grip attached through the hold. Let knee and hip movement reflect the impact on the actual slope. Leave a quiet glide after the rebound. Preserve the sightline to the next lip and the 120 Hz trick rules.

## Prove it

Run the Indy film in docs/game/alyeska-art.md. Watch both complete views at playing size with the score covered. Compare the approach, frames 60–65, 65–99, 99–106 and 106–130 with 80c90bee. Measure the neck and hip motion relative to the bindings through the reach, release and compression. Record the peak step, depth and recovery time. Test regular and switch, both riders and all four lips. Check that the held 540 still earns 640, the 20-tick miss still earns 540 and both hit the same snow on tick 1369. Repeat hands, grabs, snowpack and tipski with silent audio and compare the same frames and performance samples.

## Done

Game a591d262. Reviewed two 136-frame Indy sequences and 52 matched views. The glove releases while the knees still hold the board up. Head rise over ticks 1347–1355 fell from 597 to 336 mm. Hips sink 154 mm after contact, up from 84. The rear tuck still looks seated and straight nose grabs hide the hand. The held 540 earned 640 and releasing a tick short earned 540, both landing at 1369. Both browser park runs landed four jumps and won 550–200. The paired helmet approaches measured 60 fps on Metal after an unexplained 5.81 fps run. All 846 library tests, Clippy and six silent browser journeys passed. Two earlier dogfight failures remain in the full checks.
