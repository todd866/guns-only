title: Follow the bend behind the car in both door mirrors
area: world
rank: 91
size: 2h
state: underway
needs: rally-ghost
skills: graphics rust
files: core/crates/guns-app/src/app.rs core/crates/guns-app/src/wheels/under.rs core/crates/guns-render/src/life/coachlight.rs core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/shaders/life/body.wgsl core/crates/guns-tools/src/drive.rs
branch: native-rally-road
---

## Why

A car in the mirror appears to float over an olive blur. When a
driver turns there is no sense of where the road went.

## Good looks like

Put the road beneath the traffic. Follow the grade and bank of
the sections under the wheels. Reflect loose gravel and paved
markings in their places. Give each driver the view from that
seat without a second draw of the world.

## Prove it

Check the nearest eight sections in both orders and the normal on
a banked hill. Run the mirror traffic replay on both doors. Check
the Hatcher Pass cockpit before the start, on gravel and through
both bends. Run the full gate and check the television package.

## Review

The full gate and unsigned television build passed. All 63 packaged
files matched. In the 960 by 540 mirror replay the passing car cleared
both mirrors with zero sampled channels over the difference threshold.
Hiding the road changed 42,655 channels on the left and 35,581 on the
right. In a separate two-pane renderer check with both cameras aimed
at the glass, hiding either road changed zero sampled channels over
the threshold on the opposite side. The garage replay exercised both
drivers separately from that check. The pass replay showed the bend
on gravel. Traffic and distant scenery in the glass are approximations.
No device installation or frame timing was part of this check.
