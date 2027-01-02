title: Fight a summer hillside fire from the air
area: world
rank: 40
size: 8h
state: done
branch: sub/fire-air
needs: fire-in-the-game
skills: rust
files: core/crates/guns-app/src/blaze/mod.rs core/crates/guns-app/src/blaze/air/mod.rs core/crates/guns-app/src/blaze/air/pilot.rs core/crates/guns-app/src/blaze/air/page.rs core/crates/guns-app/src/blaze/air/tests.rs core/crates/guns-flight/src/helo/bucket.rs core/crates/guns-flight/src/scooper.rs core/crates/guns-models/src/living/fire_air.rs core/crates/guns-render/src/land/plants.rs core/crates/guns-render/src/shaders/land/scenery.wgsl core/crates/guns-tools/src/hillfire.rs
---
## Why
In summer a dry hillside above a handful of cabins catches fire and the wind pushes it toward them. Two aircraft
can fight it from the nearby lake, alone or together on one screen: a rescue helicopter with a bucket on a 30 m
long line, and a twin-turboprop scooping aeroplane that skims the lake for ten seconds and drops six tonnes at once.

## Good looks like
- **The place**: searched over the real Alaska map (`guns hillfire search`). Chosen Site #3 (`[-33_730, -2_340]`,
  10.8° spruce-and-grass slope above cabins facing a 1,350 m clear-ended lake at `[-34_789, -2_168]`, beside the
  road at `[-33_850, -2_520]`, SE lake dip bay `[-34_260, -2_460]`). Put into `Blaze` as `Site::Hillside`
  (50 by 32 squares of 7 m). Left alone in a 5 m/s wind it takes the slope in about eight minutes (cabins first
  hit at 465 s) and then the cabins. Burnt spruce and birch turn into scorched crowns and blackened standing
  trunks (`guns-render/src/land/plants.rs` and `scenery.wgsl`).
- **The bucket**: `guns-flight/src/helo/bucket.rs` (30 m line, 90 kg empty, 1,200 L full, pulls on `Helo`, tips
  and fills in 3 s in water, runoff drips on lift-off, 3 s curtain drop as `Stream::Bucket`, Easy swing calming,
  open-door down-the-line view, minimal height-above-surface reading only when it matters).
- **Where to let go**: wet strip ahead stops the flames where direct drops only duck them; soft ground aim ring
  shows where water released now would land over dry ground (hidden over lake water); dark wet patches mark the
  firebreak.
- **The scooping aeroplane**: `guns-flight/src/scooper.rs` (17 tonnes, 6,000 L tank, twin 3.97 m props, high wing
  with tip floats, boat hull on the step at 70–90 kt with ram-intake drag `m_dot * V`, 10 s scoop, climb out over
  trees, 2 s drop leaps upward, bad water touches or hill hits reset over the lake after 3 s). Exterior hull,
  wings, spinning props, tip floats, glazing and solid visible interior (`Scooper`, `ScooperWings`, `ScooperGlass`,
  `ScooperCab`, `ScooperPanel`) all fit within the living-model triangle budget.
- **Two people and others**: split screen (`Go::HillFire`, helicopter + scooper over the same `Blaze`), or solo
  with the other aircraft flown slowly and a little clumsily by the computer.
- **Getting there and leaving**: listed in `Group::Fly` as `Hillside fire`, smoke visible from the summer Free
  Drive road near the hillside, leave anytime, 3 s drift over the steaming hill then one-line end summary with
  slope standing and cabin status.

## Pictures looked at (`guns hillfire`, three rounds at 1280x720 mac)
- **Round 1** (`target/hillfire-r1`): caught missing `Craft::Heron` loading in the tool ("The helicopter is on
  its way"), inside-out `FireBucket` band winding, `DropMark` appearing over lake water while dipping/scooping,
  small notch under the scooper side window, pale uncharred dead trunks (`scenery.wgsl` ignored `tint` on bark),
  and smoke-obscured cameras on `12-wet-strip` and `13-burnt-evening`.
- **Round 2** (`target/hillfire-r2`): Heron, bright orange-red bucket, rotor wash, lake dip splashes, runoff
  drips, open-door cable view, water curtain, scooper step spray, climb-out, drop, and split screen all read
  cleanly. Caught glareshield hiding the scooper dials in `10-scooper-cockpit`, sqrt-encoded `tint` threshold in
  `plants.rs`/`scenery.wgsl`, and 1-tick pour volume in `12-wet-strip`.
- **Round 3** (`target/hillfire-r3`): `13-burnt-evening` shows deep charcoal-black standing trunks casting long
  evening shadows; `12-wet-strip` shows the flames stopped dead against the dark soaked firebreak strip;
  `14-split-screen` shows both aircraft over the same fire with clean non-overlapping HUD (`82 FT` / `82 KT`).

## Still weak / left out
- **Scooper pilot seat view**: left out of live `ScooperView::next()` cycling (stays on Chase view during play,
  per craft rule). `ScooperCab` and `ScooperPanel` are built inside the 700-triangle living-model budget so the
  cabin looks solid through the windscreen from outside, and `guns hillfire` renders `10-scooper-cockpit.png` for
  inspection, but its static square gauges and basic lighting are not yet up to the dedicated `.gwm` cockpit
  standard of the trainer and bush aeroplane.
- **Fire/smoke/water art**: uses the existing puffy stand-in in `guns-render/src/life/blaze.rs` (owned separately);
  once that renderer lands, the flames, smoke, char and burning cabins will sharpen without changes here.
- **Burnt cabins visual**: `Site::Hillside` links cabins into `Fire::house`, and `Blaze::cabins_standing()` tracks
  them accurately, while charred building meshes wait on the shared fire renderer.

## Prove it
- `cargo test --locked --profile quick -p guns-app -p guns-tools -p guns-flight -p guns-models -p guns-render`:
  - `guns-app --lib` (`blaze::`: 6 passed — Child Easy 10/10 cabins saved, mean bucket round 76.7 s; wet-strip
    49.1% vs flames 48.4%; scooper circuit ~90 s + bad touch reset; hillside hits cabins at 465 s) + all `guns-app`
    integration suites (`first_drive`, `pages`, `player_sees`, `rally`, `words`, etc.): all passed, 0 failed.
  - `guns-flight`: 99 lib + all integration suites passed, 0 failed.
  - `guns-models`: 93 lib + 3 `heron_cockpit` passed, 0 failed.
  - `guns-render`: 235 passed, 0 failed, 2 ignored.
  - `guns-tools`: 9 passed, 0 failed, 9 ignored.
- `cargo clippy --locked --workspace --all-targets --profile quick -- --deny warnings`: passed, 0 warnings.
- `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings`: passed, 0 warnings.
- `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings`: passed, 0 warnings.
- `python3 tools/gate`: passed.
