title: Shape the ski tips and give the board and skis a finished base
area: people
rank: 105
size: 3h
state: done
needs: alpine-handwear
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/equipment.rs core/crates/guns-app/src/wheels/winter/athlete/equipment/boot.rs core/crates/guns-app/src/wheels/winter/athlete/equipment/bindings.rs core/crates/guns-app/src/wheels/winter/athlete/glove.rs core/crates/guns-app/src/wheels/winter/athlete/helmet/sight/depth.rs docs/game/alyeska-art.md core/crates/guns-render/src/alpine.rs core/crates/guns-render/src/shaders/alpine.wgsl
---
## Why

In a helmet grab, two featureless black ski bases can fill the lower third of the screen. The board nose has hard corners. On the way down the bindings read as plain blocks. A small fleck of glove can show through the snowboard in the tail grab.

## Good looks like

Keep the contact profile, bridge, boot sockets, grip targets and stance unchanged. Give the shovel and tail a curved outline, a thin steel edge and a distinct sidewall. Finish the base with a fine longitudinal grind, a few wax marks and an original graphic that follows the camber. Let highlights run along the edge. Give the boot, strap and binding distinct shapes. Check the thumb pad against the snowboard tail. Keep the cheaper distant model. Use the pass reel to confirm that distant guests still carry the same colours and silhouette.

## Construction

Build the close outline around the existing edge::SKI and edge::BOARD stations. Keep every running contact and grip target. If the shape between stations changes, test the lowest point on the actual drawn surface at each bank angle. A curve through the same points can still move the steel below the snow. Keep the step-in catches on the board while the rear foot skates.

Use local coordinates across the base and along the rocker for the graphic. Check that the wax marks stay fixed to the ski when it rotates. The packed material numbers 8 through 14 already belong to cloth and gloves. If the equipment uses the same vertex layout, give it separate numbers and check the normal on the inside of a strap as well as the outside. The material shader keeps the supplied normal on both faces.

## Prove it

Compare visor-tip, visor-tail, edge-view and two-helmets at 1920 by 1080. Check the moving grabs, both stances and both players. Confirm the glove stays on the correct side of the deck at every angle. Verify the edge, landing and binding tests, compare bytes uploaded and time the same run on hardware. Follow docs/game/alyeska-art.md.

## Done

Game 3e1a4f0e. Compared 15 fixed 1080p views, 59 smaller frames and all 256 moving grabs with 2bc11b4e. Inspected both boots and bindings in Blender. Both stances held the tail for 146 ticks with thumb clearance of 0.72 to 1.06 mm. The steel stayed at 4 mm over 97 bank positions per sport. Compared 324 passing frames. At 265 the left 410 columns changed only at the feet. Passed 273 resort, 20 snow, 12 renderer and 8 snow audio tests, web, workspace lints, demo, seven picture checks, Mac release and signature. Silent hardware playtests covered the two-controller park, flight, four landed ski tricks, win and lift return. Clear split held 60 fps at 1366 by 768. Moving bytes grew 16.1 percent and initial transfer grew 6021 bytes. Snowy wing frame p95 was 18.6 ms against 18.5, tracked in alpine-wing-timing. Resize gap 199.9 ms. No TV hardware run. The full gate still reports the same dogfight failures scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
