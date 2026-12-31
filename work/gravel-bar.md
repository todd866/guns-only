title: Land a small aeroplane on a gravel bar
area: missions
rank: 191
size: 3h
state: done
needs:
skills: rust, words
files: core/crates/guns-flight/src/cub/, core/crates/guns-app/src/bush/, core/assets/models/cub.py, core/crates/guns-audio/src/prop.rs
branch: native-cub
---
## Why

Alaska is full of people who land where there is no runway. It is slow, close and a bit rough, and the river goes past the door.

## Good looks like

A Super Cub on big tyres that flies to its maker's figures, swings with power, loops if it is let, and goes on its nose if it is braked at the end. Four bars in the Knik. Look three times, roll one wheel, decide, land within its own length or go around, turn while it rolls, and leave. Two to three minutes, one thumb is enough, and a broken one starts again at the last good place. It begins in the seat. With a pad and with keys the stick, the feet and the lever are the player's own and the instructor on the right only talks; with the remote's ring and a thumb on glass he has some of it, and says which.

## Prove it

`cargo test -p guns-flight --test cub -- --nocapture` prints the figures beside the book's, `cargo test -p guns-app --test bush -- --nocapture` plays it on every controller: by hand on a pad and with keys, by pointing on the remote and on glass. `guns cub bar DIR` draws it.

## Left open

The strip contest for two: same aeroplane, a line and a tape. The models folder is full: 22.0 of 22 MB.
