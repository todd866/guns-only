title: One workshop for every cockpit and cab
area: tools
rank: 5
size: 1d
state: underway
branch: second
needs:
skills: art rust
files: tools/workshop/
---
## Why
Every inside was made by its own long script, from nothing, and each looks home-made in its own way: knife
edges, one flat colour per thing, black on black. The same shapes drawn with light that is followed properly
already look far better than they do in the game, so the light comes first, then the surfaces, then the parts.

## Good looks like
- A new inside is a layout file and one command: parts from a shelf, surfaces from recipes, wear and round edges
  baked in.
- One command draws the game's own picture from the seat, by day, at dusk, at night and banked, to lay beside the
  same seat drawn by `tools/workshop/truth.py`.
- The main jet and the pickup have come out of it and hold up beside a photo of the real thing.

## Prove it
- `guns shade views core/target/seat 1280x720 cockpits` and every picture of it looked at; `tools/workshop/check.py` on
  each file it makes.

## Log
- 2 January 2027: daylight is baked into all five insides (`guns-models/src/shade/daylight.rs`): what each corner sees of
  outside, and what reaches it off everything around, for light from any side. It replaces the glow that was tuned by hand
  for each aircraft. The fighter and the trainer were put together from a file and two thousand lines of code when they
  were read; `guns shade whole` wrote them out as one file each, and the code is gone. The models' size budget went from
  22 to 26 MB for this (docs/game/budgets.md).
- The fighter shows the round-dial panel again instead of the single wide screen: more to look at, and every dial on it
  already reads true. A wide screen can come back when one made in the workshop looks better.
- 2 January 2027: the head-up display's glass stood between two bolted posts as thick as a wrist, in the middle of the
  view. It stands between two thin arms now, seen edge-on. `tools/workshop/graft.py` made them: it puts a new piece in
  the place of an old one in a finished file, and rounds every edge.
