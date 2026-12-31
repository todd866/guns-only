title: Keep both seats visible without a row of instructions
area: world
rank: 94
size: 1h
state: underway
needs: rally-rebound
skills: graphics rust
files: core/crates/guns-app/src/wheels/page.rs
branch: native-rally-fit
---

## Why

The mixed drive and flight view repeats controller instructions over the sky and the road.

## Good looks like

Keep a separate colour and vehicle symbol for each player. Keep the reconnect message on the affected side and remove parked actions until the controller returns. Preserve the solo controls and map targets.

## Prove it

Inspect a moving pickup and jet, a lost driver and a returned controller. Check the seat bounds across split directions. Run the driving tests and full gate.

## Review

The shared drive replay showed the pickup at 28 mph while the jet
flew at 280 knots. With only the pilot connected the car stopped,
the jet kept flying and the reconnect message replaced the driver
controls. On return the map and exit icons came back. The two
panes kept their own colours. Four viewport sizes passed.

The front, rally and wheel suites passed 223 automated checks.
The full gate and unsigned television build passed. The package
check matched 63 files. No device installation.
