title: Bring an editable riding jacket from Blender into the park
area: people
rank: 105
size: 3h
state: done
needs: alpine-jacket
skills: art, rust
files: tools/winter/ core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/tailor.rs core/crates/guns-app/src/wheels/winter/athlete/tailor/ core/crates/guns-app/src/wheels/winter/athlete/distance.rs core/crates/guns-app/src/wheels/winter/athlete/hood.rs core/crates/guns-app/src/wheels/winter/athlete/surface.rs core/crates/guns-render/src/alpine.rs core/crates/guns-render/src/shaders/alpine.wgsl docs/game/alyeska-art.md
---
## Why

The eight fitting poses at 5cc58bdf expose the shoulder as an angular cap sitting beside the chest. The upper sleeve looks like a coloured tube. A normal map can show a stitch but cannot round that outline. Right now the fitting scene is a one-way export. Editing its shoulder has no effect on the next descent.

## Good looks like

Begin with the jacket of the close chase rider. Save an editable rest pattern with edge loops that carry the collarbone over the deltoid, around the armpit and down to the glove. Carry the fabric grain across the moving seam. Give the inside elbow room to close and keep volume on the outer bend. Preserve the folded hood, suspended load, both palettes and both stances.

Build a reproducible route back to the runtime. A change of shape in the source must survive export, pose, shadows and the next capture. Reuse the solved shoulder, elbow, wrist and torso frames. Fit corrections to the extremes of pole plant, grab and compression. Keep the distant skier cheap. Spend vertices on the visible outline before adding textures. Compare bytes and time with the current outfit and keep the package and frame budgets.

## Prove it

Move a sleeve seam in the editable source, regenerate twice and verify the same generated data. Check the changed seam in a game frame and return it to its final position. Compare the eight fitting poses and the actual moving jump against 5cc58bdf with the same camera, sun and input. Judge the silhouette at normal scale. Check the space between shoulder and pack, the wrist seal, cloth through the elbow, hand on the board and both chair restraints. Include the angular sweep, repeatable contact ticks and both frametime percentiles in split snowpack.

## Done

6c873f03. Imported 144 Blender points, moved a bicep loop 9 mm and reproduced both exports. Restoring it matched all 24 Metal frames. Eight fittings, median shoulder turn 68.01 to 38.35 degrees, zero cuff drift and no added triangles. Matched 236 jump HUDs, 160 landing samples and seven flight pictures. 362 winter, snow, audio and renderer tests passed. Web plus Mac and unsigned tvOS Release packages checked. Eleven silent Metal browser runs, four contest landings, 133 audio checks. Split park at 1366 x 768, p95 at most 18.4 ms, p99 18.6 ms. One chair p95 was 18.6 ms. Full gate still has the same two dogfight failures as 5cc58bdf. No TV device test. See docs/game/alyeska-art.md.
