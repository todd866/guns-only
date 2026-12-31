# Guns Only

**Fly a fighter over Alaska, then get out and drive.** A small world to fly, drive, ski and explore, that you can play in a browser in seconds.

### [Play it at guns-only.com](https://guns-only.com)

It runs in a browser, on a Mac and on an Apple TV. A keyboard, a controller, a phone or the television remote is enough, and you need to know nothing to start.

## What there is

- **An F-15EX that flies honestly.** It has weight, runs out of speed in a hard turn, and takes off, joins up and lands as a real crew would.
- **Dogfights with the gun,** one jet against another, against pilots who get better. Shot down, you eject, come down by parachute and are picked up.
- **Roads to drive:** Anchorage in winter, the highway along the water, the mountain road to the ski hill, and a truck, a rally car and karts to do it in.
- **The ski hill:** skis or a snowboard, alone or together.
- **Low flying, formation,** laps of the runway and a flight school in a trainer.
- **A helicopter** that hovers, lands in snow and on ships and roofs, and winches people out of trouble.
- **A bush plane** and a gravel bar to land it on.
- **On the air base:** a tug with a jet behind it, a small drone to race round a hangar, and an ordinary working day to do it all in.
- **Two people on one sofa,** with a controller each.
- **Anchorage, the Knik glacier and the Matanuska Valley** from open maps and satellite data, with their roads, airfields and traffic.

More small games on the same map are on the way: [what is being worked on](work/README.md).

The [latest Mac build](https://github.com/todd866/guns-only/releases) is under Releases.

## Make some of it

Artists, programmers and people who know the real thing are all useful, and so are AI agents.

    tools/work            # the jobs that are ready
    tools/work brief ID   # one of them, with everything you need

Start with [AGENTS.md](AGENTS.md), which is one page and meant for people too. What the game is trying to be is in [docs/game/](docs/game/README.md). The game is Rust, in [core/](core/README.md); the apps around it are in `apps/`.

## Honesty

Every number says whether it is measured, a stand-in, provisional or invented. Everything comes from public sources. Nothing here is instruction for the real world. The squadron and everyone in it are invented. Required credits for maps are in [ATTRIBUTION.md](core/assets/world/ATTRIBUTION.md).

## The old game

The browser flight simulator that came before is still at [guns-only.com/classic.html](https://guns-only.com/classic.html), and RC Odyssey, a toy car racer, at [guns-only.com/rc](https://guns-only.com/rc/). Their code is everything outside `core/`, `apps/`, `work/` and `docs/game/`: see [docs/old-game/](docs/old-game/readme.md).

Guns Only is free and open source. The code uses the [MIT licence](LICENSE). The [map data](core/assets/world/ATTRIBUTION.md), [star catalogue](core/assets/sky/ATTRIBUTION.md) and [recordings](core/assets/sound/SOURCES.md) have their own credits and terms.
