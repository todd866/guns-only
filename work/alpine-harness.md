title: Set the skis down from the harness and balance on the stunt tow
area: world
rank: 90
size: 2h
state: done
needs: alpine-pop
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/
---
## Why

The flying pose switches instantly on first contact. Two parallel skis straddle the single tow with no supporting foot and the arms stay tucked during a grind.

## Good looks like

Let the wing lift the pilot into the harness. Extend the legs over the landing and put a ski onto the wire while the other foot and arms counterbalance.

## Prove it

Measure the transition at lift and contact. Check the supporting ski, release, flight and landing. Inspect real runs on the ordinary wing and Skyline.

## Done

Runtime 22c683d4. 91 winter and 4 audio pass, 2.17 cm peak relative pose change on Skyline contact transitions, lint/demo/pictures pass. Full suite still has the two baseline dogfight failures. Headless Apple Metal silent Skyline 8/9, 130 m cable, 9 m landing, no falls, +32, lift return. Wing 4.2 m, grabs four landings. Mac Release built, package and signature checked. Local launcher verified.
