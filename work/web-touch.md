title: Fly with a thumb on a phone
area: web
rank: 10
size: 3h
state: done
needs:
skills: javascript, rust
files: apps/web/controls.js apps/web/index.html core/crates/guns-web/src/lib.rs
---
## Why

Most people who tap a link are holding a phone. On the live page they can watch and not fly.

## Good looks like

One thumb anywhere on the glass flies as the television remote's pad does: slide sideways to lean, up and down to climb or dive, lift to level. A tap on a corner pauses. It reports the existing remote device; no new flight law. Turning the phone upright does not break it. **The branch `native-learn` is changing the same files for phones: read it first, and build only what it lacks.**

## Prove it

`node apps/web/test.mjs` with a touch context: a slide right turns right. Pictures at 844x390 and 390x844.

## Done

node apps/web/test.mjs in Chromium with a touch context: 10 pixels lean the jet, a slide right turns right, up climbs, lifting levels, a tap is the menu, Back and a hidden page pause, 844x390 and 390x844, 48-point buttons. tools/gate --full passes. The page asks for 523 MB of graphics memory and 264 MB for the program with all the land; 1.17 MB before flying. Not tried on a real phone.
