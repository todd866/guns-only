title: Keep the gloves clear of the knees through Indy and double grabs
area: world
rank: 98
size: 3h
state: done
needs: alpine-lookthrough
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/athlete/ core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-tools/src/drive.rs docs/game/alyeska.md
---
## Why

A palm can be inside the helmet frame and still disappear behind a knee. The switch double hides both gloves and makes the skis look joined to the rider's legs. On an Indy, the rider's grabbing arm can disappear behind the rear boot.

## Good looks like

See the hands closing on the equipment through a turn. Keep the joints moving smoothly, both feet in their bindings, and the skier looking downhill. Leave the score, contact points, and the view of the other player intact.

## Prove it

Check what lies between the eye and the gloves, including both riders, forward and switch, wide and narrow. Compare turns and releases in motion. Check a complete judged line in each sport, the lift and the cost per frame.

## Done

eb9465f4 game and 12575be9 tests. Both stances, three lens shapes and three edge settings over a full turn. Across 1944 glove silhouettes, legs and gear hid more than half in 64 of 648 Indy samples, down from 262, and 132 of 1296 double grab samples, down from 336. A knee can still pass a glove. In the 120 Hz runs from both stances the obstruction lasted at most 0.10 s at full grip. Checked the boots, elbows, palms and sightlines. Inspected 38 stills and the 288 frame reel. A board nose reached the score display in an earlier pass, now it sweeps across below it. All 59 other resort stills matched. 151 winter, 20 snow and 7 alpine render tests passed. Silent web contests on Apple Metal at 1366 by 768 and 390 by 844 finished the linked line on skis and board at 1870 each with no falls. Mixed grabs scored 1090 each on the wide view. Checked both light and dark scorecards, balances, lift and return. Steady sample 60 fps and 18.3 ms at the 95th percentile. Web and Mac builds, signature and 63 package files passed. Lints, demo, pictures and size check passed after setting aside a stale timing script in one test checkout. Full tests and separate dogfight rerun repeat the existing scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot failures.
