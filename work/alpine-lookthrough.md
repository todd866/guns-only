title: Keep the grab and the landing in view through a park spin
area: world
rank: 98
size: 3h
state: done
needs: alpine-windup
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-tools/src/drive.rs apps/web/test-alpine.mjs tools/qa/alpine-grabs.mjs docs/game/alyeska.md
---
## Why

Halfway through a spin the reaching glove goes behind the helmet camera. In switch a tip or tail grab can disappear for the whole trick. A pole can sweep across the middle of the view.

## Good looks like

Keep a steady view down the hill, let the rider look down at the grab and ease back to the landing. Show the glove meeting the right part of the ski or board as the equipment comes round. Keep the real limb lengths, other player and trick timing intact.

## Prove it

Check both stances on skis and board, both sides, grabs and releases at speed. Inspect phone, split and wide views. Play full silent contests through the lift and check the scores and the time per frame.

## Done

e4a017d7 game and 30e3ea9c capture checks. 150 winter, 20 snow, 7 alpine tests passed, along with lints, demo, picture checks, web and signed Mac builds and package checks. The old fixture turned two riders under a single still camera. Kept its fixed view and arm and grip checks, added each rider's live camera and 15,120 projected contacts with binding and limb checks. Compared 59 resort stills against 57 before. Knees tuck over the heel edge. Inspected 48 split-width frames and the 256-frame helmet reel. The hand stays with the nose, tail or ski tip and the free pole clears the landing. The knees can obscure an Indy or double glove. Full-page captures delayed input, so the test copies frames on the jump and saves them after scoring. Silent Chromium on Apple Metal at 1366 by 768 and 390 by 844 gave 690 for the first 540, 1090 overall and zero falls for both sports. Checked payouts, chair returns, light and dark scorecards, both 1870-point linked lines and a wing landing outside the ring. Steady wide sample 60 fps, 95th percentile frame 18.2 ms. Full gate repeated the two prior dogfight failures scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
