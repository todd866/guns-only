title: The start of the drone race in sixty pictures a second
area: world
rank: 60
size: 3h
state: open
branch:
needs:
skills: rust, wgsl, speed
files: core/crates/guns-render/src/land/made.rs core/crates/guns-render/src/land/towns.rs docs/game/budgets.md
---
## Why

At the line of the drone race, on the television's setting, a picture takes 17.40 ms (measured in turns, stop `derby-parked` of the timing tour). Sixty a second leave 16.7. Every other stop is under that.

## What is known

Painting one kind of surface flat grey takes this much off at that stop: roads and pavements 3.28 ms, the ground 2.29, trees and bushes 1.16, the cars of the race 0.65. 2.09 million triangles are drawn there, 896,000 of them roads and pavements and 572,000 buildings; in town it is 1.69 million and 15.3 ms. How far the banks of snow are drawn makes no difference to the count.

## Good looks like

- `derby-parked` and `derby-night-parked` take under 16.7 ms on the television's setting, in turns with the version before.
- Nothing that can be seen is cut: no tree, house or car less, no shorter view. A road a few kilometres off may have fewer corners, if its line stays within a dot.

## Prove it

- `guns drive OUT 1920x1080 seward tour derby-parked tv against ...` on a machine with a graphics card, before and after.
- Pictures of the start, of town and from 300 m up before and after, looked at at full size.
- `python3 tools/gate`
