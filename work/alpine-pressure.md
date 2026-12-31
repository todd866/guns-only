title: Carry each turn on the downhill steel edge
area: world
rank: 95
size: 3h
state: done
needs: alpine-tow
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-flight/src/snow.rs core/crates/guns-tools/src/drive.rs tools/qa/alpine-slide.mjs docs/game/alyeska.md
---
## Why

A hard turn can bury the board edge nearly a boot deep. Both feet bank together and the same lean can look, sound and feel alike whether crossing a crest or digging into a trough.

## Good looks like

Roll onto the steel edge. Let the loaded outside leg carry the turn and let the rider extend between turns. Carry the contact force through the hands, skis or board, snow wake, edge sound and controller. Keep the feet attached through a carve, skid, change of direction and take-off.

## Prove it

Check contact on steeps, switch landings, left and right turns and two local riders. Compare the loaded edge with the one crossing a crest. Inspect aligned turns and releases at speed, ride through the park, and verify the web and Mac builds.

## Done

The snow solver reports normal and lateral force. The edge of the rendered base stays 4 mm above its tangent plane through forward and switch turns. The outside leg extends, the pelvis rises through the change, and the arms follow. Tracks, spray, edge sounds and pad feedback follow the load. I checked the changed views in a 53-picture set including both seats, reviewed linked turns in motion, and rode both disciplines in helmet view. Each four-jump contest finished 550 to 200 with no falls, paid five credits and returned by lift. The scorecards fit both phone and laptop in light and dark. The browser ran on Metal at 60.1 frames per second in a 100-frame resort sample. Web and signed Mac Release built. All 130 winter, 20 snow and 7 alpine render tests passed. Lints, demo and pictures passed. The full workspace still fails the same two dogfight cases as the previous build, scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
