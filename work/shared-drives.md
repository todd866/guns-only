title: Plan a drive and share the road or the sky
area: world
rank: 66
size: 3h
state: underway
needs: alaska-map
skills: rust
files: core/crates/guns-app/src/app.rs core/crates/guns-app/src/wheels/ core/crates/guns-app/src/hud.rs core/crates/guns-app/src/choose.rs core/crates/guns-app/src/menu.rs core/crates/guns-app/tests/road.rs core/crates/guns-tools/src/drive.rs
branch: native-shared-drives
---
## Why

A driver should see the next bend. The map can hold the words and the choices.
A second player can race along the same road or fly over the car.

## Good looks like

In Free Drive, open Routes with Tab or Up. Pick a stop with Left and Right,
or place a pin with WASD, the right stick or a tap on the map. Space, the left
face button or Set Start marks the departure. Pick the finish and use Enter,
the bottom face button or Drive Route. With a remote stop, press Right to open
the map, use Left and Right for stops, Up to set the start and click to leave.
The two players travel together. Escape or Back drops an unfinished plan.

Marsh to the Sea, Alyeska Detour and Glacier Road are untimed tours.
The second pad joins with the bottom face button. Start a race after joining.
Each driver has a map, a clock on the same start signal and three gates.
Hatcher Pass uses the gravel stage line in split screen. The solo stage keeps
its own car and ghost. Up on the second pad swaps the car for a jet and leaves
the race. The left shoulder button brings the jet back over the driver. Up
returns to the road. These are local seats on the same screen.

## Prove it

Run the road, drive, rally, foot and solid tests, the wheels unit tests and
the model budget check. Draw with the offscreen tool using
`drive OUT 1152x648 seward shared` and `drive OUT 852x393 seward routes-touch`.
Check that the map folds away, that both players can see their own road and
that the driver is marked in the pilot's view.

## Observed

In the daytime and dusk phone pictures the exit button sits below the truck
and Routes sits above the pedal column. The native controls test hides the
pedals on the map and brings them back on close. On the wider view the tour
line follows the coast. A blue mark in the pilot's view points to the truck.
These pictures used software rendering.

Two pad scripts drove from Potter to Beluga in the same race, finishing at
396.4 and 478.8 seconds. A separate script flew over a moving truck, regrouped
and switched back to a car. A one-way return took the long way round.
The road, drive, foot, glass, rally and solid tests passed with 55 runs and
five ignored. Ten wheels tests and the model check passed. The full run passed
the lints and demo but hit the two existing dogfight failures
scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
