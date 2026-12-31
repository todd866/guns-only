title: Ride the Refinery Park box line on a board or skis
area: world
rank: 98
size: 3h
state: done
needs: alpine-luff
skills: rust, flight, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-tools/src/drive.rs tools/qa/alpine-boxes.mjs tools/qa/alpine-lift.mjs apps/web/test-alpine.mjs docs/game/alyeska.md
---
## Why

The park rewards time in the air. Give both riders a reason to play on the snow between jumps too.

## Good looks like

Take a dedicated line beside the four kickers. Ride onto the deck, balance through a slide, press the nose or tail and pop off. Feet stay on the equipment. Lose the edge and miss the score. Both players can ride at once and keep their own scores. Keep the jump event intact.

## Prove it

Play from tickets to the lift. Check both sports, both stances, failed attempts and two players. Inspect the contact points, sound signals, first person view and result in a narrow pane as well as a full picture.

## Done

Runtime e6e40da9. Two players can slide in parallel, press either end, transfer, recover from a slip and pop into a 180. A rider who lands back on a box has one score to collect on snow. Inspected 35 new pictures and six seconds of motion. The uphill ends rise while the downhill ends stay on the deck in a nose press. The hips and hands change sides with the load, boots stay on, and the camera returns behind the rider after take-off. Of 59 existing resort pictures only the three run selectors changed. The 171 resort, 20 snow and 7 alpine renderer checks passed, including a remote transfer, split play, switch, both lanes and weather settings. Silent browser trips from ticket to chair on board and skis scored 1021 and 1017 and each paid 29 credits once. Checked both appearances at 390 by 844 and 1366 by 768. The jump contest, ski edge and resize checks passed. Apple Metal averaged 60 pictures a second at 1366 by 768. The web build, signed Mac release and 63 package files passed. Lints, demo and pictures passed. The full gate repeated two earlier dogfight failures, scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
