title: Wind up at a park lip and spot the landing
area: world
rank: 98
size: 3h
state: done
needs: alpine-chairmates
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-tools/src/drive.rs tools/qa/alpine-grabs.mjs docs/game/alyeska.md
---
## Why

Starting a turn just before a jump steers the rider away from the landing. The helmet and shoulders whip each time the bindings swing past sideways. A first-jump 540 is out of reach on a board.

## Good looks like

Give a rider on the marked face a short window to set a spin without changing course. Existing carves, bypasses and airborne controls keep working. Let the head and shoulders lead and settle into the landing stance without coming round every half turn. The release guide and the judges should agree.

## Prove it

Compare forward and switch starts, both spin directions, grabs, late corrections, clean landings and misses. Ride a scored line on both kinds of gear. Check the animation in motion, both players, the silent sound graph and the lift return.

## Done

2147e01c. Passed 148 winter, 20 snow and 7 alpine checks, workspace lints, web and signed Mac builds, package and signature checks. Inspected 57 winter stills against 55 before. Saw shoulders load over the same line, the 360 forecast stay visible and the rider open into switch. Checked 248 frames of motion with snow contact assertions. In silent Chromium on Apple Metal, both paid 540 grabs scored 690 then 1090 with no falls. Both linked lines earned 1870. A sideways first jump scored zero and the rider recovered for 300. Checked all five payouts and lift returns, helmet and chase views, phone and laptop scorecards under both colour preferences. Steady 1366 by 768 sample averaged 60 fps. Gate pictures, demo and lints passed. Full gate repeated the prior dogfight failures scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
