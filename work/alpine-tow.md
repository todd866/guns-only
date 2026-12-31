title: Land on a loaded tow cable and balance through both spans
area: world
rank: 96
size: 3h
state: done
needs: alpine-gate-contact
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-flight/src/snow.rs core/crates/guns-tools/src/drive.rs tools/qa/alpine-descent.mjs docs/game/alyeska.md
---
## Why

The pilot travels along a fixed curve. The ski can latch from beneath the tower, the cable never feels the weight of the rider and the camera hides the point of contact.

## Good looks like

Carry the ski on the loaded cable. Roll over the centre tower, bend the supporting leg and let both halves settle after a pop. Keep the contact and the line ahead visible. Give each player control over their own balance and a clean way out.

## Prove it

Exercise both lanes and the storm, miss the tow, fall off and pop off early. Check contact, vibration, score and release in the solver and in motion. Fly through to the village and ride back.

## Done

Game de8315de and browser check 27183eac. Passed 123 winter, 17 snow and 7 alpine renderer tests. Built web and signed Mac Release. All 63 package files and the signature verified. Reviewed 47 software renders and a 282-frame tow sequence. The outside ski lifts as the uphill arm counters the lean. Both boots stay clear of the tower rollers. The fabric now gathers at the pack. Separate cables and mirrored cameras keep both riders visible. Checked keyboard and helmet views, early pop, manual pull and clear sight after release on Apple Metal with output muted. The release test now measures from the pull instead of including screenshot time. Full run cleared 8 of 9 gates with a 130 m grind, second flight and zero falls. Landed 7.5 m from centre and earned 33 credits. Lift returned to the start with 138 credits. Median 60 fps with a 283 ms startup gap. Inspected phone and laptop layouts in both appearances. The full gate passed lints, demo and pictures. The existing scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot dogfight failures remain.
