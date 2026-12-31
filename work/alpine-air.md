title: Read terrain wind and time the flare on every wing run
area: world
rank: 90
size: 2h
state: done
needs: alpine-harness
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/
---
## Why

The ordinary runs use constant wind even in a storm. The instrument mentions a flare at liftoff.

## Good looks like

Fly in moving terrain air on every course. Show what the air is doing and ask for a flare only on approach. Keep the forecast, rivals and wind indicators in agreement.

## Prove it

Check landing predictions, local races, both weather settings and a full rendered flight.

## Done

Runtime 697c98c4. All 92 winter and 4 audio checks passed. Lints, demo, pictures and privacy recheck passed. Full suite still has the two baseline dogfight failures. Silent Apple Metal desktop and phone flights showed wind instead of flare at launch, forecast 42 m long and landing 41.9 m out, dive race 5.1 m from centre and +15, glide race -30, Skyline 8/9 and 130 m cable. Mac Release built, package and signature checked.
