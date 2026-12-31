title: Measure the first two players on Apple TV
area: testing
rank: 4
size: 2h
state: open
needs:
skills: testing, tvOS
files: core/crates/guns-app/tests/front.rs apps/apple/tvOSUITests/
---
## Why

The native Back test assumes a flight. The first screen offers several activities.

## Good looks like

Record the actual cold start, selection, join, pause and return for a remote and pad. Distinguish simulated inputs from physical devices. Check the active game and seats, beyond foreground status.

## Prove it

Keep a reproducible trace and assertions for the state at each step. Record physical gaps separately using docs/game/apple-tv.md.

## Integration evidence

The TV driving choices have eight layouts. The Lean model checks that Drive is present, Swap and Solo require a pair, and distinct controller identities remain distinct along any sequence of modelled choices. Rust compares those rows and moves as well as 64 ownership cases against the Lean fixtures. The broader pause test tries 6,144 layouts. It checks which command a row issues. It does not exercise every possible sequence of screens.

At b67b9eab, 53 tests passed across front, pair, road and drive. One road survey was ignored. Both players can open Settings and pass control back through Pause and the front screen with the remote in either seat. An independent trigger test moved each car in turn. The full gate at 88b665dd passed lint and the demo but stopped in dogfight at the two known failures recorded in road-stops.

At 88b665dd the 960 by 540 software captures show blue and gold drivers, independent controls, a shared pause menu ending in Main Menu, and matching truck sightlines across TV and Mac. The close Mac wheel has a centre mark and the dash has inset vents. Six vehicle rigs on both profiles passed the static Blender sightline check. These captures do not measure hardware performance. Physical controller assignment, real play after sleep and a signed distribution build remain to be observed.

## Checks so far

From core, run cargo test --locked --profile quick -p guns-app --test front -- --nocapture.
The fresh television test starts with empty settings and no Cub loaded. It uses the game
clock and simulated controllers. The remote goes first in one run and the pad in the other.

| Step | First controller | Second controller | Result |
|---|---|---|---|
| Base | 41 | absent | One walker |
| Join | 41 | 42 | Two walkers and two views |
| Invitation interrupted | 41 | absent | Offer gone, both places kept |
| Reconnected | 41 | 43 | Neither walker gets into a vehicle |
| New offer accepted | 41 | 43 | Load the Cub, then two racers |
| Lead disconnected | absent | 43 | Second player keeps the second plane |
| Lead returns | 44 | 43 | Same two seats |
| Second player pauses and resumes | 44 | 43 | Still racing |
| Back to exploring | 44 | 43 | Same two positions on the ramp |

All ten front tests passed against the game library at ff644107. The separate Swift
press check passed for overlapping holds, changing controllers and late cancellation.
The television app and Back test type-checked for the simulator. The Back test now
starts silently without reading or writing the player's saved trip and checks the
game's own pause and top-level signals. Running it on the simulator and checking the
journey on a television with a physical remote and pad are still outstanding.
