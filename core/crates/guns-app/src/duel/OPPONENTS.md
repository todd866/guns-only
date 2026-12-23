# Making something to fly against

Nobody shoots here. A round is decided by a camera: hold the circle on the other one, near enough, for long enough.
A round is made of parts that do not know about each other:

| Part | What it is | Use it alone for |
|---|---|---|
| `Circle`, `Hold` | something kept ahead of the nose for so many seconds, from so near | a place beside a leader, a picture of a ship, anything to be pointed at |
| `Rules`, `Round` | two of them with a circle each, the time, the lowest height and the least distance; when the time is up, whoever held it longest has it | any contest between two |
| `Level`, `Mind` | hands that fly a jet after somebody: how hard, how late, how quick, how often they let up | anybody who has to chase |
| `Other` | whatever is up there: a tick, where it is, how it looks | a drone, a person, a recording |

## Another opponent of the same kind

Write a `Setup` beside `HALO` in `mission/duel.rs`: a name, the rules, `Fighter::bring`, and the rungs. A rung is a `Place` to begin
(ahead, right, above, turned, knots, all seen from the player) and a `Level`. Then add a mission to `mission/list.rs` with
`Task::Duel(&YOURS)`, and a line to the menu. The camera, the arrow, the hints, the result and the rematch come with it. What a player has
won is kept under the mission's id.

## Another kind of thing in the air

Implement `Other`: `step` moves it one tick of 1/120 s, and `person` says where it is and how it looks. `kind` picks the model. Then write a
function that fits `Bring`. `Drone` in `tests/duel.rs` is a whole one in fifteen lines. If it should be caught from any side, set `head_on` to 0.

A second person is an `Other` too: one that hands `step` that person's stick. That is not built.

## Rules of the house

- It flies by `Flight::step` with a stick, like the player, or it moves by itself like the drone. It is never given speed or turn.
- No chance: the same hands give the same round. Use the tick, not a clock.
- Numbers for levels are found by flying them: `a_better_one_beats_a_worse_one` and `an_ordinary_player_wins_the_first_within_three`.
- General flight only. No weapons, and no named manoeuvres.
