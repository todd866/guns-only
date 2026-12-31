# Courses: a way from a start to a finish against the clock

A course is whatever is gone along in time: a road for a car, gates for a drone, later a river or a slope. Nothing in `core/crates/guns-app/src/course/` knows what goes along it.

| File | What it does |
|---|---|
| `read.rs` | turns a text file into a plan. The file's format is at the top of `read.rs` |
| `lay.rs` | puts a plan on the map: a line of points 4 m apart with heights and widths, and gates across it |
| `run.rs` | the clock, which gate is next, and where a mistake is made good |
| `tape.rs` | what the hands did in every tick. Played again it is the ghost |
| `bends.rs` | finds the bends and crests of a line, and when to call them |
| `page.rs` | the clock, one hint at a time, and the finish with "again" lit |
| `check.rs` | whether a course can be gone along on the real map |

## Add a course

1. Copy `course/all/hatcher-pass.txt` or `hangar.txt` to a new file in `course/all/`, and add its name and text to `ALL` in `course/mod.rs`. A course needs no code.
2. A course along the land has `through:` places, east and north in metres, each on or near a road. Between one place and the next the line takes the shortest way by road, so where a road bends back on itself put a place between, or the line will cut across. `line: gravel` keeps to unpaved roads, `road` to any.
3. Check it: `cargo build --locked --profile quick -p guns-tools`, then from `core/`: `./gpu-env target/quick/guns courses` (leave out `gpu-env` where there is a graphics card). It says of each course how long it is and what is wrong with it, and ends with 1 if anything is. Give it file names to check only those.
4. A course that something is driven or flown along needs a test that goes along it by script, on every kind of control. `tests/rally.rs` is the pattern.

The numbers of a file: `gates` is how many metres apart gates are, `wide` how wide a gate is, `par` the seconds that somebody takes who has done it a few times. Bends are not written down: they are found in the line.

## Add a game

1. A game is a module in `guns-app/src/` that holds a `Run` and whatever moves: `rally/` and `quad/` are the patterns. Its rule for one tick takes only the hands and the land, so that the same hands give the same drive twice.
2. Add the course file with `for:` naming the game, and have the game find it with `course::find`.
3. A new `Go` in `menu.rs` needs its word in `WORDS`, its `name` and `does`, and a place in `choose.rs`. What each kind of hand does is the game's own `hands.rs`: nothing else may change the simulation.
4. Check it: `cargo test --locked --profile quick -p guns-app`, with the drivers of every skill on every control finishing and the better ones sooner; then `tools/gate`.

A road across a hillside is drawn nearly level where the ground under it leans, with the fill under its lower edge down to the ground, and a wheel stands on the same surface: the rule is `roads::lie` in `guns-world`, and nothing else is to be levelled. (judgement)
