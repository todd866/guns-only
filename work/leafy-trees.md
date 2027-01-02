title: Leafy trees that are not popcorn
area: world
rank: 11
size: 5h
state: done
branch: sub/leaf-trees
needs:
skills: art rust
files: core/crates/guns-render/src/land/broadleaf.rs core/crates/guns-render/src/land/plants.rs core/crates/guns-render/src/land/bake.rs core/crates/guns-render/src/land/kit.rs core/crates/guns-render/src/land/crowd.rs core/crates/guns-render/src/land/mod.rs core/crates/guns-render/src/shaders/land/scenery.wgsl core/crates/guns-tools/src/trees.rs tools/workshop/trees/ core/assets/scenery/scenery.gws
---
## Why
The game opens over a canyon in autumn. Its conifers were rebuilt and read as real spruce woods, while
its broadleaf trees and bushes are still smooth low-poly faceted balls tinted in bright yellow, orange,
and green, so a wood seen from a jet or a road looks like a tray of popcorn. Replace every broadleaf tree
and bush with baked 3D twig sheets, multi-clump crowns on real forked limbs, quiet stand-cohesive colour,
and 8-side + 2-from-above distant impostors at lower triangle and alpha-dot cost on Apple TV.

## Good looks like
- Six true 3D broadleaf twigs modelled by rule in Blender (`tools/workshop/trees/bake_broadleaf.py`):
  four seen from the side (cottonwood, oak, birch, bush) and two from above (broad, airy), hundreds of
  individual petioled leaves each with sky holes, plus bare winter twigs, sparse few-leaves-left, and
  winter rime/snow from the exact same woody skeleton. Colour stays out of the sheets.
- Close crowns in `broadleaf.rs` built from 5 to 9 asymmetric clumps of different sizes on real forked
  limbs, with open gaps showing sky and wood, darker interior and flat/hollow underside, crooked top,
  and one thinner windward side; distinct outlines for cottonwood, oak, birch, willow, young whip sapling,
  and multi-stemmed bush.
- Quiet, natural stand-cohesive autumn palette (ochre, straw, rust, olive; rare burnt orange), warm gold
  along water, russet on dry slopes, within-crown top/sunlit turn gradient, varied deep greens in summer,
  and purple-brown bare twig haze with white frost/rime in winter.
- Distant trees from ~80 m (TV) / ~170 m (Mac) built from 3 side pentagon cards + 2 overhead hexagon cards
  (17 tris, then 10 tris) baked from the finished 3D species (`bake_broadleaf_impostors.py`), keeping
  depth and shaded gaps from a jet looking 20 degrees down and crossfading without jump or sparkle.
- Sheets grow by at most 0.8 MB inside `core/assets/scenery/scenery.gws`; TV triangles, draw calls, and
  dots for canyon low over forest and wood's edge at most as before; 24-frame fly-past at 250 knots and
  drive-past at 60 km/h neither sparkle nor pop.

## Prove it
- `guns player core/target/leaf/after/mac 1920x1080 mac canyon-photographs,canyon-about` and `tv`
- `guns trees core/target/leaf/after/trees-tv 960x540 tv counts` and `mac leaf` and `leaf-motion`
- `python3 tools/gate`
- `cargo test --locked --profile quick -p guns-render -p guns-app -p guns-tools`
- `cargo clippy --locked --workspace --all-targets --profile quick -- --deny warnings`
- `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`

## Log
- 2 January 2027 (Step 1 — Look): Compared today's canyon woods (`before/mac/canyon-photographs-05.png`,
  `before/trees-mac/canyon-forest-75m.png`, `before/trees-mac/canyon-forest-300m.png`) against Wikimedia
  Commons aerial and road photographs of river and mixed autumn woods. Five worst differences:
  1. Smooth faceted popcorn balls with loose floating triangle sprays instead of branching 5-9 clump
     crowns on real forked limbs with open sky and shadow gaps.
  2. Uniform salt-and-pepper yellow/orange/green tinting per tree instead of broad natural stands
     (quiet ochre/gold, olive-green beside it, russet on dry slopes, gold along water) and within-crown
     top/sunlit turn gradients.
  3. No species character: cottonwood, oak, birch, and bushes collapse into nearly identical round blobs,
     lacking split-stemmed broad cottonwoods, low wide gnarled oaks, slender white-stemmed drooping
     birches, thin whip saplings, and multi-stemmed bushes.
  4. No individual leaf structure, woody twig filigree inside the canopy, or warm backlit edge glow.
  5. Distant trees from 75 m and 300 m up looking 20 degrees down collapse into solid round blobs with
     no overhead clump depth or shaded crevices.
