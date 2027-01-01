title: Something stands on the pavement
area: world
rank: 80
size: 3h
state: open
needs: part-shades
skills: rust
files: core/crates/guns-render/src/land core/crates/guns-life/src
---
## Why

The streets have shops and traffic, and the pavements are empty. A town without a bin, a bench or anybody waiting for a bus looks shut.

## Good looks like

By kind of street: bins, benches, a newspaper box, a bicycle against a rail, a board outside a cafe, planters, and in winter a heap of cleared snow
at the kerb and a grit bin. A few people walk, wait or carry something; they step aside for a car on the kerb. Nothing blocks a door, a crossing
or the way a player walks. The pavement itself is worn: joints, a stain below a shop's door, dark spots of old gum.

## Prove it

Pictures of three streets, near and from the driving seat, by day and night. Walk one block and drive one: nothing stands in a road, nobody walks
through a wall. Within the picture budget with two players.

## Street pedestrians

The Alaska tour now has `pavement`, `driver-seat` and `street-minute` stops. At four metres the planted boot meets
the slab, with a shadow at the heel. The hat, mittens and simple face are clear. From the cab a red coat stands
out across the junction. In Fairview a walker passes behind the bank. The west alley and car parks hide most of
the figures. The minute check compares consecutive picture lists within 60 m and reports any missing neighbour.

## Downtown and kerb parking

The seven 1280 by 720 tour cameras are fixed in `people_in_the_driving_tour`. A person counts within 90 m
with chest in frame and a clear line through the building footprints. Cars, other people and the map can
still cover part of a person. The timings are warm CPU milliseconds for `Street::show` with a stationary
driver and no passing traffic, median of eleven sets of a hundred calls. They exclude the initial survey.

| Stop | People | Before | After |
|---|---:|---:|---:|
| city-downtown | 11 | 0.0159 | 0.0057 |
| city-downtown-west | 8 | 0.0160 | 0.0061 |
| city-midtown | 4 | 0.0071 | 0.0123 |
| city-fairview | 12 | 0.0042 | 0.0066 |
| home | 5 | 0.0037 | 0.0123 |
| city-downtown-dusk | 10 | 0.0148 | 0.0047 |
| town-dusk | 6 | 0.0119 | 0.0128 |

TV life batches and projected shadows, in calls / instances / triangles. Counts exclude land batches,
including distant car boxes. The combined totals went from 93 / 995 / 146284 to 91 / 891 / 143684.
A device run is still needed for frame time.

| Stop | Bodies before | Bodies after | Shadows before | Shadows after |
|---|---:|---:|---:|---:|
| city-downtown | 28 / 439 / 69098 | 29 / 380 / 66484 | 1 / 97 / 194 | 1 / 80 / 160 |
| town-dusk | 30 / 200 / 37444 | 27 / 176 / 37440 | 1 / 87 / 174 | 1 / 83 / 166 |
| resort-parked | 32 / 132 / 39294 | 32 / 132 / 39354 | 1 / 40 / 80 | 1 / 40 / 80 |

The shared placement rule gives 1144 kerb cars. The four old meshes used 328, 328, 360 and 348 triangles
and 61408 bytes of vertices and indices together. The existing car, wagon and pickup use 318, 298 and
412 triangles close up, plus 288, 288 and 400 with snow. The pair of boxes takes 28 triangles or 12 far away.
Estimated 64-bit resident records excluding collection overhead went from 72 to 80 bytes per car
(82368 to 91520 bytes). One old placement and two new box rows each take 32 bytes per car on the GPU.
The person has 690 triangles close up and 194 far away.

Checked all seven pictures, pavement, driver-seat, the shop at five metres, the swimmer and stage start.
The yellow coat stands clear of the glass, boots on snow and head below the lintel. The red coat and bag
read from the wheel. The west alley still has people facing a blank wall. In both seasons the pickup tyres
meet the road in the eight-metre view. The winter view from the wheel shows snow on the parked cars.
All seven gate pictures matched. The unchanged first drive tests now pass, including the pause check.

Both drivers at 5, 15 and 25 m/s passed on the open walk, against a wall and by a recess. The smallest
side clearance was 1.45 m. The 478 m drive had 39576 pedestrian instances and no changes inside 60 m
over 3600 moving pictures. Arbitrary blockages remain unproved. Two cars can exhaust the last search
for clear space at runtime. There is no separate route around a tail and no guarantee of continuity
under every camera turn at the instance limit.
