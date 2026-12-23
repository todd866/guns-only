title: Land a helicopter without its engines, by ear
area: helicopters
rank: 191
size: 3h
state: done
needs:
skills: rust, sound, words
files: core/crates/guns-app/src/scene/auto.rs, core/crates/guns-audio/src/helo.rs
branch: native-auto
---
## Why

One pull, and you know at once whether you spent it too early. The next go starts at the top.

## Good looks like

Twenty-odd seconds a go. The rotor's note says when to pull, with eyes shut. Practice has live engines and the rule at 150 feet; the last round has none, and is called a simulator. Nobody crashes, and whoever misses twice is shown.

## Prove it

`cargo test -p guns-app --test auto -- --nocapture`, `cargo test -p guns-audio --test sound the_rotors_note`, and the pictures of `guns helo scene auto`.
