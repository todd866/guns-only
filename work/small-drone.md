title: Race a small drone
area: world
rank: 62
size: 3h
state: done
needs: on-foot
skills: rust, flight, sound
files: core/crates/guns-app/src/quad/
branch: native-quad
---
## Why

Somebody lends the player a small drone for a go. It is quick, it is funny when it goes wrong, and going wrong costs nothing.

## Good looks like

Inside and round one hangar: through a gap in the doors, round behind a parked jet, out by the side door, down on a toolbox. It has a flight model of its own, because nothing in a big helicopter's rotor matters at this size. It is flown with a pad, keys, a phone or a television remote. Broken, it is back at once where the last part was done, with the clock as it was.

A blue one flies itself round the same way, a little quicker than the player's best, which is kept with his record. When he breaks his, both go back to where that part began.

It is built so that a second person could fly one, and so that a picture sent by radio could break up behind a wall. Neither is done here. It carries a camera and nothing else.

## Prove it

`cargo test -p guns-app --test quad` flies it round with every kind of control. `guns quad FOLDER 1280x720 pad behind` keeps pictures.
