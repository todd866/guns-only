title: Shape the stage car and keep the windscreen clear
area: world
rank: 95
size: 2h
state: underway
needs: rally-verge
skills: graphics rust
files: core/crates/guns-models/src/living/driven/seven.rs core/crates/guns-models/src/living/shape.rs core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/shaders/life/body.wgsl core/crates/guns-app/src/wheels/page.rs
branch: native-rally-couch
---

## Why

Free drive obscures the sky and car with control reminders. The rally lamps sink into the bonnet and large panels lack seams.

## Good looks like

Keep join and exit at the edge while parked. Leave the road clear at speed. Seat all four pods and define the bodywork within the existing mesh budget.

## Prove it

Check lens clearance, parked control bounds, day and night camera views, the full gate and the unsigned television build.

## Review

The four spot lenses sit above the bonnet and the tapered housings meet it. Body detail fades over distance without adding triangles. Day and night views show the road free of control banners at speed. The parked icons sit in the right margin. The pickup distance gives way to a loading bar. Touch retains the original targets.

Checked six daytime views, night driving and five frames of the gravel stage. All 28 model tests, 16 automated rally tests, five layout sizes and the full gate passed. The unsigned television Release build passed its package check with 63 matching files. No device installation or hardware timing in this pass.
