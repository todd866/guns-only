title: Clear the landing view at Refinery Park
area: access
rank: 100
size: 3h
state: done
needs: alpine-art
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/park/windup.rs core/crates/guns-app/src/wheels/winter/view/refinery.rs core/crates/guns-tools/src/drive.rs apps/web/test-alpine.mjs tools/qa/alpine-sightline.mjs docs/game/alyeska.md
---
## Why

The three persistent backplates cover about 23 percent of the current 1080p Indy frame. They compete with the small rider and the landing.

## Good looks like

Start with the park only. Keep speed, grab state, predicted landing and one action cue readable. Move persistent help to the start or pause view. Use the safe areas at the edges. Keep timing, flip advice, per-player scores, reset and touch actions intact.

## Prove it

Compare park and visor-tip with the reference in docs/game/alyeska-art.md. Target less than 10 percent backing area in park. Show keyboard, touch and two pads. Ride a 180 and a late recovery with the ordinary HUD visible. Check text from the couch.

## Done

Refinery Park on 0d794f2a. Compared eleven matching 1080p frames with fe99f8bd. The jump, two helmets, grab and edge shots leave the landing open. The five other views match byte for byte. Solo airborne panel area is 8.14 percent, or 8.66 with a rival. Checked within each pane from 390 by 844 to 2200 by 1200 including two pads. In a silent hardware browser playtest, touch changed Indy to Nose, switched views in flight and reset. Landed four board 180s with Indy for 1870 and won 30 credits. A late ski flip showed HOLD TUCK, landed on a left tip grab for 600 and finished the four jumps with 1000. Both rode the chair back. Checked light and dark, both phone orientations and desktop. At rest at 1366 by 768 the browser measured 59.99 fps and 18.5 ms at p95 over 99 intervals. Desktop and web builds, package, signature, 244 winter, 20 snow, 9 alpine, 8 sound, lints, demo and seven picture checks passed. Full gate still reports the same two dogfight failures as the reference. Television hardware remains untested.
