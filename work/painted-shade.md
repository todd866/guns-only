title: Precomputed sky shade in every cockpit and cabin
area: tools
rank: 100
size: 3h
state: done
needs:
skills: rust, shaders
files: core/crates/guns-models/ core/crates/guns-render/src/shaders/ core/crates/guns-tools/src/shade.rs core/assets/models/
branch: sub/shade
---
## Why

Cockpits and vehicle cabins read like evenly lit plastic because every file-loaded model leaves its per-corner sky occlusion byte at zero, and procedural cabins have flat unoccluded corners. Precomputing sky visibility and one-bounce light per corner gives footwells, undersides of dashboards, switches, panel gaps, collars and seats grounded depth at zero added render passes.

## Good looks like

- `guns shade MODEL.glb` casts at least 256 deterministic cosine-weighted hemisphere rays per corner against a BVH of fixed geometry, attenuating by distance, passing through clear glass, softening tinted glass, excluding moving parts from darkening fixed parts behind them, and returning one bounce of sky light off lit surfaces.
- Large flat faces where midpoint or centroid shade differs by more than 0.12 are adaptively subdivided without cracks, within 15% added triangles and inside the asset size budgets.
- Cockpits and cabins weaken sky light and sky reflections by the precomputed shade while keeping direct sunlight intact, warming deep shade without going pure black, keeping night lamps and screens legible, and leaving outdoor surfaces in the open unchanged.
- Every shipped cockpit `.glb` carries `_SHADE` with a verified corner fingerprint; procedural vehicles, boats and people carry matching 256-ray shade pre-baked into `living_shade.bin` so build time stays well under 5 ms per shape.

## Measurements

### Shipped cockpits (`guns shade`, 256 rays, 64 bounce rays)

| Model | Bytes before | Bytes after | Tris before | Tris after | Growth | Bake time | Fingerprint |
|---|---:|---:|---:|---:|---:|---:|---|
| `cockpit.glb` | 2,248,892 | 1,714,816 | 47,386 | 54,339 | +14.7% | 7.72 s | `5e2be0d5508ae58c` |
| `cub_cockpit.glb` | 35,068 | 45,516 | 1,035 | 1,189 | +14.9% | 0.20 s | `2e8186c725d27e2d` |
| `gunship_cockpit.glb` | 529,884 | 389,544 | 7,722 | 8,854 | +14.7% | 1.53 s | `8939b47f920e95e2` |
| `heron_cockpit.glb` | 1,018,028 | 802,664 | 26,896 | 30,726 | +14.2% | 5.31 s | `2f960ee6a1a1fedd` |
| `swift_cockpit.glb` | 498,500 | 387,724 | 11,794 | 13,386 | +13.5% | 1.30 s | `33b8807ae108aad6` |

Packing shaded cockpit attributes with `I16` positions (using per-node `extras.size`), `I16` normals, original UV encoding, and `U8` `_SHADE` saved 990 kB across the five cockpits:

- `core/assets`: 79,547,618 B -> 78,557,510 B (budget: 80 MB)
- `core/assets/models`: 21,972,203 B -> 20,982,095 B (budget: 22 MB)

### Procedural vehicles, boats and people (`guns shade living`, 256 rays)

Running raytracing at startup took 2,817 ms total (up to 537 ms for the Kodiak cab and 420 ms for the rally cab). Pre-baking all 92 entries (cars, trucks, Kodiak, rally car, tourer, coupe, plough, kart, snowmobile, boats and people at TV/Mac/far levels) into `core/crates/guns-models/src/living/living_shade.bin` (71,467 B) and replaying the recorded edge splits + shade bytes at load time cut single-threaded build time across every shape to well under 1 ms (`guns shade bench`):

| Shape | TV tris (before -> after) | Mac tris (before -> after) | Build time before (TV / Mac) | Build time after (TV / Mac) |
|---|---:|---:|---:|---:|
| `TruckCab` (Kodiak) | 695 -> 700 (+0.7%) | 795 -> 912 (+14.7%) | 436.84 / 537.24 ms | 0.37 / 0.50 ms |
| `RallyCab` | 552 -> 552 (+0.0%) | 1,648 -> 1,743 (+5.8%) | 91.30 / 420.12 ms | 0.12 / 0.66 ms |
| `TourCab` | 678 -> 699 (+3.1%) | 678 -> 777 (+14.6%) | 254.19 / 272.16 ms | 0.23 / 0.29 ms |
| `NorthCab` | 682 -> 699 (+2.5%) | 682 -> 780 (+14.4%) | 204.44 / 218.82 ms | 0.25 / 0.31 ms |
| `Plough` | 602 -> 692 (+15.0%) | 602 -> 692 (+15.0%) | 144.71 / 143.49 ms | 0.33 / 0.33 ms |
| `Kart` | 632 -> 699 (+10.6%) | 632 -> 699 (+10.6%) | 132.01 / 134.72 ms | 0.27 / 0.27 ms |
| `SledHull` | 546 -> 626 (+14.7%) | 546 -> 626 (+14.7%) | 100.94 / 96.84 ms | 0.12 / 0.12 ms |
| `Explorer` | 3,924 -> 3,924 (+0.0%) | 4,748 -> 4,748 (+0.0%) | 108.41 / 128.98 ms | 0.32 / 0.51 ms |
| `Person` | 690 -> 690 (+0.0%) | 690 -> 690 (+0.0%) | 10.23 / 10.23 ms | 0.07 / 0.08 ms |
| All shapes combined | — | — | 2,279.44 / 2,817.08 ms | 14.66 / 13.10 ms |

