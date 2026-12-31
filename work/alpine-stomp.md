title: Ride out a late flip on the tips or tails
area: world
rank: 98
size: 3h
state: done
needs: alpine-knuckles
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/athlete/ core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/park/ core/crates/guns-app/src/wheels/winter/park.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-tools/src/drive.rs docs/game/alyeska.md tools/qa/alpine-grabs.mjs
---
## Why

A flip can land a little short and still score. At touchdown the rider loses the last of the pitch in one tick. A close save should look and feel different from a flip that opened early.

## Good looks like

See one end touch, the legs yield as the other end comes down and the arms help recover balance. Keep the same judgement, controls, boots and bindings, fall sequence and level helmet horizon in each seat.

## Prove it

Measure a late save through the last frames in the air, first contact and recovery in both directions and both stances. Compare a clean opening and a missed flip. Inspect the motion. Play a judged contest to the chair.

## Done

Game 13e0de1f, tests 562fe7ba. Across 48 late flips on both seats, including switch and half turns, the greatest step at contact was 6.9 cm relative to travel. On the straight ski front flip the tip went from 78 to 1.9 cm and the head from 42 to 4.9 cm. The tails touch first, the legs bend and the arms rise as the other end comes down. The lead glove changes sides and the poles move with the grips in helmet view. Checked the 40 fps replay, individual steps around landing, the missed landing and the helmet views. Passed 20 snow, 7 rendering and 154 winter tests, lints, demo, pictures and the Mac release build with signature and 63 packaged files. Six silent hardware browser contests through payment and the lift. Scored 850 on each late flip run, 300 after falling and 1450 with a double. Inspected phone and laptop scorecards in light and dark. The wider test run still fails the two existing dogfight checks scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
