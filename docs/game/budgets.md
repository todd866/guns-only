# Budgets

A stranger waits for the download and feels every slow frame. Both are part of the game's quality.

## Size

`tools/gate` measures these. If a job needs more, take something out, or say so on the card and let whoever leads decide. What is new for a part of the game should arrive while the one before it is being read, not before the first flight.

| Files | At most | Why |
|---|---|---|
| `core/assets` | 89 MB | the whole game's data as it is stored; raised from 60 on 22 December 2026 because there are two maps, of which a player waits for one at a time, and from 80 on 2 January 2027 with the models, the pickup's own cab and the cars of the streets |
| `core/assets/world/world.*` | 32 MB | the first land, which is nearly all of the first wait |
| `core/assets/world/alaska.*` | 32 MB | the second, the same |
| `core/assets/models` | 30 MB | one jet and one cockpit take 16; raised from 22 on 2 January 2027 because five insides now carry their own daylight, 1.5 MB, and their surfaces are being remade; the pickup's cab, 2.7 MB, is fetched quietly once somebody drives; six cars of the streets with four sizes each are 1.4 MB. They arrive after the first flight has begun |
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

Use `guns drive OUT SIZE seward tour STOPS mac against without=DRIFTS,CRUMBS` for paired frame times and pictures, with `tv` for television or `scale=0.67`, `metalfx=0.6` or `same` in place of the switches, and `shaders=FOLDER` to draw the second way with edited shader files instead of building them in. It draws both ways in turn, so it can see 0.1 ms on a busy machine; the plain times beside it cannot.

The scene may be drawn smaller to keep the rate; the instruments and words never are. Sound is built on short public-domain recordings: about 0.9 MB for flying, fetched after the first picture, 0.7 MB more with the helicopter, 1 MB more only when the story goes on the ground, and a third of one only for the flypast's singer. The sound thread never waits, allocates or logs.

If your job draws or runs something every frame, say on the card what it costs and how you know. "I could not measure it here" is a good answer; a guess given as a measurement is not.

### Free Drive snow plough

Daylight, 1280 × 720, TV detail at full scale. Counts from the land and body passes of
`guns plough OUT tv day yard,behind`. The comparison build omitted the two parked ploughs,
loose cones and street snow. Both builds kept the two signposts and the same camera script.
The road view follows the same driven plough in both builds.

| View | Land triangles / calls before | Bodies before | Land triangles / calls after | Bodies after |
|---|---:|---:|---:|---:|
| Yard from the road | 1,781,361 / 124 | 240 / 1 | 1,781,361 / 124 | 15,128 / 9 |
| Road from behind | 1,338,694 / 103 | 10,220 / 12 | 1,338,862 / 103 | 10,648 / 14 |

Adjacent rows with identical cuts share a snow section. The two qualities use the same cuts and
wheel contacts. These counts exclude spray particles. Software rendering cannot establish whether
street snow meets the 0.1 ms target on Apple TV.

For the picture check, run `guns plough OUT` in the quick build. It draws nine views at each
quality in daylight and at dusk. The yard shows both blades from the road. The seat shows
the left marker and the gauges. The overhead view shows the cut and the split view puts
the second driver behind it. These views do not time the renderer or check an entire route.

## Apron karting in Free Drive

`guns karting OUT` draws the approach, grid, first bend, finish and split screen at
1280 × 720 on TV and Mac in daylight, snow and darkness. The counts below are
triangles / calls in the last pane at TV quality in daylight. The baseline uses
the bare apron before adding the circuit. Both grid cameras are three metres
short of the line. The final solo camera moved from the left lane to the centre.

| View | Land before | Bodies before | Land after | Bodies after |
|---|---:|---:|---:|---:|
| Grid from the kart | 974,821 / 103 | 1,780 / 5 | 974,986 / 103 | 53,442 / 28 |
| Split from the second car | 723,892 / 79 | 14,278 / 21 | 723,892 / 79 | 44,424 / 35 |

The grid includes three guest karts in solo play and one in split screen.
These software renders measure geometry only. Frame time needs a device.

## Attack helicopter

Before this aircraft there were no files, triangles or calls for it. The model directory goes
from 20,576,775 to 21,923,151 bytes. The six files below add 1,346,376 bytes on selection.
Free Drive uses a shape built in code to park it without fetching those files.

| View | Triangles in mesh | File bytes |
|---|---:|---:|
| Near | 7,968 | 475,312 |
| Middle | 2,064 | 146,140 |
| Far | 1,396 | 105,976 |
| Both seats together | 7,212 | 488,980 |
| Shared colour and detail | 0 | 127,850 + 2,118 |
| Parked in Free Drive, near / far | 690 / 404 | 0 |

Per view, the near model adds three indexed colour calls for solid, tint and glint.
The cockpit uses the same three submissions with empty glass ranges. The two spinning
discs share one instanced call (96 triangles each). Lamps share another. The parked shape
uses one batch at its chosen distance. These counts exclude shadow, depth, motion and
instrument passes. They come from the draw code and mesh indices, without device timings.

## Snowmobile in Free Drive

The winter pass at 1280 × 720, television quality, from `guns sledding`. Each
pair gives triangles / calls. The first pictures already included the moving
machine. The second added the pull-out, parked vehicles, snow on the cowl,
rider and instrument refinements. The terrain counts stayed the same in these
three views. The counters cover land and bodies, excluding powder and the HUD.

| View | Land | Bodies before | Bodies after |
|---|---:|---:|---:|
| First turn | 295,340 / 14 | 4,056 / 14 | 6,422 / 16 |
| Over the bars | 316,820 / 15 | 3,194 / 10 | 4,256 / 12 |
| Climb | 281,516 / 14 | 4,024 / 14 | 6,052 / 15 |

The final road approach shows 255,475 / 19 for land and 14,066 / 21 for
bodies. The second pane in the split picture reports 218,055 / 17 and
8,762 / 24 respectively. Both cameras moved between rounds. These are counts
from software rendering. Device timings are still needed.

One second after the winter release the television camera looking uphill
reports 267,829 / 24 for land and 1,966 / 14 for bodies. The powder front
adds at most 132 puffs and uses the existing puff pass. Each pane draws the
front from its own eye. The summer crossing has no release.
