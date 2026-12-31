title: Spot the next turn across a switch landing
area: world
rank: 102
size: 1h
state: done
needs: alpine-grandstand
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/spin.rs core/crates/guns-tools/src/drive.rs
---
## Why

When the board points uphill its edge is on the other side of the rider. Keep looking into the carve through either stance. Check that the movement of a previous turn gives way to balancing on a park box.

## Good looks like

A rider on either foot looks into the next turn after a half turn, with both boots still in their bindings. Let the head lead the board without snapping around at touchdown. A skier fully supported on a box holds the shoulders steady when the old turn unwinds.

## Prove it

Check both directions and riders on snow, during the spin and on the box. Repeat the linked park run and both box runs. Inspect the rider through the turn and check the builds.

## Done

Runtime d2afd187 and replay b5446a5c. Both new skeleton checks failed on the original poses and passed after the fixes. Reviewed 32 matched frames of two opposite first carves. The helmet now faces into the turn, with the same bindings, board and score through a 280-point half turn. The 59 other resort views and seven flight pictures matched. On Apple Metal both ski and board contests landed four jumps for 1870 points and paid 30 credits once. Four clean boxes each scored 1018 on skis and 1022 on the board and paid 29 each. All four rode the chair back. Checked phone and laptop pictures in light and dark. Measured 60 fps over 100 frames on the mountain at 1366 by 768, GPU pass median 7.73 ms and p95 11.14 ms. Verified resizing to 2200 by 1200, 390 by 844 and back. Signed Mac and web builds, 257 focused checks, Clippy and demo passed. The full suite still reports the two known dogfight failures.
