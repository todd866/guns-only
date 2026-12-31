title: Keep a narrow contact shadow under a loaded ski or board
area: world
rank: 106
size: 2h
state: done
needs: alpine-jacket
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/edge.rs core/crates/guns-app/src/wheels/winter/spray.rs core/crates/guns-app/src/wheels/winter/spray/ core/crates/guns-render/src/shaders/alpine.wgsl docs/game/alyeska-art.md core/crates/guns-render/src/alpine.rs core/crates/guns-app/src/wheels/winter/athlete/equipment/ core/crates/guns-app/src/wheels/winter/athlete/equipment.rs core/crates/guns-app/src/wheels/winter/hill.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/mod.rs
---
## Why

In windup at 5cc58bdf the board has a long shadow but the base can look suspended above the snow. The lowest running station sits 4 mm above the surface. The directional shadow receiver moves 32 mm along the snow normal before making its depth comparison. A single adjustment to that bias affects the entire mountain.

## Good looks like

Add a short falloff in the skylight under the steel. Use the posed bases, their actual rocker and clearance from hill::sheet along their length. Keep the cast shadow and the old trail separate. Try soft triangles in the snow pass for nearby riders before adding any work to every terrain pixel. Watch for depth fighting at the lip and dark stripes through the board.

At rest the shade should be symmetric under a level board. On edge it should favour the loaded rail. The other ski stays visible through a change of pressure. Use the actual ski centres including lead and spacing. At walking speed, in switch and during a skid the shadow should follow the equipment even when velocity points elsewhere. Fade with clearance on take-off and through the upturned tips. Check that an old mark cannot move when the camera turns.

## Prove it

Compare ready, heel-edge, outside-ski and windup against 5cc58bdf. Follow Through the landing in docs/game/alyeska-art.md. Inspect apron frames 03, 04, 12 and 13 for both sports and weathers. Include mid-flight, the rail, a full stop and both panes. Test zero and opposite edge angles in both directions. Measure the shaded width and contrast across the loaded and free rails and confirm that local darkening falls to zero as the equipment leaves the surface. Report added vertices, bytes and GPU time in snowpack at the same size. Preserve contact ticks, sound, grip targets and the flight pictures.

## Done

At 30dc288b I compared the four 1080p views with 5cc58bdf and 6c873f03, then turned off the strip alone to measure it. The board rests level, holds a light edge on approach and rolls through flat twice in three linked turns. Both boots follow the board in either stance. The cut swaps sides under them with a small kink. The right side of each ski darkens in the turn and both tails remain visible. The strip measures 4 px at half its peak on the loaded heel and 5 px on the outside ski. The free edges show no change. The strip affects zero pixels in 40 midair checks. I inspected the lip, flight, touchdown, box, stop, switch, both cameras, both weathers and both split panes. All 160 landing rows, 236 jump readouts and seven flight pictures agree. See docs/game/alyeska-art.md for the vertex counts and paired timings. In twelve park samples on Apple Metal the worst 95th percentile was 18.5 ms. The solo jump GPU times varied. Web, Mac and unsigned TV built. The 368 focused tests, lints, demo and tools/gate passed. The full run still fails scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot, with the same results at 6c873f03.
