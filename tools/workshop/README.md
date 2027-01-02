# Workshop: parts shelf, layouts, and builder

This folder builds cockpits and vehicle interiors from real-scale reusable parts rather than one-off scripts.

- **`parts/`** — the shelf of real-scale Blender part builders (`instruments.py`, `controls.py`, `structure.py`, `larger.py`, `shells.py`), plus `sheet.py` (Cycles contact sheets beside a hand-sized 185 × 85 mm scale) and `atlas.py` (Pillow/NumPy preview screen and PBR atlas generator).
- **`layouts/`** — declarative TOML layouts (`pickup.toml`, `rally.toml`) specifying part type, position in millimetres from the design eye, orientation, mount, moving-part nodes, options, and lettering.
- **`build.py`** — reads a layout TOML, builds the scene in Blender 5.2, strictly validates placement (overlaps, floating/unattached parts, parts turned away from the eye), renders a fast `--look` preview from the seat, saves the `.blend`, and hands off to `finish.py` when joined (or exports quantized GLB + WebP PBR textures with `--export`).
- **`materials.py` / `finish.py`** — material recipes and texture baking pipeline joined alongside this half.
- **`truth.py`** — film-quality Cycles reference render of any finished `.glb` + `_color.webp` + `_detail.webp` from the seat.

## Coordinate frame

- **Layout files (`layouts/*.toml`)** use game-file axes in **millimetres** from the design eye `(0, 0, 0)`:
  `+x` left, `+y` up, `+z` forward.
- **Shelf parts (`parts/*.py`)** are built in local **metres** in Blender axes:
  `+X` left, `-Y` forward (depth into panel), `+Y` back toward the eye (front faces `+Y`, mounting plane at `Y = 0`), `+Z` up.
- **GLB files** use glTF axes in metres (`+x` left, `+y` up, `+z` forward, eye at origin), quantized to signed 16-bit positions scaled by `node.extras.size` (`real = i16 / 32767 * size`), matching `core/crates/guns-models/src/lib.rs` and `truth.py`.

## Commands

Run from the repository root:

```sh
# Render Cycles contact sheets of every part on the shelf beside a hand-sized scale:
blender -b --factory-startup -t 12 --python-exit-code 1 --python tools/workshop/parts/sheet.py -- core/target/shop/shelf

# Fast Cycles preview from the seat (< 1 min) after strict placement validation:
python3 tools/workshop/build.py pickup --look
python3 tools/workshop/build.py pickup --look --views      # seat + wide + cluster + lower

# Build and check light (TV) and full LOD triangle budgets, saving .blend (and running finish.py when present):
python3 tools/workshop/build.py pickup --lod light
python3 tools/workshop/build.py pickup

# Export quantized GLB + WebP textures directly (fallback until finish.py is joined):
python3 tools/workshop/build.py pickup --export

# Film-quality truth render of the exported pickup cab:
blender -b --factory-startup -t 12 --python-exit-code 1 --python tools/workshop/truth.py -- \
    core/assets/models/pickup_cab.glb core/assets/models/pickup_cab_color.webp core/assets/models/pickup_cab_detail.webp \
    core/target/shop/pickup_truth.png 1.5 0.08 0.0
```

