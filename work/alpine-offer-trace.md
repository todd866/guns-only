title: Follow a passenger tip from the glass to the pilot wallet
area: testing
rank: 87
size: 2h
state: open
needs: alpine-summit-exit
skills: web, testing
files: tools/qa/alpine-charter.mjs tools/qa/alpine-charter-touch.mjs apps/web/controls.js tools/qa/alpine-input.test.mjs
---
## Why

A passenger offered 55 credits while the steering thumb stayed down. One flight missed that payment. Later attempts passed without explaining where the tap went.

## Good looks like

Keep a short record of each offer tap, the contacts still on the glass and the control changes the game received. When the input queue fills, combine consecutive steering samples before losing an action. Keep the payout and ski handoff checks.

## Prove it

Check a normal tap, a quick tap between frames and a missing press or release. Play the silent touch charter through the three offers, a safe landing and the ski descent. Inspect the saved evidence.
