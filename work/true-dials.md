title: Every dial, lamp and number tells the truth
area: tools
rank: 6
size: 1d
state: underway
branch: sub/dials
needs:
skills: rust, shaders
files: core/crates/guns-render/src/shaders/instruments.wgsl core/crates/guns-render/src/shaders/jet.wgsl core/crates/guns-render/src/jets/dials.rs core/crates/guns-render/src/jets/cockpit.rs core/crates/guns-tools/src/dials.rs core/crates/guns-core/src/frame.rs core/crates/guns-app/
---
## Why
Across all five cockpits (fighter, trainer, attack helicopter, rescue helicopter, bush plane), every dial, tape, lamp and readout must agree with the flight simulation, roll and pitch the right way, stay dark until a fault is real, remain readable from the pilot seat at 720p and 1080p, and move smoothly within its mechanical stops.

## Good looks like
- Every artificial horizon (fighter, trainer, attack helicopter MFDs and standby dial, rescue helicopter PFD and 3D standby ball, HUDs) rolls and pitches with the outside world: right bank puts ground on the right, nose up shows more sky.
- Every warning, caution, fire and advisory lamp is dark (lettering still readable) until its own fault or system state is real; switching off on the ground blanks displays, radios and backlights.
- Attack helicopter centre standby dials (horizon, airspeed, altimeter, wet compass) are live instead of empty circles, and rotor speed uses its true 289 rpm reference.
- Small lettering, digits and dial lines stay unbroken from the pilot seat at 1280x720 and 1920x1080.
- Mechanical needles have gentle critically damped inertia, resist jitter, wrap cleanly across 360 degrees, and never pass their printed stops; unit tests verify low, mid and high readings within 2 degrees of painted marks for every needle.
- `guns dials OUT [WIDTHxHEIGHT]` produces one close-up five-state sheet per aircraft with true values printed underneath, and every sheet is inspected at full size until nothing disagrees.

## Prove it
- `cargo test --locked --profile quick -p guns-core -p guns-render -p guns-app -p guns-tools`
- `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings`
- `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`
- `./gpu-env target/quick/guns dials target/dials/sheets2` (five sheets inspected at full size)
- `./gpu-env target/quick/guns shade views target/dials/after720 1280x720 cockpits` and `1920x1080` seat checks

---
## Instrument Audit by Aircraft

### 1. Fighter

| Instrument / Lamp / Number | True Value & Unit | Showed Before | What Was Done |
|---|---|---|---|
| Attitude Director Indicator (ADI, `screen_0`) | Pitch & bank (deg), ILS course/glide deviation | Rolled & pitched right; stayed on if parked cold | Verified roll/pitch/ILS match outside world; blanks when `StartStep::Cold` or parked `running < 0.05` |
| Approach AoA Indexer (left bow, `screen_0`) | Slow / on-speed / fast from `dials.gauge` (gear down, airborne) | Worked; dark on ground/gear up | Verified on-speed green ring in State 4, dark when gear up or switched off |
| Airspeed & Mach Dial (`screen_4`) | Calibrated airspeed (kt), Mach (0.50–2.20) | Worked; thin digits broke up slightly at distance | Adaptive stroke widening in `digits()` and `dial_line()`; verified 180/270/300/380 kt & Mach 0.28–0.62 |
| Barometric Altimeter (`screen_5`) | Altitude MSL (ft), 1000 ft/rev pointer + 5-digit drum | Worked | Verified 0/2600/4200/5000/6200 ft |
| Horizontal Situation Indicator (`screen_2` & `screen_3`) | Magnetic heading (deg M), course arrow, approach bars | Worked | Verified 090/130/240/315 deg M; blanks when unpowered |
| Data Entry Display / Air-Data Window (`screen_2` upper) | Heading (deg M), Altitude (ft), CAS (kt), Fuel (lb) | Worked; fuel amber < 3000 lb | Verified live readouts and low-fuel amber alert at 1800 lb; unmetered shows dash |
| Flight Controls Page (`screen_1` / `screen_6`) | Mixed aileron & stabilator deflection (-1..+1) | Worked | Verified neutral and brake-mixed surfaces; blanks when unpowered |
| Engine Aux Strip (`CMD`, `PWR`, `M`, `screen_0` upper) | Commanded throttle, actual power (0.00–2.00), Mach | `PWR` forced to `0.00` on any warning even with one engine running | Kept amber warning on engine-out (`engines_out` wired from `flight.rs`), while showing true live `data.x` power unless fuel is empty (`0.0`) |
| Undercarriage Handle & Lenses (`GEAR_HANDLE`) | Gear down/transit/up (`surfaces.gear_status()`) | Worked | Verified dark when off or gear up |
| Head-Up Display (HUD) | Pitch ladder, bank, FPM, speed, altitude, heading | Verified right | Audited `hud.rs`, `combiner.rs`, `awareness.rs`: roll, pitch, slip and heading signs all match outside world |

