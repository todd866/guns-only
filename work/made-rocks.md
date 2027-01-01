title: Boulders, bark and a fallen log with real detail
area: world
rank: 65
size: 3h
state: open
needs:
skills: python, blender, rust
files: tools/world core/assets/models core/crates/guns-render/src/land core/assets/world/ATTRIBUTION.md
---
## Why

Rocks at the road cuts and on the ski runs are smooth lumps, and a trunk near the eye is a brown tube. Both stand beside the player all day.

The loose stones of the open ground (`stone_lit` in grass.wgsl) are lit at each pixel since January: bare to the wind, snow behind, grain in
the rock. What is left is the larger rock at the road cuts and on the ski runs, and the wood.

## Good looks like

Infinigen (BSD-3-Clause, Princeton) makes rocks, bark and dead wood in Blender by rule. Make six boulders, a birch bark, a spruce bark and one
fallen log with it, on a computer, never in the game. Bring each down to a small model of our own: 300 to 900 triangles near, 60 far, with colour,
bumps and roughness baked from the fine one into one shared sheet no larger than 1024 across. The script that makes them is kept, with the seed
of each, so that anybody can make them again. Its whole trees are too heavy to bring out; do not try.

Snow lies on the upper side of each in winter as it does on the ground. They stand where rocks stand now, turned and scaled so that no two
beside each other look alike.

## Prove it

Pictures before and after beside a road cut, on a ski run and at a trunk from two metres, on `tv` and `mac`, looked at in full size. The assets
stay inside 80 MB in all (77.7 now) and the picture inside its budget. The credit is in ATTRIBUTION.md.
