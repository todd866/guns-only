title: Choose a road, a rally or a drive into the hills
area: world
rank: 65
size: 3h
state: underway
needs: alaska-map
skills: rust
files: core/crates/guns-app/src/wheels/ core/crates/guns-models/src/living/ core/crates/guns-render/src/land/
branch: native-road-festival
---
## Why

A driver who wants gravel, a coastal sprint or a quiet trip to the lake can leave
the highway without hunting down a separate game or running into a fence.

## Good looks like

In a car in solo Free Drive, open Routes with Tab or Up. Choose with Left and Right.
Enter or A sets off. Escape or B folds the map. On a remote, stop and press Right,
then click to set off. On a phone tap Routes, a place and the action below the map.
Choose a car with X, the top face button, Down on the remote or a tap on its name. Hatcher Pass has both the timed gravel
stage with its own rally car and an untimed drive in the car you brought.

A sprint starts as the car moves and ends at the third gate. The best time survives
a reload. Pick a roaming destination or get out to leave a sprint. Choose the same
sprint to start over. Going through a fence lowers the nearby panels for the driver.
People on foot still have to use a gap.

## Prove it

Run the road, drive, solid, foot and rally tests, the wheels unit tests and the
living model budget check. From core run the offscreen tool with
`drive OUT 960x540 seward routes` for the hills, the marsh, the map and the estate.
The road tests include a complete drive to Beluga Point through the timing gates,
an isolated fence on the Alaska map, all the starts and a save at rally entry.

## Observed

The scripted driver used the pad to finish Potter to Beluga in the fastback,
Indian to Bird Creek in the buggy and Turnagain Climb in the estate. A separate
test drove across a mapped fence. A touch selected Palmer and changed cars.
The reverse camera faced behind the truck and returned when the driver pulled away.

All 15 road tests, 9 wheels tests and 21 other drive, foot, solid and rally tests
passed. Five longer or optional tests were left ignored. The model check counted
680 triangles for the buggy, 550 for the fastback and 678 for the estate.
The full gate passed the demo and lints. Two earlier dogfight failures remain in
scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
