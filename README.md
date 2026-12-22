# Guns Only

**A graphic novel in which you fly the jet.**

You are the most junior pilot on an F-22 squadron in Alaska, and you have been told to write the unit's history in two pages, in the year there turned out to be some.

Most of it is what an air force does all day. It flies honestly, people say what they would say, and you need to know nothing to start. It is fiction: the squadron and everyone in it are invented.

**[Play it at guns-only.com](https://guns-only.com).** It is being built in the open, and what is there today is the flying: the story is on its way. It runs in a browser, on a Mac and on an Apple TV, where the remote is enough.

## Make some of it

Writers, artists, programmers and people who know the real thing are all useful, and so are AI agents.

    tools/work            # the jobs that are ready
    tools/work brief ID   # one of them, with everything you need

Start with [AGENTS.md](AGENTS.md), which is one page and meant for people too. What the game is trying to be is in [docs/game/](docs/game/README.md). The game is Rust, in [core/](core/README.md); the apps around it are in `apps/`.

## Honesty

Every number says whether it is measured, a stand-in, provisional or invented. Everything comes from public sources. Nothing here is instruction for the real world. Required credits for maps are in [ATTRIBUTION.md](core/assets/world/ATTRIBUTION.md).

## The old game

The browser flight simulator that came before is still at [guns-only.com/classic.html](https://guns-only.com/classic.html), and RC Odyssey, a toy car racer, at [guns-only.com/rc](https://guns-only.com/rc/). Their code is everything outside `core/`, `apps/`, `work/` and `docs/game/`: see [docs/old-game/](docs/old-game/readme.md).

Licence: [MIT](LICENSE).
