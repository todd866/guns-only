title: How a snowboard slides
area: world
rank: 65
size: 2h
state: open
needs: 
skills: rust, flight
files: core/crates/guns-flight/src/
---
## Why

The run down the mountain needs a board that grips, slides and leaves the ground, and nothing here does yet.

## Good looks like

A small model of its own in `guns-flight`. An edge that is set bites and turns; one that is not slides. Speed is spent on turns and won back on the slope. It leaves the ground over a lip and lands well or badly by the slope it meets. It takes left and right, a lean forward or back, and one press to jump. How fast it goes and how hard it can turn come from public sources, in `docs/game/facts.md`, each saying how sure we are.

Not wanted: a run, a page, tricks or a menu line. The run is `snowboard`.

Played by the television remote alone, held sideways, on the scheme in `docs/game/remote.md`, and by everything else. Nothing to read first. No link to the story.

## Prove it

Tests ride it by script down a plain slope: it holds an edge, slides without one, stops across the hill, and jumps as far as its speed says. The same hands give the same ride.
