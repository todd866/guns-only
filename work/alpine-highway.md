title: Shorten the wait for the road out of Alyeska
area: world
rank: 90
size: 2h
state: done
needs: alpine-surface
skills: rust, web
files: apps/web/main.js apps/web/test-alpine.mjs apps/web/index.html tools/qa/alpine-road.mjs
---
## Why

The quick resort start holds the last picture for a long time when going to the road. The game reports a gap of over sixteen seconds.

## Good looks like

Prepare the highway promptly without fetching the full map during a ski lap. Keep the browser responsive, the parked car and both balances intact. Retain the memory limits for phones.

## Prove it

Measure elapsed time and actual browser frame gaps separately. Leave the resort and come back on both desktop and phone. Check the next ticket and a second exit.

## Done

Web 6ba08724. Direct exit game-frame gaps 13.5/13.5/18.4 s before and 7.8/11.4/13.4 s after in three pairs. Silent Apple Metal storm and touch round trips twice each, verified progress stages, second wallet and passes, next ticket and no second fetch. Inspected light/dark phone and laptop. Last storm run 60 fps. Saved car test passed. Lint and demo passed. Full suite has same two dogfight failures.
