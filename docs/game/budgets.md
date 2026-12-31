# Budgets

A stranger waits for the download and feels every slow frame. Both are part of the game's quality.

## Size

`tools/gate` measures these. If a job needs more, take something out, or say so on the card and let whoever leads decide. What is new for a part of the game should arrive while the one before it is being read, not before the first flight.

| Files | At most | Why |
|---|---|---|
| `core/assets` | 80 MB | the whole game's data as it is stored; raised from 60 on 22 December 2026 because there are two maps, of which a player waits for one at a time |
| `core/assets/world/world.*` | 32 MB | the first land, which is nearly all of the first wait |
| `core/assets/world/alaska.*` | 32 MB | the second, the same |
| `core/assets/models` | 22 MB | one jet and one cockpit take 16 |
| `apps/web` | 0.2 MB | the page is a shell and holds no game |

## Time

| What | Must hold | How it is measured |
|---|---|---|
| Pictures a second | 60 on a fanless MacBook Air and on an Apple TV 4K | `guns time` on that machine. **Nothing on a machine without a graphics card counts as evidence** |
| One picture | at most 18.5 ms for 95 in 100, 22 ms for 99 in 100 | the same |
| One step of the simulation | 1/120 s of flight in well under 1 ms | tests in `guns-flight` and `guns-app` |
| From opening the page to flying | first flight before the full-detail jet, cockpit and trees arrive | `apps/web/test.mjs` prints what was sent and when |
| Memory on an Apple TV | well under 2 GB, where the system closes a game | on the device |

**One game, two pictures.** On an Apple TV a steady rate comes first, with one player or two: `Quality::TV`. On a MacBook Air with an M5 the picture should look as good as it can at 60 a second: `Quality::MAC`. The game itself is the same on both. So anything new that is drawn says what each of the two gets, has a cheaper form for the television if it costs more than 0.3 ms there, and is looked at and timed at both settings.

Use `guns drive OUT SIZE seward tour STOPS mac against without=DRIFTS,CRUMBS` for paired frame times and pictures, with `tv` for television or `scale=0.67`, `metalfx=0.6` or `same` in place of the switches. It draws both ways in turn, so it can see 0.1 ms on a busy machine; the plain times beside it cannot.

The scene may be drawn smaller to keep the rate; the instruments and words never are. Sound is built on short public-domain recordings: about 0.9 MB for flying, fetched after the first picture, 0.7 MB more with the helicopter, 1 MB more only when the story goes on the ground, and a third of one only for the flypast's singer. The sound thread never waits, allocates or logs.

If your job draws or runs something every frame, say on the card what it costs and how you know. "I could not measure it here" is a good answer; a guess given as a measurement is not.
