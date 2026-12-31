title: Fly a folding drone wing from the summit and land on skis
area: world
rank: 105
size: 3h
state: done
needs: alpine-edge-light
skills: rust, art, flight
files: core/crates/guns-app/src/wheels/winter/powered.rs core/crates/guns-app/src/wheels/winter/powered/course.rs core/crates/guns-app/src/wheels/winter/athlete/duct.rs core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/view/powered.rs core/crates/guns-app/src/wheels/winter/view/start.rs core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/economy.rs core/crates/guns-app/src/wheels/winter/sound.rs core/crates/guns-app/src/wheels/winter/traffic.rs core/crates/guns-app/src/app.rs apps/web/main.js core/crates/guns-tools/src/drive.rs core/crates/guns-tools/src/drive/summit.txt core/crates/guns-app/src/wheels/winter/village.rs core/crates/guns-app/src/wheels/winter/village/fans.rs core/crates/guns-render/src/alpine.rs core/crates/guns-render/src/shaders/alpine.wgsl docs/game/alyeska.md docs/game/alyeska-art.md apps/web/test-alpine.mjs tools/qa/alpine-powered.mjs tools/qa/summit-storm.txt
---
## Why

Take the fast line to town with a pair of electric fans. The rider flies face down under a rigid wing. The last gate sets up the change of stance. Pull up to slow down, land on skis and carve the last stretch through the finish.

## Good looks like

Launch from the summit. Bank through a line of rings in the mountain wind. Trade height for speed and choose where to spend a limited boost. Feel the fans spin up and wind down. See the skis come underneath before touching snow. Keep the clock and both players in the same world through the entire run. Leave Skyline and free speed-wing flight available.

## Prove it

Play the course with keyboard and pad in both weathers. Show an actual clean flight through the gates and a scored ski finish. Exercise early ground contact, boost depletion, restart and two different riders at once. Check chase and first person. Capture the approach, fold, touchdown and ride away from live simulation. Measure performance and run the winter and renderer tests, builds and tools/gate.

## Done

The clear replay at 7318a4f22 flew through all 11 gates, switched to skis at tick 8526 and finished at 10071. The snowy run touched down at 8728 and finished at 10986 after levelling the wing. Both paid 45 credits once after a 15 credit ticket. The fold, fan lights and free heels read from the rear and the blue lane stays visible through touchdown. The ski runout still looks stiff from behind. Checked keys, pad, remote mapping, touch, two panes and the failure and retry paths. Two short warmed Metal browser samples averaged 59.96 and 60.00 fps at 1366 by 768. The signed Mac and unsigned TV packages passed local checks. All 837 app, audio, flight and renderer tests passed along with lint, demo and seven flight frame comparisons. The full gate still reports the two dogfight failures from the baseline.
