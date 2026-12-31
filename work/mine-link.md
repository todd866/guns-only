title: Mine together on a Mac and an Apple TV
area: people
rank: 115
size: 3h
needs:
state: underway
branch: job/mine-link
skills: rust, swift
files: core/crates/guns-app/src/mine/link.rs, core/crates/guns-app/src/mine/space.rs, apps/apple/Shared/Game.swift
---
## Why

Each pilot gets the whole screen. One cuts a seam while the other scoops the loose ore and brings it home.

## Good looks like

Choose SOMETHING ELSE, TWO PLAYERS, MINE LINK on the TV. On the Mac choose MINE LINK. Use one trusted local network.
The Mac hosts one Apple TV. Allow local network access on each device when prompted.
The first compatible peer joins automatically. Use one host per network.
Each pod starts with a beam and a twelve-unit hold. Follow the glass to a vein, hold fire,
then fly through the fragments. Return to HOME, the ship bay or the rig to bank the load.
The first job takes twelve units between the pilots. Excess counts towards the next job.
Either pilot can pause both. Restart, suspension or a lost connection starts a new shift.
The host keeps banked ore, job progress and earned equipment between shifts. Loose cargo stays behind.
Five units widen the beam, twelve extend the scoop, and thirty increase cutting speed.

## Prove it

Run the guns-app mine tests, the space integration test and the offscreen space link pictures.
On the devices confirm different cameras, movement of both pods, matching ore counts after delivery,
pause from either side and a fresh shift after reconnect. Check local split-screen separately.

## Reconnect checks

From core, run `./gpu-env target/quick/guns space target/rejoin 960x540 tv reconnect`.
The first view shows the lit tunnel mouth with the partner above it. The beam test cuts into
the rock below the surface. Compare fresh.png and rejoined.png. The tunnel mouth, lamps and
rock should match. On the software renderer both images matched byte for byte at faba0a8e.
The mesh changed from 98,914 triangles to 98,948 after cutting and returned to 98,914 on reset.

After building the Mac release, run `apps/apple/scripts/check-mine-link.sh` from the repository
root with the path to the app's Resources/assets directory. This uses two offscreen Metal layers
and loopback Bonjour. Both pods must deliver, reset and exchange fresh packets, with twelve ore
back in the bank on each screen. The interval includes both engines and a timer. Compare the
timer delay and individual engine timings before attributing a long interval to rendering.
This check does not measure the TV hardware or the wireless link.

## Three entrances and the belt

From the yard, follow the amber rails to the west hoist for emerald or the blue lamps
to the east vent for platinum. The narrower vent has a blind turn. Both runs open into
a gallery with a third exit through a crosscut at 208 m depth in the original shaft.
Flying out past the stacks brings four detached claims into reach. The ice giant is a
fixed bearing. The four smaller bodies can be cut and their ore returned to the yard.

After the first contract, a fresh shift starts with the surface gold worked out. From
home the crew splits west and east, unless a pilot steers to a different approach.
Use matching version 4 discovery and handshake on both devices. Earlier builds simulate
a different world and are intentionally invisible to this pair.

Use the space tool's works view for launch, yard, belt, hoist, vent, gallery and shaft.
The initial render exposed floating collars, a blocked sightline to the gold and an
approach that switched to an orbital target mid-flight. The apron now supports both
collars, the waiting notice sits below the ledger and the route selection respects altitude.

## Yard lighting

The first yard view showed a flat apron, bright crystal spikes and towers without shadows.
Site steelwork now casts shadows in the same maps as terrain. The low sun crosses the ore faces
from the right. Four station-keeping lamp drones steer paired LED banks onto the two gold cuts
and the approaches. The light is visible on the rock, without adding fog in vacuum.
The gold follows a fracture and disappears when worked. Chunk remeshing also replaces its scree.

Compare `guns space OUT 1920x1080 works native` with `guns space OUT-TV 1920x1080 tv works native`.
The native flag preserves each quality tier's starting resolution. The tender and face views check
the optics and receiver. The two tool rails should clear the central flight instruments.
The first raised benches blocked the third automated flyover. A central gap now keeps that flight clear.
