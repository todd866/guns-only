# What stands about

The same place can be something else on another day: a mast that goes up in stages, road works that move, an aircraft that is away. A text file says so. It needs no code and no model.

Files are `props-NAME.txt`, beside [the mail](inbox.md) and under the same rules: `core/assets/inbox/` is not in this repository, and `tools/private-mail` stops a build that has any but the sample's. The sample is `core/crates/guns-app/tests/inbox/props-road.txt`.

**Everything here is general.** No real position, defence or routine goes in a file in this repository.

```
# A line that begins with # is for whoever reads the file.
[mast-2]
kind: mast
at: -36876 -7327
size: 5
days: 2

[works]
kind: road-works
at: -36871.6 -7354
heading: 81.3
days: 2-4
needs: claimed, not trained
blocks: yes
```

| Heading | |
|---|---|
| `kind`, `at` | Each has both. `at` is metres east and north of the middle of the map of Alaska; heights come from the ground. |
| `heading` | Which way it faces or runs, in degrees. North if it does not say. |
| `size` | How much of it there is: see below. |
| `days` | `2`, `2-4` or `2-`. Every day if it does not say. |
| `needs` | Marks, as in the mail. It is there only if all of these are so. |
| `blocks: yes` | It is meant to be on a road. Traffic stops short of it, and stays there. |

A stage is a thing of its own, with its own name and days.

| Kind | What it is | `size`: what it counts, the usual, the most |
|---|---|---|
| `mast` | a lattice mast, red and white, with a lamp on top | pieces of 6 m: 5, 20 |
| `cars` | a queue. The first is at the place, and the rest are behind it | cars: 6, 30 |
| `sandbags` | a wall, breast high, that begins at the place | lengths of 2 m: 4, 40 |
| `snow-fence` | the same, of slats | lengths of 3 m: 10, 60 |
| `cones` | a row | cones, 3 m apart: 6, 60 |
| `road-works` | two striped boards, cones, a heap of earth. One lane wide | metres long: 18, 60 |
| `netted-tank` | a round fuel tank under a net | metres of radius: 6, 20 |
| `boards` | boarded windows, on a wall that is there. It faces away from the wall | windows: 1, 12 |
| `trailer` | the back half of a lorry | |
| `train` | an engine and tank wagons, standing on the track that is there | wagons: 8, 40 |
| `missing-aircraft` | nothing, where an aircraft is parked on other days. `at` is within 15 m of it | |

Trucks, people and the small drone run into all of it. Whatever flies crashes into what is as tall as a building: a mast, a train, a netted tank or a trailer. The day is the one that the mail is on, in free flights too.

## Reading it over

`guns inbox FOLDER` looks at it with the mail, on the real map:

- It is on dry ground, off the runways, and in nothing that is there already.
- It is off the roads, or says that it blocks one and does.
- Boards have a wall behind them, and a train has a track under all of it.
- No two that can be there together stand in each other.
- Every errand can still be done on every day: no place of it is covered, and a truck gets past on one side or the other.
- A mark that nothing gives, and a day that there is no file for.

`guns props OUT 960x540 FOLDER EAST NORTH` draws a place on every day, from the road and from the air.

A new kind is a word and a size in `Kind`, what it is made of in `Prop::pieces`, and a shape in `guns-models/src/living/props.rs` if none will do. Keep a piece under 200 triangles near and 80 far: there may be hundreds.
