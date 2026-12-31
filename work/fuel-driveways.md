title: Connect the highway to the fuel pumps across both shoulders of each forecourt
area: world
rank: 95
size: 3h
state: underway
needs: quiet-wheel
skills: graphics rust
files: core/crates/guns-app/src/wheels/explore.rs core/crates/guns-app/src/wheels/mod.rs core/crates/guns-app/src/wheels/page.rs core/crates/guns-app/src/wheels/supplies.rs core/crates/guns-app/src/wheels/under.rs core/crates/guns-app/tests/road.rs core/crates/guns-render/src/land/made.rs core/crates/guns-render/src/land/paint.rs core/crates/guns-render/src/land/mod.rs core/crates/guns-render/src/shaders/land/made.wgsl core/crates/guns-tools/src/drive.rs core/crates/guns-world/src/access.rs core/crates/guns-world/src/forecourt.rs core/crates/guns-world/src/lib.rs core/lean/Forecourt.lean tools/check-access
branch: native-driving-cadence
---

## Why

The current highway still passes a canopy on grass. Bring the access
and pump bay work into the current tyre, wet road and terrain model.

## Good looks like

Two open driveways at each site connect both sides of the island.
The tyre model follows the apron across the shoulder bevel. Waiting
on the road never refuels or washes a vehicle. The cab stops the car
and the driver can pull clear behind the tanker.

## Prove it

Run tools/check-access and the road tests. Capture all four stops
with guns drive OUT 960x540 seward access and inspect the approach
from the driver's seat. Check the full gate on the worker.

## Review

The first roadside view showed grass in both bays. The local paint
mask now keeps the slab and both driveways clear. The second capture
shows the approach between the ends of the white stripe and the
yellow lane markings from inside the pickup. Checked South Bay,
Indian Creek, Alder Valley and Glacier Fork from above.

The route test drives in, loads beside each island and returns to
the road with a per-tyre check at 120 Hz. Alder Valley is gravel.
Its grip depends on the tyre path, with an additional transition
where the edge meets pavement. The outside lane and the tanker's
front and rear clearance have separate driving checks.

Lean regeneration matched. The road suite passed all 54 tests.
The unsigned tvOS Release package matched all 63 files. The worker
captures use software rendering and do not measure TV performance.

The full worker gate passed workspace tests, lints and the demo.