A part that loses too much in the lighter model (a wheel's rim against the road) is taken whole from the full one:

    python3 tools/workshop/transplant.py core/assets/models/pickup_cab.glb core/assets/models/pickup_cab_light.glb wheel
    core/target/quick/guns shade core/assets/models/pickup_cab_light.glb --grow 0

## Shelf inventory

Every part function accepts `lod="full"` or `lod="light"`, uses real-world millimetre dimensions, rounds silhouette edges with 2–3 bevel segments and weighted normals, and assigns workshop recipe names (`base[:#rrggbb[,wear]]`) to its material slots:

- **Instruments (`parts/instruments.py`)**: `round_gauge` (80 / 57 / 40 mm or custom, bezel, gasket, glass, separate `screen` face, optional 3D needle), `mfd_screen` (12 mm perimeter push buttons), `warning_strip`, `digital_window`, `compass`.
- **Controls (`parts/controls.py`)**: `toggle_switch` (`bare`, `guarded`, `lever_lock`), `rotary_selector`, `knurled_knob`, `pointer_knob`, `push_button`, `lit_push_button`, `thumb_wheel`, `circuit_breaker`, `cb_panel`, `ball_lever`, `t_handle`, `guarded_handle` (`hazard` stripes), `key_switch` (with separate `key` node), `slider_control`.
- **Structure (`parts/structure.py`)**: `rail_plate` (146 mm on rails with quarter-turn fasteners), `blank_plate`, `vent_grille`, `louvre`, `grab_handle`, `hinge`, `rivet_row`, `screw`, `bracket`, `tube_joint` (with weld collar & gusset), `stitched_edge`, `panel_seam`, `hose_clamp`, `wire_loom`, `speaker_grille`, `map_pocket`, `fire_bottle`, `seat_belt`.
- **Larger & cabin props (`parts/larger.py`)**: `stick_grip` (`fighter`, `trainer`, `bush`), `throttle_quadrant`, `cyclic_collective` (`cyclic`, `collective`), `pedals` (`car`, `rudder`), `steering_wheel` (`truck`, `sport`, `kart`), `column_stalks`, `gear_lever` (`column`, `floor`, `range`), `hand_brake` (`lever`, `foot`), `seat` (`truck_bench`, `rally_bucket`, `ejection`, `bush`), `sun_visor`, `rearview_mirror`, `door_card`, `air_vent`, `radio_unit`, `heater_controls`, `glove_box`, `cup_holder`, `two_way_radio`, `thermos`, `work_gloves`, `folded_map`, `rubber_floor_mat`, `wiper_arm`.

## Layout validation rules

`build.py` never silently skips a misplaced part. It exits non-zero naming every offending part for:

1. **Overlap** (`ERROR [overlap]`): two placed parts whose geometry intersects beyond tolerance (unless explicitly mated via `mount` or `allow_overlap`).
2. **Floating / unattached** (`ERROR [floating]`): a part more than `max_gap_mm` from the vehicle shell or another placed part.
3. **Turned away from the eye** (`ERROR [facing]`): a `facing = "eye"` part whose front (`+Y` local) points away from `(0, 0, 0)`.
4. **Budget** (`ERROR [budget]`): exceeding `full_tri_budget` or `light_tri_budget`.

## Pickup cab (`pickup_cab.glb`) moving parts & screens

All coordinates are in glTF metres (`+x` left, `+y` up, `+z` forward) relative to the driver's eye (`(-0.40, 1.46, -0.22)` in car-floor axes). Each moving node has its local origin at its hinge/pivot and carries `axis`, `min_deg`, `max_deg` in `node.extras`:

| Node | Role | Pivot (glTF m) | Axis / Travel |
|---|---|---|---|
| `wheel` | Steering wheel (R = 190 mm, 24° tilt) | `(0.000, -0.338, 0.560)` | Column axis, ±540° |
| `stalk_left` | Left turn / wiper column stalk | `(0.038, -0.380, 0.651)` | `[0, 0, 1]`, ±18° |
| `stalk_right` | Right cruise / wiper column stalk | `(-0.038, -0.380, 0.651)` | `[0, 0, 1]`, ±18° |
| `gear_lever` | Floor manual gearstick | `(-0.355, -0.758, 0.520)` | `[1, 0, 0]` ±14° / `[0, 0, 1]` ±12° |
| `range_lever` | 4WD Hi/N/Lo range lever | `(-0.485, -0.758, 0.595)` | `[1, 0, 0]`, ±15° |
| `hand_brake` | Parking brake lever | `(-0.265, -0.762, 0.310)` | `[1, 0, 0]`, 0..32° |
| `needle_speed` | Speedometer needle (0–120 mph) | `(-0.086, -0.334, 0.796)` | `[0, 0, 1]`, ±130° |
| `needle_rpm` | Tachometer needle (0–5000 rpm) | `(0.086, -0.334, 0.796)` | `[0, 0, 1]`, ±130° |
| `needle_fuel` | Fuel level needle | `(0.166, -0.342, 0.796)` | `[0, 0, 1]`, ±130° |
| `needle_temp` | Coolant temperature needle | `(-0.166, -0.342, 0.796)` | `[0, 0, 1]`, ±130° |
| `wiper_left` | Driver windscreen wiper | `(0.020, -0.296, 1.265)` | `[0, 0, 1]`, 0..82° |
| `wiper_right` | Passenger windscreen wiper | `(-0.540, -0.296, 1.265)` | `[0, 0, 1]`, 0..82° |
| `mirror` | Interior rearview mirror | `(-0.190, 0.145, 0.654)` | `[1, 0, 0]`, ±15° |
| `visor_left` | Driver sun visor | `(0.020, 0.286, 0.560)` | `[1, 0, 0]`, -15..95° |
| `visor_right` | Passenger sun visor | `(-0.820, 0.286, 0.560)` | `[1, 0, 0]`, -15..95° |
| `pedal_clutch` | Clutch pedal | `(0.100, -0.565, 0.990)` | `[1, 0, 0]`, 0..24° |
| `pedal_brake` | Brake pedal | `(-0.020, -0.565, 0.990)` | `[1, 0, 0]`, 0..24° |
| `pedal_gas` | Accelerator pedal | `(-0.135, -0.565, 0.990)` | `[1, 0, 0]`, 0..24° |
| `ignition_key` | Ignition key & fob in steering column | `(-0.046, -0.386, 0.628)` | `[0, 0, 1]`, -30..60° |
| `cup` | Removable insulated mug in cup holder | `(-0.359, -0.750, 0.688)` | `[1, 0, 0]`, ±8° |

**`screen_*` nodes** (material `screen`, UVs `u 0 left -> 1 right, v 0 top -> 1 bottom` as the driver sees them):
- `screen_main`: speedometer dial (0–120 mph)
- `screen_left`: tachometer dial (0–5000 rpm)
- `screen_right`: fuel gauge dial
- `screen_lower`: coolant temperature dial
- `screen_upfront_l`: gear indicator window (`P R N D 2 1` / 4WD)
- `screen_upfront_r`: AM/FM stereo frequency readout

## Surfaces and finishing

This half of `tools/workshop/` turns plain cockpit and cabin shapes into packed game models with real, worn, CC0-backed surfaces and baked tangent-space bevels.

### Files

- `materials.py` — 29 Blender Cycles surface recipes (plus `screen`), each layered from CC0 scans (tiled at physical metre scale via box mapping, never UVs), slow tonal shift, micro-scratches, rubbed convex edges (Bevel vs True Normal gated by AO), crevice dust/grease, and per-recipe round edge normals (0.5–3.5 mm Bevel).
  - Contact sheet CLI: `blender -b --factory-startup -t 12 --python tools/workshop/materials.py -- sheet OUT.png`
- `finish.py` — turns a `.blend` or packed game `.glb` into a packed `.glb` plus paired `NAME_color.webp` (RGB sRGB colour, A roughness) and `NAME_detail.webp` (R/G OpenGL tangent-space normal, B tight micro-crevice AO, A metal).
- `check.py` — contract verifier printing one `PASS`/`FAIL` line per check (`glb_contract`, `parts`, `materials`, `pivots`, `bounds`, `corners`, `uvs`, `textures`, and `gear_handle` when present).
- `SOURCES.md` — full URL and CC0 licence register for every scan kept in the local CC0 cache (`~/.local/state/guns-only/workshop/cc0/`).

### Recipe names

Assign Blender material names with optional sRGB hex colour and wear (`0..1`) after a colon, e.g. `paint_satin:#6f7780,0.20`:

- Paints: `paint_satin`, `paint_crinkle`, `paint_gloss`
- Metals: `metal_bare`, `metal_anodised`, `metal_cast`, `metal_chrome`
- Polymers & elastomers: `plastic_hard`, `plastic_soft`, `rubber`, `rubber_grip`, `vinyl_coaming`
- Soft goods: `leather`, `cloth_seat`, `cloth_suit`, `webbing`, `carpet`, `foam`, `skin_glove`
- Optics, graphics & hardware: `glass_dial`, `glass_screen`, `wood`, `lamp`, `lettering`, `decal`, `placard`, `hazard`, `wire`, `hose`, `screen`

### Finishing a cockpit

```sh
python3 tools/workshop/finish.py INPUT.glb OUTPUT.glb --preset fighter --size 2048 --lettering-size 4096 --threads 12
python3 tools/workshop/check.py INPUT.glb OUTPUT.glb
```

Presets: `fighter` (`cockpit.glb`), `swift` (`swift_cockpit.glb`), `heron` (`heron_cockpit.glb`), or pass `--recipes FILE.json` for custom scenes.

After replacing a cockpit `.glb`, recompute its daylight attributes (`_SEEN`, `_SECOND`, `_SHADE`) and inspect seat views:

```sh
cd core
./target/quick/guns shade assets/models/cockpit.glb --grow 0
./gpu-env ./target/quick/guns shade views target/shop/v 1600x900 fighter
```

Last, `python3 tools/workshop/slim.py FILE.glb ...` stores any model no wider than it needs to be, often a third smaller and the same to look at.

### Whole-file and UV contracts

- Empty `whole` nodes, `loc_*` empties, hierarchy, transforms, pivots, and hinge `extras` are preserved verbatim.
- Every game material name (`plain`, `skin`, `seat`, `visor`, `hud_glass`, `canopy_glass`, `light_red`, `light_green`, `light_white`, `gear_handle`, `screen`, `screen_0`..`screen_6`) is preserved on each face through Blender and back.
- Screen and glass faces (`screen_*`, `hud_glass`, `canopy_glass`) keep their exact original UVs and geometry untouched.
- Printed dials, keypads, warning plates, radio stacks, and placards keep their exact printed alignment via original `UVMap` sampling (`preserve_print`), while receiving physical roughness, bevels, and creases on fresh non-overlapping UVs.
- Runtime-stamped atlas regions (such as the trainer's `SWIFT / CIRCUIT` card at `[0..0.25, 0.50..0.75]` in `placard.rs`) are protected via `pack_rect` + `keep_orig_uv`.
- `_SEEN`, `_SECOND`, `_SHADE`, and `shadeFingerprint` are dropped on export so `guns shade --grow 0` recomputes fresh daylight.
- Foreground panels, coaming, grips, and dials receive >= 4x the texel area of floors, rear walls, and seats; lettering objects are supersampled at 4096 and sharpened with Lanczos + UnsharpMask when reduced to 2048.
- Paired 2048 WebP textures stay within 4.5 MB per cockpit (and within the 26 MB `core/assets/models` budget in `docs/game/budgets.md`).
