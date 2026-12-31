title: Let the pack and webbing settle over the rider's back
area: world
rank: 100
size: 3h
state: done
needs: alpine-slide
skills: rust, flight, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-render/src/alpine.rs core/crates/guns-tools/src/drive.rs docs/game/alyeska.md
---
## Why

The pack sits on the back in every turn, but the load is rigid and the hard faces on the jacket look like armour.

## Good looks like

The load and loose ends follow a change of edge and settle after a landing. Keep the harness attached, the load inside the pack and the buckles on the straps. The shell, hood, helmet and sleeves catch the mountain light as the rider moves. Keep feet, hands, suspension lines and the helmet camera where the player left them.

## Prove it

Check acceleration, gravity, direction, reset, two seats and settling at rest. See a turn and touchdown on both skis and board. Compare close and play views before and after. Check the lift, a wing approach, browser performance and builds.

## Done

Runtime 17cf2dfe. All 211 winter, 20 snow and eight alpine renderer tests passed. Reviewed 59 resort pictures, 58 kit pictures and 192 frames of both starts, turns and landings. The board and both ski tips clear the ticket. The loose ends follow the turn and the shoulder webbing stays on the coat. Both passengers hold their packs between the gloves. Checked the slide against the earlier picture with the same glove on the snow. The two park tests now record the actual approach before encoding pictures and use readback storage for the stop. Both passed with graphics error checks intact after an invalid texture and a missed first jump in earlier captures. Silent Metal browser checks covered both edges and falls, helmet flight, phone and laptop layouts, the ski comeback at 300 points and four grabs at 550. Skyline scored 1669 with eight gates, a 130 m grind, a second launch, an 8.1 m landing and 33 credits retained through the lift. The 1366 by 768 timing sample averaged 59.98 fps. The web and Mac release builds passed, including package and signature checks. The full gate passed lints and demo and reproduced the previous two dogfight failures in scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot. All seven flight pictures matched.
