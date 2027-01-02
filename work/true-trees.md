title: Trees that hold up from a car window
area: world
rank: 10
size: 3h
state: done
needs:
skills: art rust
files: core/crates/guns-render/src/land/conifer.rs core/crates/guns-render/src/land/plants.rs core/crates/guns-render/src/land/bake.rs core/crates/guns-render/src/land/kit.rs core/crates/guns-render/src/land/crowd.rs core/crates/guns-render/src/land/mod.rs core/crates/guns-render/src/shaders/land/scenery.wgsl tools/workshop/trees/ core/assets/scenery/scenery.gws
---
## Why
Seen from twenty metres beside the road, spruces read as stiff folded paper tents with comb edges, striped
snow caps, and gaps of sky between every bough shelf. Everybody drives through woods in Alaska, so spruces
are seen more than anything after the road itself. Make Alaskan white and black spruces hold up at 6, 20, 60,
150 and 500 m, in winter snow and summer sun, at lower triangle cost than today.

## Good looks like
- Six true 3D spruce boughs modelled by rule in Blender (`tools/workshop/trees/bake_boughs.py`) — long lower,
  middle, short top, dead lower, leader tip, and end-on rosette — baked with unlit colour, coverage, normals,
  raytraced AO, translucency, and seamless 3D snow cushions bridging the twigs with holes and lumps.
- Coverage-preserving mipmaps generated per atlas tile in `bake.rs` so distant woods never go bald, rendered
  with 4-sample hardware alpha-to-coverage (`A2C`) without sorting.
- Close spruces built from whorls of 5 to 7 crossed bent bough cards with outward-rounded whole-crown normals,
  barked lower stems, natural lean and gaps, distinct crooked club-top black spruce and full conical white
  spruce, and heavier snow on lower sheltered boughs with none on undersides.
- Distant spruces from ~80 m (TV) / ~170 m (Mac) drawn as 3 or 2 crossed 8-view impostor cards (6 or 4
  triangles) baked from the finished 3D white and black spruces, crossfading smoothly with the near model.
- Sheets together under 1.5 MB inside `core/assets/scenery/scenery.gws`; triangle counts on TV at most as
  before for `alaska-palmer` and a wood's edge; no sparkle or pop in a 24-frame drive-past at 60 km/h.

## Prove it
- `guns trees core/target/trees/after 960x540 mac` and `tv` (counts, distances, lighting, motion)
- `guns player core/target/trees/after 1920x1080 mac alaska-palmer` and `tv`
- `python3 tools/gate` (budgets, cards, terms, private)
- `cargo test --locked --profile quick -p guns-app -p guns-tools`
- `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings`
- `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`

## Log
- 2 January 2027 (Step 1 — Look): Compared today's spruces (`before/trees-mac/black-spruce-winter-6m.png` and
  `before/mac/alaska-palmer-30.png`) against Wikimedia Commons photos of Alaskan white and black spruce in
  winter. Five worst differences:
  1. Each bough is one stiff origami tent sheet with identical straight comb teeth instead of branching shoots,
     hanging second-order twigs, and dense needles.
  2. Wide horizontal gaps of empty blue sky cut between every bough shelf instead of a layered 3D crown mass.
  3. Snow sits as sharp triangular white stripes along straight fold ribs instead of soft organic cushions
     bridging the twigs with lumps, holes, and poking needles.
  4. Flat per-sheet triangle facets and a hard central dark cone break up shading instead of one cohesive
     rounded crown with a lit side, deep shaded side, and warm green backlit needle rims.
  5. Black spruce has no species character (merely a scaled copy of the same cone, with no crooked stem,
     shaggy drooping skirt, dead lower twigs, or club top), and far trees collapse to smooth 7-sided cones.
- Baseline counts (960x540, before):
  - TV `alaska-palmer`: land 803,975 tris (99 calls), scenery 204,786 tris (40 calls, 9,541 inst)
  - TV `woods-edge-20m`: land 703,110 tris (90 calls), scenery 156,122 tris (52 calls, 6,268 inst)
  - TV `woods-edge-60m`: land 687,335 tris (79 calls), scenery 140,353 tris (41 calls, 5,887 inst)
  - TV `woods-edge-150m`: land 702,903 tris (80 calls), scenery 154,556 tris (42 calls, 5,275 inst)
  - Mac `alaska-palmer`: land 1,564,242 tris (118 calls), scenery 735,177 tris (50 calls, 14,223 inst)
  - Mac `woods-edge-20m`: land 1,567,544 tris (112 calls), scenery 758,260 tris (68 calls, 23,442 inst)
- 2 January 2027 (Steps 2-4): Built Blender procedural bough baker (`tools/workshop/trees/bake_boughs.py`),
  8-view white & black spruce impostor baker (`tools/workshop/trees/bake_impostors.py`), and `TREESHT1` packer
  (`tools/workshop/trees/pack_sheets.py`). Implemented per-tile coverage-preserving mipmaps in `bake.rs`,
  crossed bent boughs + crooked club-top black spruces + 6/4-triangle 8-view impostors in `conifer.rs`,
  `kit.rs` and `plants.rs`, hardware alpha-to-coverage cutout routing in `crowd.rs`/`land/mod.rs`, and
  bough/impostor shading with 3D snow cushions and warm green backlighting in `scenery.wgsl`.