### 2. Trainer

| Instrument / Lamp / Number | True Value & Unit | Showed Before | What Was Done |
|---|---|---|---|
| 3D Attitude Ball (`live_ball`) | Pitch & bank (deg), sightline-aligned (27.493 deg) | Rolled & pitched right | Verified 0 deg, +12/+30R, -12/-45L against outside horizon |
| Airspeed (`live_speed`) | Calibrated airspeed (0–600 kt, 0.55 deg/kt) | Unclamped above 600 kt | Clamped to printed `0..330 deg` stop; added damping + low/mid/high mark tests |
| Altimeter (`live_height`, `live_thousands`) | Altitude MSL (ft, 1000 & 10000 ft/rev) | No inertia | Added continuous 360 deg wrapped damping + low/mid/high mark tests |
| Vertical Speed (`live_climb`) | World climb rate (-6000..+6000 fpm) | Could overshoot scale | Clamped to printed `+/-168 deg` stop; added damping + mark tests |
| Angle of Attack (`live_alpha`) | Normalized wing AoA (`dials.gauge` 0..1) | Unclamped | Clamped `0..1` (`-135..+90 deg`), added damping + mark tests |
| AoA Indexer (`live_index_slow/right/fast`) | Slow / on-speed / fast lamps | Stayed lit when switched off on ground | Darkened whenever `running < 0.5 || on_ground` |
| Accelerometer (`live_load`) | Normal load factor (-2..+8 G) | Unclamped | Clamped `-2..+8 G`, added damping + mark tests |
| Left & Right Tachometers (`live_rpm_l`, `live_rpm_r`) | Engine L & R RPM (0–108 %) | Unclamped; no engine-out flag | Wired `engines_out` in `flight/trainer.rs`; clamped `0..1.08`, damped + mark tests |
| Fuel Quantity (`live_fuel`) | Fuel remaining (0–4000 lb) | Unclamped | Clamped `0..240 deg`, damped + mark tests |
| Flap Position (`live_flaps`) | Flap deflection (0–100 %, UP..DN) | Direct | Clamped `0..1`, damped + mark tests |
| Compass / HSI (`live_compass`) | Magnetic heading (deg M, `variation - hdg`) | Direct | Wrapped 360 deg damping + low/mid/high mark tests |
| Landing Gear Lenses (3 green circles) | Gear down & powered (`gear >= 0.99`) | Static painted green always | Driven by `swift_lamps()` in `jet.wgsl`: bright green only when down & powered, desaturated dark unlit glass otherwise |
| 12 Caution Annunciators (`MASTER`, `OIL L/R`, `GEN L/R`, `HYD U/F`, `FUEL LO`, `CANOPY`, `ANTI ICE`, `XFEED`, `STAB AUG`) | Live engine-out, fuel < 400 lb, master caution | Never lit; then first pass bled over dividers | Driven per-capsule by `swift_lamps()` bitmask in `jet.wgsl` with exact pixel-measured inner boxes and legible lit lettering |

### 3. Attack Helicopter