- Baseline counts (960x540, before):
  - TV `canyon-forest-75m`: land 699,019 tris (69 calls), scenery 442,679 tris (65 calls, 19,644 inst),
    dots 1,528,060 (alpha 856,104)
  - TV `canyon-forest-300m`: land 540,190 tris (33 calls), scenery 344,350 tris (30 calls, 19,852 inst),
    dots 534,705 (alpha 257,341)
  - TV `canyon-edge-20m`: land 1,095,153 tris (86 calls), scenery 802,973 tris (80 calls, 25,499 inst),
    dots 2,570,708 (alpha 1,243,594)
  - TV `canyon-edge-60m`: land 1,053,561 tris (88 calls), scenery 761,381 tris (82 calls, 25,407 inst),
    dots 1,682,730 (alpha 438,807)
  - TV `canyon-edge-150m`: land 984,059 tris (66 calls), scenery 687,271 tris (60 calls, 25,100 inst),
    dots 1,001,881 (alpha 208,551)
  - Mac `canyon-forest-75m`: land 1,668,075 tris (105 calls), scenery 1,224,987 tris (101 calls, 32,472 inst),
    dots 5,318,070 (alpha 3,290,762)
  - Mac `canyon-forest-300m`: land 1,363,167 tris (74 calls), scenery 1,082,079 tris (71 calls, 33,854 inst),
    dots 2,461,226 (alpha 1,355,535)
- 2 January 2027 (Steps 2-5): Built Blender broadleaf twig baker (`bake_broadleaf.py`: 4 side twigs +
  2 top twigs with individual petioled 3D leaves, bare woody filigree, sparse marcescent leaves, and
  continuous rime/snow ribbons) and 4-species impostor baker (`bake_broadleaf_impostors.py`: 8 side views
  + 2 overhead views per species). Implemented `broadleaf.rs`, 2-layer `D2Array` upload with
  coverage-preserving mips in `bake.rs`/`mod.rs`/`kit.rs`, stand-cohesive quiet autumn/summer colour in
  `plants.rs`, and broadleaf/winter/backlit shading in `scenery.wgsl`.
- 2 January 2027 (Round 1 -> Round 2): Inspected Round 1 Canyon aerial, edge, and specimen views at full
  size and fixed five defects:
  1. Broadleaf twigs looked coarse at 6 m and `top_airy` clipped on the edge -> re-baked 25% finer leaves
     at 1.45x higher density (~800-1,350 3D leaves/twig) and fixed `top_airy` margins; quantized WebP
     alpha to keep Layer 1 broadleaf sheets at 714.6 KB (0.732 MB growth, within the 0.8 MB budget;
     total 6 sheets in `scenery.gws` = 1.545 MB; `core/assets` = 85.1 MB / 87 MB).
  2. Distant impostors looked like sunken pointed yellow tents and inflated TV alpha-tested dots ->
     reduced forest broadleaf `sunk` from 0.68 to 0.36, replaced pentagons with narrow-foot flat-rounded
     6-vertex silhouettes, and tightened TV overhead cards.
  3. All low valley slopes turned bright yellow because `by_water` fired below 260 m elevation and
     `warm_top` tinted green/russet stands yellow -> restricted `by_water` to real water banks and kept
     within-crown top/sunlit turns faithful to each stand's own hue (olive stays olive-gold, russet
     stays russet).
  4. Added `sapling_a`/`sapling_b` items added +2/+3 TV draw calls -> mapped `birch_b` to `Kind::Sapling`
     (thin whip young birch) with zero extra batches.
  5. Close trunks forked from one spoke-hub point -> rebuilt with ascending curved trunks, golden-angle
     staggered limb attachment heights, and a split secondary cottonwood leader.
- 2 January 2027 (Round 2 -> Round 3): Inspected Round 2 Canyon aerial, edge, summer, winter, backlit,
  and cottonwood renders at full size and fixed four defects:
  1. Distant cottonwood and birch impostors looked like narrow vertical pillars/cigars because the square
     256x256 baked cells only held trees across `u = [0.215, 0.781]` (cottonwood) and `[0.242, 0.754]`
     (birch) while the card mapped `u = 0.04..0.96` onto `side_hw` -> cropped impostor UVs tightly to each
     species' measured non-empty `(u_half, v_bot, v_top)` footprint and mapped `Kind::Willow` to `SP_OAK`.
  2. Straight horizontal limb sticks poked cleanly past foliage at 6 m and 20 m -> ended limbs inboard
     inside their foliage clumps (80% reach), tapered thinner, broadened cottonwood (`spread = 0.43 * tall`),
     and distributed sapling clumps along the whip stem.
  3. Russet stands on dry slopes read slightly too orange -> muted russet/rust tones in `plants.rs` and
     `scenery.wgsl`.
  4. Merged identical `far` and `beyond-PLAIN` draw batches in `crowd.rs` when `count == plain`, cutting
     11-14 TV draw calls on Canyon and 4-6 on Alaska with zero visual change.
