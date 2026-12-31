title: Chase a clear replay of the fastest run that still drives true
area: world
rank: 94
size: 2h
state: underway
needs: rally-ratios
skills: graphics rust
files: core/crates/guns-app/src/app.rs core/crates/guns-app/src/career.rs core/crates/guns-app/src/rally/mod.rs core/crates/guns-app/tests/rally.rs core/crates/guns-render/src/life/mod.rs core/crates/guns-render/src/shaders/life/body.wgsl core/crates/guns-tools/src/drive.rs core/lean/Ghost.lean
branch: native-rally-road
---

## Why

A saved run is a sequence of pedal and steering inputs. The new
gearbox sends the old car off its line. A quicker time from the old
car can keep a player from ever recording a new ghost. A solid
grey replay can also hide the next turn from the player.

## Good looks like

Keep the lifetime time. Let the player race the fastest compatible
run, even after quitting. Leave the road visible through the car,
fade it as it draws alongside and leave no tracks or shadows.
Reject an incomplete run before the start and retire one that
misses a checkpoint on the first tick it is late.

## Prove it

Read a career from before the gearbox. Drive the real stage twice,
saving and reopening between them. Compare the cars through the
timed run and all their gate times. Check lean core/lean/Ghost.lean,
the full gate and the television package. Inspect the two replays
rally OUT 1152x648 chase ghost and rally OUT 1152x648 cockpit ghost.

## Review

A faster historical time survived a slower replacement ghost. After
reopening, the two cars agreed at each picture before the finish
and all splits matched. Steering after the line remains live for
the driver. A late replay left on tick fifteen as scheduled.

Both software views showed the car ahead with the signs visible
through it and a gap of 0.8 seconds at the finish. Checked all ten
pictures. Lean, the full gate and the unsigned television package
check passed.