| Instrument / Lamp / Number | True Value & Unit | Showed Before | What Was Done |
|---|---|---|---|
| Right MFD — FLT Page (`screen_right`) | Pitch, bank, CAS (kt), AGL (ft), VSI (fpm), HDG (deg M), TRQ (%), NR (%) | **Horizon rolled backwards**; roll pointer backwards; NR divided by 27.0 rad/s (read 112% amber!); stayed on when off | Fixed roll & sky-pointer sign; fixed NR reference to true `289 rpm` (`30.264 rad/s`); wired magnetic heading; widened thin digits/lines; blanks when unpowered |
| Left MFD — TSD / Map Page (`screen_left`) | Magnetic heading (deg M), local coast sketch, speed/AGL | True heading only; stayed on when off | Uses magnetic heading; blanks when unpowered |
| Front TEDAC / Sensor Display (`screen_main`) | Pitch, bank, heading, CAS, AGL, TRQ, NR | **Horizon & roll pointer rolled backwards**; wrong NR scale | Fixed roll & sky-pointer sign; true NR; blanks when unpowered |
| Up-Front Display EUFD (`screen_upfront_l/r`) | Fixed VHF 124 / UHF 253 radio, live TRQ (%), NR (%) | Wrong NR scale; stayed on when off | True NR (100% normal), live TRQ, blanks when unpowered |
| Lower / Engine Page (`screen_lower`) | Per-engine TRQ 1/2 (%), Ng 1/2 (%), NR (%), Fuel (lb / %) | Duplicated single torque & fake 78% fuel | Wired real `helo_engine_split()` (`trq1, trq2, ng1, ng2`) and real fuel (dash if unmetered); blanks when unpowered |
| Standby Attitude Indicator (`dial_att` centre) | Pitch & bank (deg), power OFF flag | **Empty/static circle** | Live shader artificial horizon (`gunship_standby_att`) matching outside world, with red OFF flag when unpowered |
| Standby Airspeed (`dial_ias` centre-left) | Calibrated airspeed (0–200 kt, redline 150 kt) | **Empty/static circle** | Live shader dial (`gunship_standby_ias`) with 0–200 kt marks, red VNE and moving pointer |
| Standby Altimeter (`dial_alt` centre-right) | Barometric altitude MSL (ft, 100 & 1000 ft hands) | **Empty/static circle** | Live shader altimeter (`gunship_standby_alt`) with dual hundreds/thousands hands |
| Standby Wet Compass (`compass_face` glareshield) | Magnetic heading (deg M) | Static painted card | Live scrolling shader compass tape (`gunship_standby_compass`) |
| Eyebrow Lamps (`MASTER WARN`, `MASTER CAUT`, 3× Fire Handles) | Engine out, NR outside 95–105 %, TRQ > 100 %, fuel < 350 lb, fire | Always bright red / unlinked | Driven individually by `gunship_eyebrow_lamps()` in `jet.wgsl`; both flat legends and 3D red fire handles stay dark smoked glass until their own fault is real |
| Keyboard Waypoint LED Strip | Fixed local waypoint display | Stayed lit green when switched off | Darkens to smoked glass when unpowered |

### 4. Rescue Helicopter

| Instrument / Lamp / Number | True Value & Unit | Showed Before | What Was Done |
|---|---|---|---|
| Primary Flight Display (`screen_right`) | Pitch, bank, CAS (kt), MSL (ft), AGL (ft), VSI bar, HDG (deg M), TRQ (%), NR (%) | **Horizon rolled AND pitched backwards**; stayed on when off | Fixed both roll & pitch signs (`ry - data.y * 1.35`) and sky-pointer sign; widened digits/lines; blanks when unpowered |
| Tactical MFD (`screen_left`) | Magnetic heading (deg M), AGL (ft), TRQ (%), NR (%), TGT (C), Fuel (%) | Fake 78% fuel; stayed on when off | Wired real fuel (amber < 400 lb, dash if unmetered), real TGT from power; blanks when unpowered |
| Engine EICAS (`screen_lower` / `screen_main`) | Per-engine TRQ 1/2, Ng 1/2, NR, Fuel | Identical twin values even on engine-out | Wired `helo_engine_split()` per-engine bars and digits; blanks when unpowered |
| 3D Standby Attitude Ball (`live_ball_1/2`) | Pitch & bank (deg) on 8 deg tilted panel | Missing 8 deg panel tilt (pitched high in level flight) | Added `Affine::about(V3::RIGHT, deg(8.0))` alignment; verified level, +10/+30R, -10/-45L |
| Standby Airspeed (`live_speed_1/2`) | CAS (0–200 kt, 1.5 deg/kt) | Unclamped above 200 kt | Clamped `0..300 deg`, damped + low/mid/high mark tests |
| Standby Altimeter (`live_height_1/2`) | Altitude MSL (ft, 1000 ft/rev) | No inertia | Continuous 360 deg wrapped damping + mark tests |
| Standby VSI (`live_climb_1/2`) | Vertical speed (-3000..+3000 fpm) | Could overshoot | Clamped `+/-120 deg`, damped + mark tests |
| Radar Altimeter (`live_radar_1/2`) | Height above ground (0–500 ft AGL) | Could overshoot | Clamped `0..300 deg`, damped + mark tests |
| Torque Dial (`live_torque_1/2`) | Main torque (0–140 %) | Unclamped | Clamped `0..280 deg`, damped + mark tests |
| Rotor NR Dial (`live_rotor_1/2`) | Main rotor speed (0–130 % of 27 rad/s) | Unclamped | Clamped `0..260 deg`, damped + mark tests |
| Standby Compass / HSI (`live_compass_1/2`) | Magnetic heading (deg M) | Ignored magnetic variation | Applied `variation - hdg`, wrapped 360 deg damping + mark tests |
| Eyebrow Bar (`WARN`, `CAUT`, `ENG 1`, `ENG 2`, `RPM`, `FIRE`) | Live per-fault mask (`heron_eyebrow_lamps`) | **All 6 glowed in ordinary flight** | Each capsule individually controlled across exact `x=1536..2048` 6-cell grid; dark until its own fault is real |
| Flanking Red Fire T-Handles (2 red squares beside eyebrow) | Engine fire (`jet.fire > 0.05`) | **Glowed bright red in ordinary flight** | Desaturated smoked dark crimson until `fire_on`, using exact cockpit-local coordinates |
| Caution / Advisory Panel (CAP, 24 capsules) | Fuel low, gen 1/2, hyd 1/2 OK, boost, pitot, APU, SAS 1/2/trim, hoist, park brk, eng 1/2, tail rotor, doors, hook, IFF, batt | **Green block glowed indiscriminately** | Individually masked across exact 4×6 `x=1536..2048, y=0..320` grid via `heron_cap_lamps()`; `HYD 1/2 OK` drop with engine/rotor loss; all dark when off |
| Pedestal Radios | Fixed local rescue/tower/nav frequencies | Stayed lit when switched off | Darken to smoked glass when unpowered on the ground |

