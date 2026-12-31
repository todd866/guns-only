title: Make the lift readouts feel like part of the resort
area: access
rank: 109
size: 2h
state: open
needs: alpine-chair-frame
skills: art, rust, web
files: core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/view/lift.rs core/crates/guns-render/src/lettering.rs tools/qa/alpine-chair.mjs docs/game/alyeska-art.md
---
## Why

In chair-sway at db4e67f2 there are six dark rectangles across two panes. The lift name and time remaining have the same weight as the skip button. At the departure the upper strip hides part of the raised bar. Check frames 10 to 13 of terminals at 960x540. The paired boards sit just above the lower stripes. The presentation looks like a set of cockpit instruments.

## Good looks like

Use one compact departure board in each pane. Give time remaining, lift name and altitude a clear order. Use aligned numbers and a legible winter display face with a stronger weight than the instrument strokes. Test a single line of controller glyphs for look, view and skip. Keep player identity, weather, credits and exit accessible throughout the ride. Preserve all touch regions and the shared aircraft lettering. Keep long lift names whole.

## Prove it

Use chair-study in docs/game/alyeska-art.md and the silent chair web journey. Compare both seats, the solo chair and the helmet with the normal overlay. Inspect at TV distance, on a laptop and on a narrow phone in both appearances. Test the longest lift name, changing minutes and device hints after moving from keys to a controller. No deck, tail or hand may disappear behind the display. Measure the occupied screen area and frame time against db4e67f2.
