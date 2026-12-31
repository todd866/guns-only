title: Let the jacket pull over the shoulder and settle on the pack
area: people
rank: 111
size: 3h
state: done
needs: alpine-portrait
skills: art, rust
files: tools/winter/chase.py core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/hood.rs core/crates/guns-app/src/wheels/winter/athlete/satchel.rs core/crates/guns-app/src/wheels/winter/athlete/distance.rs core/crates/guns-app/src/wheels/winter/athlete/tailor/tests.rs core/crates/guns-tools/src/drive.rs core/crates/guns-app/src/wheels/winter/athlete/tailor.rs core/crates/guns-app/src/wheels/winter/athlete/tailor/study.rs core/crates/guns-app/src/wheels/winter/athlete/surface.rs core/crates/guns-app/src/wheels/winter/athlete/load.rs core/crates/guns-render/src/shaders/alpine.wgsl docs/game/alyeska-art.md
---
## Why

At d1b0052b in windup the cap of the right sleeve forms a shelf. In outside-ski the collar looks like a tube and the hood becomes a flat stripe above the pack. When the arm lifts for Indy, the sleeve should pull the cloth across the shoulder. Those shapes are visible from the normal chase camera.

## Good looks like

Shape a continuous shoulder from the yoke to the upper arm using the current arm solution. Carry a seam round the cap. Stretch the fabric over the outside elbow and let the inside bunch as the rider reaches. Fit the hood to the moving pack. Show its folded hem, the hollow behind the neck and a short shadow where the two fabrics touch. Keep the pack straps on top of the shell. Preserve both riders’ colours and the light reflected from the snow. Keep the same rider size, camera and jump.

## Prove it

Use First playable shot and Chase rider in docs/game/alyeska-art.md. Compare windup, park, outside-ski, chair-sway and the storm in both panes at normal size. Look for a continuous shoulder outline and folds that travel with the arm through reach, hold and release. Check both stances for a strap cutting through the sleeve, daylight at the armpit or the hood piercing the pack. Export the fitting poses and inspect the joins from behind and above. Keep every pose below 384 KiB. Repeat the athlete, pack, restraint and hand-contact tests. Compare the timed snowpack runs and bytes at the same render size on hardware.

## Done

At 5cc58bdf the hood rests against the moving pack, with a softer rear outline than f126dcd4. The elbow gathers at reach and the folds stay on the arm through landing. Checked windup, park, outside-ski, chair-sway, switch, helmet and both panes in clear and storm. The upper arm and knee still look angular. See alpine-shell-model. Eight fitting poses use 359424 to 376704 bytes. All 236 jump HUD comparisons and 160 landing samples matched d1b0052b. In 11 Metal browser sessions, timed park shots ran at 59.99 to 60.01 fps, worst p95 18.5 ms and p99 18.7 ms. Clear split turn upload increased 229428 bytes. The 296 winter, 20 snow, 32 audio and 12 alpine render tests passed. All seven flight images matched. Web, Mac and unsigned TV packages built. No device run. Full gate passes lints and demo but still fails the same two dogfight cases at lines 504 and 722 as the previous build, confirmed by direct repeats.
