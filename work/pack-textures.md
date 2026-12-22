title: Pack the textures when the app is built
area: speed
rank: 190
size: 2h
state: open
needs:
skills: rust, tools
files: core/crates/guns-tools/src/bake.rs apps/apple/
---
## Why

The apps carry pictures and turn them into the graphics card's own form each time they start. The helicopter and its ship add to that wait and to the memory it takes.

## Good looks like

The build runs `guns bake` once and the apps carry its result. The repository still keeps only the pictures, and a changed picture is packed again without anybody remembering to.

## Prove it

Seconds to the first picture and the most memory held, before and after, on a Mac and an Apple TV. Pictures of the demo unchanged.
