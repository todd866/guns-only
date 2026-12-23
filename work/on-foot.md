title: Out of the seat: walk, a gate, and errands as text
area: world
rank: 60
size: 3h
state: done
needs: alaska-map
skills: rust, words
files: core/crates/guns-app/src/foot/
branch: native-foot
---
## Why

A day has more in it than the flying. The player can get out, walk, drive to work and walk to the jet, and somebody can give them small jobs.

## Good looks like

Walking and running on the real ground with the controls used everywhere else, and no new keys. Buildings, water and aircraft are in the way. Places that are walked or driven up to are one part, used by the gate and the jet alike. An errand is a text file, and a tool says whether it can be done. Any step can be skipped straight to the flight.

The gate is made up. Nothing about how a real one is run, or where, is wanted.

## Prove it

`cargo test -p guns-app --test foot` plays the errand with every kind of control. `guns errands` checks the places. `guns foot FOLDER 1280x720 phone behind` keeps pictures.
