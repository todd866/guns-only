title: Your shadow, jumping the fences
area: world
rank: 86
size: 2h
state: done
needs:
skills: wgsl, graphics
files: core/crates/guns-render/src/
---
## Why

It is the best speed instrument there is, and costs one draw.

## Good looks like

The jet's shadow on the ground, right in shape and place for the sun, softening with height, crossing fields and trees without swimming. Check first what `ground_shadow_wgsl` already does.

## Prove it

Pictures at 100, 500 and 1,500 ft in the morning and evening.

## Runway checks

Run `guns world shadows OUT 544x306` for the six views. Keep the camera still and put the jet up the same ray from the runway. In the morning the sun is 9.5 degrees above the horizon and in the evening it is 12 degrees up.

The offscreen Metal pictures used the game renderer, runway and jet. At 100 ft the aircraft has a distinct tail and wings. At 500 ft and 1,500 ft there used to be a sharp parallelogram on the runway. The shadow now spreads out and becomes very faint in the highest view. The 500 ft evening picture kept nearly the same total darkening.

The numbers below are the largest change between adjacent pixels after subtracting a matching picture with the jet shadow disabled. They use the mean of the three eight-bit colour channels. A sharp edge in the shadow makes a large step.

| Height | Morning before | Morning after | Evening before | Evening after |
|---|---:|---:|---:|---:|
| 100 ft | 13.33 | 9.00 | 13.00 | 10.00 |
| 500 ft | 10.33 | 2.67 | 16.00 | 2.67 |
| 1,500 ft | 8.67 | 1.33 | 12.67 | 1.67 |

A separate noon check with the gear down at two and six metres above the strip showed the sunward wing and tail casting shadows through touchdown height. The view still ranks distant casters by a level-ground estimate. These captures do not establish visibility over a steep ridge.

## Done

2af82532. Seven projection and sun-view tests passed. The tools command type-checked. Quick gate passed. Inspected offscreen Metal captures at 100, 500 and 1,500 ft in morning and evening light and at two and six metres near touchdown. The rectangular border disappeared. Full workspace and physical TV checks remain open.