- 2 January 2027 (Visual Rounds 1-3 + 24-frame motion check):
  - Round 1 findings (full-size 960x540 inspection across 6/20/60/150/500 m, side/against/cloud/dusk,
    winter/summer): (1) floating cigar/candle-flame leaders above a thin upper neck on spruces (vertical
    crossing cards stopped at `t=0.80` and `tip_leader` was pinched at its base), (2) faint rectangular ghost
    boxes / row-bleed streaks on distant impostors, (3) needles crushed near-black on sunlit sides due to
    double AO darkening, (4) X-crease snow cuts and stray round snow beads at 6 m from snow on steep crossing
    cards, (5) black spruce stem too bright/thick.
  - Round 2 fixes & findings: reshaped `tip_leader` wide at base, added 6-8 px transparent cell borders,
    removed stray snow beads, kept snow off steep crossing curtains, warmed Alaskan olive-pine needle
    reflectance, separated direct-sun and sky AO, darkened black spruce bark. White spruce at 6/20/60 m and
    black spruce improved dramatically, but two issues remained: (1) sunk natural forest spruces (`sunk=0.42`
    in `plants.rs`) still showed a bare sky gap below the apex tuft, and (2) distant impostors beyond ~250 m
    vanished completely.
  - Round 3 root-cause & fixes: traced the vanished impostors to `scenery.wgsl` (`if (made_of >= LODGE_GLASS)`
    in `vs` was overwriting `IMPOSTOR = 25u` `0..1` UVs with world metres!), gated it with
    `made_of != IMPOSTOR`, restored the full `2048..1` mip chain with gradient clamping in `sample_impostor`
    and `sample_bough` so cells never merge across borders, added grazing-angle card fade to remove 6 m
    hairlines, nested the tapering apex leader deeply into upper whorls, softened the black spruce notch,
    and tuned impostor albedo/AO to match near 3D crowns.
  - Round 3 visual check & 60 km/h motion: 500 m woods now read as a solid dark-green and snow-flecked body
    with crisp spruce tips against the sky and snow in the gaps; 6/20/60/150 m white and black spruces hold
    up across winter, summer, side sun, backlit, overcast, and dusk; 24-frame drive-past at 60 km/h
    (`sheet-motion.png`) shows steady frame-to-frame motion (mean diff 8.46/255, peak 9.63/255) with no pop
    or sparkle. `guns player` 1920x1080 `alaska-palmer-30.png` on both Mac and TV shows dark snow-dusted
    spruce woods replacing the pale smooth cones.
- Final cost & budgets (after Round 3, 960x540):
  - Combined WebP sheets in `core/assets/scenery/scenery.gws`: **793.8 KB (0.813 MB)** (`tree_color.webp`
    249.6 KB, `tree_detail.webp` 389.8 KB, `tree_snow.webp` 154.4 KB) — under the 1.5 MB sheet budget.
  - TV `alaska-palmer`: land 768,822 tris (105 calls), scenery **169,633** tris (46 calls, 9,577 inst) vs
    204,786 before (**-17.2%** scenery tris, same/more instances).
  - TV `woods-edge-20m`: land 619,399 tris (96 calls), scenery **72,411** tris (58 calls, 6,278 inst) vs
    156,122 before (**-53.6%** scenery tris).
  - TV `woods-edge-60m`: land 611,964 tris (88 calls), scenery **64,982** tris (50 calls, 5,897 inst) vs
    140,353 before (**-53.7%** scenery tris).
  - TV `woods-edge-150m`: land 620,500 tris (90 calls), scenery **72,153** tris (52 calls, 5,284 inst) vs
    154,556 before (**-54.0%** scenery tris).
  - Mac `alaska-palmer`: land 1,117,012 tris (128 calls), scenery **287,947** tris (60 calls, 14,228 inst) vs
    735,177 before (**-60.8%** scenery tris).
  - Mac `woods-edge-20m`: land 1,253,022 tris (118 calls), scenery **443,738** tris (74 calls, 23,448 inst) vs
    758,260 before (**-41.5%** scenery tris).
  - Mac `woods-edge-60m`: land 1,198,799 tris (118 calls), scenery **389,515** tris (74 calls, 22,914 inst) vs
    722,859 before (**-46.1%** scenery tris).
  - Mac `woods-edge-150m`: land 1,089,623 tris (106 calls), scenery **278,906** tris (62 calls, 21,633 inst)
    vs 624,969 before (**-55.4%** scenery tris).
- What is still imperfect / left undone:
  1. At 6 m close-up (`white-spruce-winter-6m.png`), high-contrast dark needle dots along the holdout edge of
     the snow cushion and layered card intersections remain visible if inspected straight into the trunk.
  2. A few young/sunk forest spruces still show a slight narrow waist on the top one or two whorls against
     bright sky, and some distant black-spruce impostors have slightly rounded lollipop club-tops.
  3. Distant impostors still sit slightly darker in deep shadow than near 3D crowns under overcast cloud;
     a small final albedo/AO lift was applied in `scenery.wgsl` after Round 3.
  4. Birch, cottonwood/poplar, and low bushes still use the existing procedural leaf-grid crowns (Step 5 left
     for a follow-up; coastal redwoods already share the new baked `conifer.rs` boughs).
  5. All performance checks here were geometry and asset-size measurements on software rendering, not real
     Apple TV GPU frame-time measurements.
