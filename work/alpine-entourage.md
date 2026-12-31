title: Give each guest a way of skiing and a reaction at the cliff
area: people
rank: 103
size: 3h
state: done
needs: alpine-sighting
skills: rust, web
files: apps/web/test-alpine.mjs tools/qa/alpine-party.mjs core/crates/guns-app/src/wheels/winter/clients/shelf.rs core/crates/guns-app/src/wheels/winter/sound.rs core/crates/guns-app/src/wheels/winter/clients.rs core/crates/guns-app/src/wheels/winter/clients/reaction.rs core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/guest.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/economy.rs core/crates/guns-tools/src/drive.rs docs/game/alyeska.md
---
## Why

A guest who promises to pay for a shortcut ought to move like the person who made the offer. See the other guest react too. A missed turn should show a skier losing balance over the lip.

## Good looks like

A nervous skier and an expert hold their skis, arms and weight differently. The lead guest makes a visible pitch and the companion responds. A skier going over the shelf reaches for balance and folds into the snow with both skis attached. Keep the existing booking, marks, credit and review rules.

## Prove it

Check the guest skeletons, replay a booking, inspect the group through a pitch, a jump and a fall, and take both ways through the fork. Check two-player and phone views, settlement, ratings and the next run. Compare the builds and pictures.

## Done

Runtime b8a9af06 and browser checks cb1510d1. Across four jumps, the largest change over one simulation step at take-off or landing dropped from 766 mm to under 5 mm in both seats. Measured the guide’s ski tips, hands, hips and head relative to the rider’s position. The guide earned no trick points.

All 265 focused checks passed. Inspected 45 party pictures and 336 frames of offers, answers and a fall. Kit opens the stance and Jo tucks. The companion responds later. Grant reaches out past the lip and braces a glove above the snow. The rating prompt clears the skis. Only three of 59 winter views changed. All seven flight pictures matched.

Checked split screen and the light and dark phone and laptop views. On Metal the guide ran at 60 fps over 100 frames at 1366 by 768. The median GPU pass took 6.36 ms and the 95th percentile took 9.90 ms. Resized to 2200 by 1200 and back through 390 by 844.

In the browser the safe route left 390 credits and the crash left 25, with one impact, a 0.75 s fade and no second charge on rating or retry. A normal booking left 175. Kit’s left 210 and a free ride. Confirmed the first unusual guest. The old test expected silent slopes after redeeming a pass. The public run actually has a skier and a boarder. Checked their stereo positions and silence back at booking.

Signed Mac and web builds, Clippy, demo and picture checks passed. The full suite still fails scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot in dogfight.
