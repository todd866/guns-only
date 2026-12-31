title: Keep the chase rider’s silhouette continuous through a deep turn
area: people
rank: 104
size: 3h
state: done
needs: alpine-handwear alpine-snowpack
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/tailor.rs core/crates/guns-app/src/wheels/winter/athlete/tailor/ core/crates/guns-app/src/wheels/winter/athlete/surface.rs core/crates/guns-app/src/wheels/winter/athlete/satchel.rs core/crates/guns-app/src/wheels/winter/athlete/glove.rs core/crates/guns-app/src/wheels/winter/athlete/load.rs core/crates/guns-render/src/shaders/alpine.wgsl core/crates/guns-render/src/alpine.rs docs/game/alyeska-art.md tools/winter/
---
## Why

The clear wake in heel-edge and outside-ski exposes hard joins at the seat, wrists and boots. In chase view, the gloves are still built from three boxes. At the first jump the rider should read as a person wearing loose snow gear.

## Good looks like

Use the existing pose and load solvers. Fit the jacket hem over the hips through the deepest crouch. Gather the trouser cuffs over the boot tongues, round the glove and thumb and fit the pack straps to the shoulders. Keep the hand anchors on the pole, grab and brake targets. Preserve both rider palettes and the lighter mesh for distant guests. Check the outline at chase size before adding fine seams. Keep the editable silhouette study with the handwear source.

## Prove it

Compare the same clear and storm turns and first landing against 08c90ccd. Follow the profile in heel-edge, outside-ski, park and both panes of two-edges. Inspect the full turn, wrist, chair and wing transitions for visible seams, gaps and intersections. Run the binding, reach, grip, load transfer and landing tests. Compare moving bytes and GPU time in the snowpack journey using docs/game/alyeska-art.md. Account for all model data within docs/game/budgets.md.

## Done

Game 15b48c0f. Inspected 15 full HD and 59 smaller views, both panes, the lift, the four-pose Blender export and a 172-frame matched turn. Shoulders meet the sleeve, the long back covers the seat and a rounded glove replaces the boxes. The rear arm still comes close to the pack. All 172 contact records match 156740cc. Checked clear and storm landings against 08c90ccd. 259 resort, 20 snow, 12 renderer and 8 audio tests passed. Web and Mac builds, package, signature, workspace lints, demo, budgets and seven reference pictures passed. Full gate still fails the two previous dogfight cases scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot. Silent hardware runs included four landings and the chair return. Six moving runs measured 59.98 to 60.05 fps at 1366 by 768. Storm wing frame p95 reached 18.6 ms, 0.1 over target. Each full rider adds 42,984 moving bytes and no model files. Clear split park median upload rose by 515,808 bytes. See alpine-distance and docs/game/alyeska-art.md.