### 5. Bush Plane

| Instrument / Lamp / Number | True Value & Unit | Showed Before | What Was Done |
|---|---|---|---|
| Overhead Wet Magnetic Compass (`live_compass`) | Magnetic heading (deg M) | **Turned backwards** (`-heading`, ignored variation: 130 deg showed 230 deg!) | Fixed sign to `+heading - deg(variation)`; wrapped 360 deg damping + mark tests; verified 090/130/240/315M |
| Airspeed (`live_speed`) | Calibrated airspeed (30–160 mph, 2 deg/mph) | Unclamped above 160 mph | Clamped `0..280 deg`, damped + low/mid/high mark tests |
| Altimeter (`live_height`, `live_thousands`) | Altitude MSL (ft, 1000 & 10000 ft/rev) | No inertia | Wrapped 360 deg damping + mark tests |
| Tachometer (`live_rpm`) | Engine speed (0–3000 rpm, 2700 = 1.0) | No inertia | Clamped `-135..+135 deg`, damped + mark tests |
| Vertical Speed (`live_climb`) | Climb rate (-1500..+1500 fpm) | Could overshoot | Clamped `+/-150 deg`, damped + mark tests |
| Slip Ball (`live_ball`) | Sideslip angle (`beta`, right slip -> ball right) | Verified right | Verified centred in level flight and deflected right at +6 deg slip |
| Oil Pressure (`live_oil`) | Oil pressure (0 PSI off, 25–75 PSI running, 0–120 PSI face) | Showed ~42 PSI when engine was stopped! | Wired real `running` in `bush/mod.rs` & `race/mod.rs`; drops to 0 PSI when engine out or off; damped + mark tests |
| Fuel Gauge (`live_fuel`) | Tank fraction (0–100 %, E..F) | Faked 72% whenever `dials.fuel <= 0` | Removed fake fallback; reads true `dials.fuel` down to E; damped + mark tests |
| Panel Backlight & VHF Radio (`122.90 121.50`) | Powered state (`running >= 0.05`) | Stayed lit when switched off on ground | Backlight (`cub_glow`) and VHF LCD box (`394..758, 1024..1116`) turn dark when switched off |

## Log
- 2 January 2027: Audited all five cockpits via `guns shade views` (51 views at 1280x720) and textures/models. Wired missing engine-out, fuel, running, brake, SAS and hoist flags in `guns-core` and `guns-app`.
- 2 January 2027: Fixed helicopter screen horizons (Gunship FLT/TEDAC roll, Heron PFD roll & pitch) and Heron 3D standby ball tilt; implemented individual lamp control for Heron eyebrow/fire/CAP, Gunship eyebrow/fire/keyboard, Swift gear/12 cautions, Fighter PWR warning and Cub radio; built live shader standby horizon/IAS/altimeter/compass for Gunship; widened thin shader digits & lines; fixed Cub compass sign and oil/fuel needles; added critically damped needle inertia and stop clamping; added low/mid/high needle-mark, damping, lamp, horizon, asset-bound and WGSL validation unit tests.
- 2 January 2027: Built `guns dials OUT [WIDTHxHEIGHT]` and inspected all five close-up verification sheets; caught and fixed Fighter PWR engine-out readout, Swift caution divider bleed & gear dimming, Heron eyebrow 6-cell pixel grid & smoked fire handle darkening, Gunship 3D fire handle darkening & keyboard power-off, and Cub VHF radio power-off. Re-rendered and verified clean.
