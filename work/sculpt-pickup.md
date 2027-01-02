title: Shape the coastal pickup at eye level
area: world
rank: 73
size: 3h
state: underway
needs: coast-grip
skills: rust, graphics
files: core/crates/guns-app/src/wheels/mod.rs core/crates/guns-life/src/picture.rs core/crates/guns-models/src/living/ core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/shaders/life/ core/crates/guns-tools/src/drive.rs
branch: native-sculpt-pickup
---
## Why

A blank bumper, square lamps and flat panels stand out at the height of
the driver's eyes. The last cab also exceeded the per-part triangle budget.

## Good looks like

Model the nose and bed fittings as separate assemblies. Shape the bumper,
hood and guard lips with continuous lighting across rolled surfaces.
Preserve the sharp shut lines. Give brushed hardware its own reflected
sky, separate from the finish on the paint and glass.

Put a small contact shadow under each loaded wheel. Undo its rotation
so the patch stays under the axle while the rim turns.

## Prove it

Compare bow, stern, profile and gate from the drive picture tool with
seward panels. Check the near model limits and the working stop lamps.

## Second-round outside review and cost

Two full build-bake-render rounds (`core/target/truck/r5-before`, `r5-r1`, `r5-r2`) were inspected at 1280x720 across quarter, front, side, tail, above, under, cloud, dusk, night, night-rear, snow, driver-seat, and town views.

### What changed and what was seen

- **Stance and nose (`pickup_body.toml`, `surface.py`, `shell.py`, `front_rear.py`, `trim_chassis.py`, `bed_cargo.py`)**: Raised the bonnet to run nearly level from cowl (`1234 mm` centre) to upright front lip (`1182 mm` centre, 52 mm drop <= 60 mm), tall upright grille (`500 mm`, 67% of front body height), high headlamps beside it (`785..1135 mm`), `0.83 m` tyres (`r = 415 mm`) filling flared arches with ~11 cm of air above them, and ~0.45 m of daylight under the sills (`rocker_y = 468 mm`, tucked step bar bottom `440 mm`). Length (`5.905 m`), track (`1.70 m`), wheelbase (`3.60 m`), wheel placement, physics, driver eye (`-400, 1460, -220 mm`), and door-mirror glass positions remain unchanged. From `driver-seat`, the level slightly crowned bonnet sits cleanly above the sealed cowl and wipers with full sightline ahead.
- **Tyres and rims (`wheel.py`, `car.wgsl`)**: Replaced the pale sunlit rubber look with nearly black carbon rubber (linear albedo ~0.016..0.024, low dry `f0`), winter snow packed inside recessed tread grooves, and a subtle cold grey film confined to the shoulder. Deepened the 6-spoke alloy rim dish against a dark anthracite inner barrel with a visible machined brake disc and cast caliper behind.
- **Braking lamps (`car.wgsl`, `light.wgsl`, `lib.rs`, `ground.wgsl`, `made.wgsl`, `puff.wgsl`)**: Eliminated pink washout at dusk and night via an exposure guard and bulb-core shading; tail/brake chambers and the roof CHMSL now hold deep saturated ruby red with a small hot bulb core, optical flutes, red bounce on the rear bumper and tailgate corners, and a crimson pool cast onto snow and smoke behind (`brake_spill`). White reverse lamps remain off under forward braking and shine only in reverse.
- **Snow on the truck (`car.wgsl`, `car.rs`, `wheels/mod.rs`)**: Replaced the grey tailgate veil and round blots with fine diagonal slush streaks thrown behind the arches and lower third, light rear powder gathering on ledges and letter edges, half-wiped plate and lamps, and rounded snow cushions on roof edges, bed rails, toolbox, and rescue box.
- **Small things (`driven.rs`, `shell.py`, `wheels/mod.rs`)**: Replaced the driver's dark ball head with a sculpted face and peaked winter cap raised 4 cm in the pickup cab (`living_shade.bin` re-baked). Replaced multi-bar `KODIAK` strokes with one continuous bevelled raised plate per letter in bright satin finish. Panel gaps are 5 mm and recessed in dark matte cavity trim with no white specular line.
- **Round 1 -> Round 2 fixes**: Recessed the tailgate shut backing box to eliminate black poke-through on the curved tailgate, brightened the `KODIAK` letter faces for 4 m chase legibility, sealed a small cowl gap under the wipers, aligned the front fascia cheek with the fender wrap, gated CHMSL red bounce strictly outside the cab, refined winter slush streaks to finer pitch, and narrowed the driver cap peak slightly.

### What is still weak

- Snow cushions on the roof edge, bed rails, and rescue box are shaded onto existing surfaces rather than raised 3D snow geometry, so at grazing side angles they remain thinner than real heaped snow.
- The `AK 907` license plate overlay still softens slightly under 2048 atlas mipping in close `tail` and `under` views; dedicating a slightly larger UV scale to the rear plate in a future pass would sharpen the header text.
- Timings here come from software rendering (SwiftShader) and do not measure real Apple TV or Mac GPU frame time.

### Cost (`guns drive … seward tour … still-tv`, 1280x720, TV quality)

| Asset / View | Before | After | Change |
|---|---:|---:|---:|
| `pickup_body_tv.glb` (TV close) | 29,686 tris (643.8 kB) | 31,228 tris (682.2 kB) | +5.2% (<= +10% limit) |
| `pickup_body_lod0.glb` (Mac close) | 41,356 tris (923.7 kB) | 43,074 tris (930.1 kB) | +4.2% |
| `pickup_body_lod1.glb` / `lod2.glb` | 5,493 / 1,088 tris | 5,425 / 1,427 tris | 2.98 MB total (limit 3.0 MB) |
| `town` bodies (tris, calls) | (27,926, 21) | (28,248, 21) | +322 tris, 0 calls |
| `town` land / vegetation | (1,654,995, 127) / (54,275, 6,542) | (1,654,995, 127) / (54,275, 6,542) | unchanged |
| `town-dusk` bodies / land | (27,926, 21) / (1,655,000, 127) | (28,248, 21) / (1,655,000, 127) | +322 tris, 0 calls |
| `driver-seat` bodies / land | (56,768, 21) / (1,908,161, 131) | (56,768, 21) / (1,908,161, 131) | unchanged |

No trees, draw distances, or detail were reduced. Asset budget (`core/assets`): 85.9 MB / 87 MB.