- 2 January 2027 (Round 3 -> Round 4): Inspected all Round 3 Canyon hero views, `cottonwood`, `oak`,
  `birch`, and `bush` (autumn/summer/winter/backlit), plus 24-frame motion sheets (`sheet-flypast-250kt.png`
  and `sheet-drivepast-60kmh.png`) at full size. Fixed oak outer-leaf shoulder clipping by widening
  `side_twig_hex` UV shoulders (`0.02..0.98`, `0.28..0.80`) and lowered birch's lowest limb attachment
  (`u0 = 0.28`) so clumps drape further down the white stem. Inspected full `1920x1080` `guns player`
  Canyon views (`after/mac/canyon-photographs-{05,30}.png` and `after/tv/canyon-photographs-05.png`)
  side-by-side with `before/mac`.
- Final counts (960x540, TV — same tree counts and sight distances, all strictly below baseline):
  - TV `canyon-forest-75m`: tris 442,679 -> 227,597 (-48.6%), calls 65 -> 52 (-13), dots 1,528,060 -> 1,323,834 (-13.4%)
  - TV `canyon-forest-300m`: tris 344,350 -> 229,238 (-33.4%), calls 30 -> 16 (-14), dots 534,705 -> 500,146 (-6.5%)
  - TV `canyon-edge-20m`: tris 802,973 -> 388,995 (-51.6%), calls 80 -> 68 (-12), dots 2,570,708 -> 1,874,277 (-27.1%)
  - TV `canyon-edge-60m`: tris 761,381 -> 367,761 (-51.7%), calls 82 -> 70 (-12), dots 1,682,730 -> 1,215,020 (-27.8%)
  - TV `canyon-edge-150m`: tris 687,271 -> 351,549 (-48.8%), calls 60 -> 49 (-11), dots 1,001,881 -> 768,572 (-23.3%)
  - TV Alaska conifers unchanged in triangles (`alaska-palmer` 169,989, `woods-edge-*` 64,962-72,624) and
    down 4-6 draw calls per view.
  - Motion stability (Mac, 960x540): 24-frame fly-past at 250 kt mean diff 25.68/255, peak 27.82/255
    (1.08x peak/mean, no pop or sparkle); 24-frame drive-past at 60 km/h mean diff 12.32/255, peak
    12.99/255 (1.05x peak/mean, smooth parallax, no sparkle).
- Still imperfect / left to note honestly (Round 1):
  1. Close-up trunks at 6 m still use smooth vertex-coloured tapered tubes rather than bark-normal mapped
     cylinders, so the lower trunk of a cottonwood or oak looks smooth very close up (birch's pale trunk
     with dark foot reads well, though subtle horizontal lenticels are not textured).
  2. Looking very closely at isolated trees from 20 m (`cottonwood-autumn-20m.png`), individual side twig
     cards can occasionally betray their planar angle when a gap opens straight onto an oblique card,
     though in a wood or in motion this blends naturally.
  3. On `canyon-edge-autumn-500m.png`, a couple of isolated young birch saplings (`birch_b`) out on the
     open plain still look noticeably tall and spindly against the bright sky.
  4. All renders and dot estimates were produced on software SwiftShader on Linux; real Apple TV GPU frame
     time has not been measured on device hardware (only triangle, draw-call, and rasterized-dot counts).
