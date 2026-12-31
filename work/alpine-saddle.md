title: Ride the snowmobile over the bars and move with the machine
area: world
rank: 107
size: 3h
state: done
needs: alpine-pendulum
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/motor.rs core/crates/guns-app/src/wheels/winter/motor/ core/crates/guns-app/src/wheels/winter/sound.rs core/crates/guns-app/src/wheels/winter/spray.rs core/crates/guns-app/src/wheels/winter/spray/track.rs core/crates/guns-app/src/wheels/winter/village.rs core/crates/guns-app/src/wheels/winter/village/sled.rs core/crates/guns-app/src/wheels/winter/village/sled/ core/crates/guns-tools/src/drive.rs apps/web/test-alpine.mjs docs/game/alyeska.md
---
## Why

The rider twists with the handlebars while parked. Under power, the track never throws snow and the rider cannot look over the bars.

## Good looks like

Hold the grips, stand into the footboards, absorb bumps and move weight as the machine changes direction. Look ahead through both turns. The skis and track must follow the snow. Keep the delivery and the ride down playable from either camera.

## Prove it

Compare a start, direction change, brake and reverse from the helmet and chase cameras. Trace limbs, ground contact, steering, powder and pad feedback at idle and at speed. Inspect split, narrow and wide views. Collect the pay once and ride down.

## Done

Runtime fe99f8bd. Inspected 27 matched helmet, chase and split frames through both locks, braking and reverse. Gloves stay on the grips, knees frame the saddle in portrait, the dial stays clear, and the belt leaves a furrow between the steel tracks. In the paired run the orange and blue sleds had separate tracks. The closest assisted separation on five runs was 3.11 m. Both hands on the remote pass the click, accelerate and brake test in simulation. Reviewed the 216-frame paired replay. Of 59 resort shots only the sled changed. All seven flight shots matched.

All 243 winter, 20 snow physics, eight snow audio and nine mountain renderer tests passed. Web, Mac release, package, signature and workspace lint passed. The full gate still reports scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot as on alpine-pendulum.

Silent Apple Metal browser checks covered both appearance settings on phone and laptop, tap to change view, throttle, turn, brake, reverse, delivery and pass-funded descent. A check sampled powder just before the stop. Waiting for the exact idle float in 3efc3650 fixed the test. Both repeats passed at 150 credits. The groomer and bus paid 45 and 60 and their passes funded descents on cb96554e. The final stationary 1366 by 768 sample averaged 60 fps with a 95th percentile frame of 18.5 ms. Startup and resizing still had longer gaps. No physical television test.
