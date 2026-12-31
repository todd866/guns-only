title: Relax the free arm between snowboard turns
area: people
rank: 106
size: 3h
state: done
needs: alpine-sunlight
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/balance.rs core/crates/guns-app/src/wheels/winter/athlete/tailor.rs core/crates/guns-app/src/wheels/winter/athlete/tailor/tests.rs core/crates/guns-app/src/wheels/winter/athlete/helmet.rs core/crates/guns-app/src/wheels/winter/athlete/glove.rs core/crates/guns-app/src/wheels/winter/athlete/helmet/sight/depth.rs core/crates/guns-app/src/wheels/winter/athlete/impact/getup.rs core/crates/guns-app/src/wheels/winter/athlete/helmet/sight.rs core/crates/guns-tools/src/drive.rs core/crates/guns-tools/src/drive/balance.rs core/crates/guns-app/src/wheels/winter/spray.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/view/start.rs core/crates/guns-app/src/wheels/winter/view/start/sign.rs core/crates/guns-app/src/wheels/winter/view/start/tests.rs docs/game/alyeska-art.md
---
## Why

Look at pair in the 1080p composition at db4e67f2. Both riders hold their elbows high, with the near wrist pointing back at the bag. At the lip the sharp junction between shoulder and sleeve looks like a hinge.

## Good looks like

Rest the arms below the shoulders before the push. Let the free hand open and trail the turn while the loaded shoulder comes forward. Change the elbow pole and shoulder roll continuously through the edge change, leaving the wrist on the edge for a grab. Shape the cloth around the lifted shoulder. Keep both stances, boot contacts, strap attachments and the helmet sightline.

## Prove it

Compare pair, ready, heel-edge and windup to db4e67f2. Watch a whole run at game size before zooming. On landing check the sequence of board contact, knee compression, shoulder recovery and the first spray against the snow channel. Follow one moving boarder through a skate, both edges, a nose grab and a switch landing from chase and helmet. Check the wrist against the bag and thigh through the whole reach. In clear-helmet-held check the patch of leather on the upper edge of the board. Measure nose grip clearance from both sides of the board in both stances as in the existing tail test. Test the same input with both players. Report moving bytes and frame intervals.

In the start view the grab hint crosses the boots. Clear the rider’s full height from helmet to board in both panes. Keep all nine activities, run choice, stake, ticket and device controls visible. Compare the same camera on television and phone, including the longest job and guide names.

## Done

Compared the 1080p composition and sunlight sets from db4e67f2 and 27c79f2d. Both riders rest their elbows and the jacket turns with the shoulder. At the lip the free hand trails the hip. The nose grab hides the cuff behind the base at 204 degrees. Both starting panes show boots and board. The solo sign footprint fell from 45% to 23%. Cycled all jobs and six runs and changed the guide client on keyboard and touch in light and dark.

The balance capture followed a push, both edges, a right 180 nose and a switch landing. All 640 contact samples matched the earlier run. The cut and spray returned at tick 1356, 11 ticks before the lowest pose. Both stances cleared the pack and thigh. At full grip the smallest sampled thumb, fingertip and cuff gaps were 1.64, 0.65 and 13.5 mm. The release still looks quick. See docs/game/alyeska-art.md for the recording and next comparison.

The web and Mac release builds passed with package and signature checks. Six final silent browser runs on Metal included the four-jump win by 1090 to 200. Solo, clear split and snowy split at 1366 by 768 ran at 59.97 to 60.02 fps with frame p95 at most 18.5 ms and p99 at most 18.7 ms. Median moving bytes were 1282132, 2835688 and 2997936. Resizing cost up to 400 ms. Television hardware is unmeasured.

Passed 334 winter, snow, audio and rendering tests. The full gate stops in dogfight as on the baseline, with scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot failing. Lints, demo and seven reference pictures passed.
