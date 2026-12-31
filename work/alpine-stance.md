title: Read both feet and the rider's balance in the snowboard chase
area: people
rank: 94
size: 2h
state: done
needs: alpine-boot-fit
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/balance.rs core/crates/guns-app/src/wheels/winter/start_camera.rs docs/game/alyeska-art.md tools/qa/alpine-art.py apps/web/index.html
---
## Why

In the turn at tick 980, the board points down the lens. One glove disappears against the trousers, the other behind the jacket. The two boots look like one. The cuff fit passed but the picture failed.

## Good looks like

At playing size recognise a person steering a snowboard. See a continuous length of deck, a convincing weight shift between the feet and arms balancing the turn. Keep the line to the lip clear in solo and split screen, with no camera cut at the reversal. Keep the phone speed controls legible against snow and trees. Inspect the entire picture before checking individual joints.

## Prove it

Check the failed frame, the other edge, the lead-in, the transition and landing in motion. Measure projected separation from the actual game camera in both stances. Keep the earlier contact and arm checks, compare the ski and flight views and exercise the complete run.

## Done

Viewed the full 1080p shot first, then the three turns and the 330 point nose 180 through the landing in both cameras. At tick 980 the board spans 71 percent of rider height against 39 before. Both legs lead to separate boots and the hands balance the turn. The near glove can disappear behind the knee during a tight spinning grab. The old chase failed the new projection test. All 18 regular and goofy samples passed at 92f5dbeb0. All 172 contact samples matched the earlier carve. Inspected both phone orientations, the clear and snowy split views and the next lip. One touch startup timed out. The retry passed. The three short Metal browser samples averaged 60 fps. The 838 library tests, lint, demo, seven flight picture comparisons, signed Mac and unsigned TV builds passed. The full gate still fails the two existing dogfight tests.