### Frame time

No GPU is available on this Linux worker, so real frame-time measurements on Apple TV 4K and MacBook Air could not be taken here. Per frame, the change adds zero render passes, zero textures, and zero extra vertex-buffer bytes (reusing `Place.owner[3]` and `Corner.color[3]`); geometry cost is at most +15% triangles on close cockpit/cabin meshes and a few fragment ALU operations in `jet.wgsl` and `life/body.wgsl`.

## What the pictures showed (three rounds)

All 68 matched seat views (fighter, gunship, Heron, Swift, Cub, Kodiak, rally car, tourer, coupe, plough, kart, snowmobile, explorer, and exterior fighter check; front/down/left/right and sun-front/sun-behind/overcast/dusk/night) were rendered in software to `core/target/shade/` and inspected at full size across three rounds:

- **Round 1**: Footwells, dashboard undersides, behind steering wheels, switch recesses, quilted Heron walls, and the explorer's collar/armpits gained clear depth. The outdoor fighter check matched the baseline bit-for-bit (0 changed bytes). Two defects stood out: (1) `swift-night` and `cub-night` were too bright because the night spill offset used body coordinates instead of eye-relative coordinates and did not clamp light beige/grey albedo response; (2) dark matte fighter/gunship instrument surrounds went slightly too dark under the glare shield, and `gunship-night` was nearly silhouetted because moonlight mode lowers auto-exposure.
- **Round 2**: Fixed `jet.wgsl` to compute night spill from eye-relative body coordinates for both cockpit and canopy rows, clamped albedo response on bright interior paints, raised the daytime sky-scaled warm cabin bounce floor slightly, and switched procedural vehicles/boats/people to the pre-baked 256-ray `living_shade.bin`. `swift-night`, `cub-night`, `heron-night`, `fighter-night`, Kodiak, rally, tourer, coupe, kart, and snowmobile all read cleanly with smooth transitions, no blotches, no triangle stripes, and no dirt on glass. `gunship-night` remained too dark under moonlight exposure.
- **Round 3**: Added a moonlight exposure scale (`1.0 + 4.5 * driving_dark()`) to cockpit night spill in `jet.wgsl`. `gunship-night` now shows MFD bezel buttons, the centre switch stack, pilot grips, and the glare-shield lip clearly while keeping recesses dark, with `fighter-night` unchanged from Round 2.

### What is still weak

- `Plough` has a bright yellow horizontal cab deck directly below the dash whose pre-existing geometry sits flush across the lower cab opening; shade now breaks cleanly under the dash lip, though the open central deck still reads bright under direct sun.
- `TruckCab` at TV detail (`detail = 0`) starts at 695 of its 700-triangle budget, leaving only 5 triangles for adaptive subdivision (Mac detail gets +117 triangles); TV Kodiak still receives full 256-ray vertex shade across every cab corner.
- `airlifter_open.glb` is an exterior aircraft mesh (`outdoors = 1.0`, no player cockpit seat) and was left unshaded so nothing outside darkens.
- Hardware GPU frame-time verification on Apple TV 4K and MacBook Air remains to be run on device.

## Prove it

- `cargo test --locked --profile quick -p guns-models -p guns-render -p guns-tools`
- `cargo test --locked --profile quick -p guns-app -p guns-tools`
- `cargo clippy --locked --no-deps --all-targets --profile quick -p guns-models -p guns-tools -p guns-app -- --deny warnings`
- `cargo clippy --locked --no-deps --package guns-web --target wasm32-unknown-unknown -- --deny warnings`
- `python3 tools/gate`
- Before/after full-size pictures of every seat under `core/target/shade/` inspected across directions and times of day.

## After a cockpit is rebuilt

The scripts that build a cockpit write it without shade. Afterwards, in `core`: `guns shade assets/models/NAME_cockpit.glb`
once (a second time would divide the faces again;
`--grow 2` for the attack helicopter, which is near its 30,000 faces, `--grow 0` for the trainer, whose old card on the
knee the game finds by where corners lie), and `guns shade living` when a car, boat or person has changed shape.
The tests of `guns-models` say so when either was forgotten.

When this was joined with the rebuilt cockpits, each aircraft kept its own floor of light, by day and by night, and
the shade here only weakens and warms what comes from the sky. Where the shade is open the picture is as it was.
