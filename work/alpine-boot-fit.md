title: Keep the boot inside the trouser cuff as the rider flexes
area: people
rank: 105
size: 3h
state: done
needs: alpine-edge-light
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/spray.rs core/crates/guns-app/src/wheels/winter/mod.rs core/crates/guns-app/src/wheels/winter/edge.rs core/crates/guns-app/src/wheels/winter/athlete/equipment/boot.rs core/crates/guns-app/src/wheels/winter/athlete/equipment/bindings.rs core/crates/guns-app/src/wheels/winter/athlete/tailor.rs core/crates/guns-app/src/wheels/winter/athlete/tailor/tests.rs core/crates/guns-render/src/shaders/alpine.wgsl core/crates/guns-app/src/wheels/winter/athlete.rs docs/game/alyeska-art.md
---
## Why

In windup and heel-edge at 30dc288b the upper shell comes through the trouser leg. The hard straight edge behind the boot and the bands across the shin distract from the shift of weight onto the steel.

## Good looks like

Shape the cuff around the boot through a deep turn. Show the difference between a moulded highback, the padded liner and a fold of cloth. Keep a bent knee above each boot as the heel edge takes weight. Leave the sole and binding targets in place on both feet, including the empty binding during a push. Keep the trouser, boot and binding triangle limits.

## Prove it

Compare the ready, approach, turn, outside ski, grab and landing pictures against 30dc288b. Inspect regular, goofy, switch, the chair and a skating stride. Exercise the actual leg and boot vertices through compression. Check the clearance at the collar, smoothness in time, grounding, mesh cost and both park panes. Repeat the park timings, flight pictures, builds and tests in docs/game/alyeska-art.md.

## Done

Compared the 15 standard 1080p views against 30dc288b and inspected the moving heel transfer. At 85cf4fcd2 the hips move back over the heel edge, the highbacks wrap the boots and the tops of the shells stay under the cuffs. The outside ski and windup keep the ankle bends. The chair view is unchanged. All 172 sample lines from the two carve replays match, including contact, skid and landing. The cuff check found no missed spokes in 31,232 samples per sport. In the combined build all 316 winter tests, the two-player clear and snow browser runs and the flight picture comparisons passed. The full gate still reports the two existing dogfight failures.