- 2 January 2027 (Second round — stop looking like cut paper):
  - Compared the six worst Round 1 views (`canyon-edge-autumn-20m`, `cottonwood-autumn-20m`,
    `canyon-edge-autumn-6m`, `canyon-edge-summer-20m`, `canyon-forest-75m`, `canyon-edge-autumn-500m`)
    side-by-side with Wikimedia Commons photographs of cottonwood, oak, paper birch, bark, summer June
    deciduous crowns, and autumn mixed woods.
  - Re-baked all six 3D broadleaf twigs (`bake_broadleaf.py`) with quarter-area leaves in loose sprays
    (45–60% open sky holes inside each hex hull, strong 3D normal tilt and per-leaf lightness/turn
    contrast, strictly confined inside each card's hexagonal polygon so no card border clips outer leaves)
    and baked two seamless tileable bark strips (deeply furrowed grey-brown cottonwood/oak bark at cell
    `(5,3)` and chalk-white horizontal-lenticel/dark-banded paper birch bark at cell `(7,3)` with 16 px
    periodic wrap borders) into Layer 1 of `scenery.gws` (`4.002 MB -> 4.179 MB`, **+0.177 MB**, well
    within the +0.5 MB budget; `core/assets` = 83 MB / 87 MB).
  - Rebuilt all broadleaf crowns (`broadleaf.rs`, `scenery.wgsl`, `bake.rs`, `kit.rs`, `plants.rs`):
    - Cottonwood, oak, birch, willow, sapling, and bush crowns start at a third of tree height or lower
      (10–18 varied clumps on forking bark-textured limbs, split leaders carrying their own sub-crowns,
      and full low-starting lacy meadow birches on `birch_b`).
    - Replaced large flat slabs with more, smaller, tightly cut cards mixed in 3D pitch/yaw/roll, each
      darkened by whole-crown ellipsoidal depth and height below the top (`in.color.a`) and shaded from
      the whole crown's normal (`crown_lit`) blended with per-leaf normals for bright/dark leaf speckling,
      with per-card lightness and autumn-turn variation.
    - Backlit transmission glows warmly only for leaves between the eye and the sun (`dot(v, sun) > 0`),
      while leaves turned away go dull; June summer leaves are darker, greyer, and bluer, brightening
      warmly only where sunlight shines through; autumn woods are mostly straw and dull yellow with green
      stands left in them, keeping orange and red to single trees and short localised stretches.
    - Re-baked all four species' far impostors (`bake_broadleaf_impostors.py`) from the new 3D trees and
      matched measured non-empty UV footprints so close -> middle -> far transitions stay seamless.
  - Visual inspection across three full rounds (`target/leaf2/r1..r3/mac`):
    - Round 1 -> Round 2: fixed bare un-leafed split leader tips and lower limbs below `crown_base`,
      darkened cottonwood/oak bark from pale driftwood to weathered grey-brown, widened birch and lower
      cottonwood crowns, and lifted cool sky bounce on the shaded side of crowns so isolated trees don't
      crush to black.
    - Round 2 -> Round 3: replaced flat per-triangle birch foot darkening with a smoothly interpolated
      height gradient along the trunk (`in.bough.y`) feathered with bark noise to eliminate the straight
      dark ring at the birch base, widened grazing-card fade (`0.09..0.26`) to remove oblique edge streaks
      and winter bar artifacts, and tucked split-leader tips inboard inside foliage.
  - Final Round 2 TV counts (960x540, all strictly under the "Before" column on tris, calls, and dots):
    - TV `canyon-forest-75m`: 227,965 tris (<= 442,679), 52 calls (<= 65), 1,382,271 dots (<= 1,528,060)
    - TV `canyon-forest-300m`: 229,514 tris (<= 344,350), 16 calls (<= 30), 522,321 dots (<= 534,705)
    - TV `canyon-edge-20m`: 394,801 tris (<= 802,973), 68 calls (<= 80), 2,268,552 dots (<= 2,570,708)
    - TV `canyon-edge-60m`: 369,977 tris (<= 761,381), 70 calls (<= 82), 1,353,848 dots (<= 1,682,730)
    - TV `canyon-edge-150m`: 352,085 tris (<= 687,271), 49 calls (<= 60), 824,649 dots (<= 1,001,881)
    - TV Alaska conifers unchanged (`alaska-palmer` 170,253 tris / 36 calls; `woods-edge-*` 64,982–72,813 tris).
  - Motion stability (Mac, 1024x576):
    - 24-frame fly-past at 250 kt: mean diff 20.92/255, peak diff 21.58/255 (1.03x peak/mean, no pop/sparkle).
    - 24-frame drive-past at 60 km/h: mean diff 14.04/255, peak diff 14.48/255 (1.03x peak/mean, no pop/sparkle).
  - Still imperfect / left to note honestly (Round 2):
    1. Very close up at 6 m (`cottonwood-autumn-6m.png`), a couple of upper split-leader forks still show
       straight tapered woody geometry behind the translucent leaf sprays where real branches would twist
       into many fine woody sub-twigs.
    2. On an isolated frosted cottonwood in winter (`cottonwood-winter-20m.png`), a few faint darker twig
       strokes remain visible near the top perimeter where rime is thinner on angled cards.
    3. All renders and dot estimates were produced on software SwiftShader on Linux; real Apple TV 4K and
       MacBook Air GPU frame times have not been measured on hardware.
