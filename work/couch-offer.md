title: Offer the game that actually starts
area: remote
rank: 2
size: 2h
state: done
needs:
skills: rust, testing
files: core/crates/guns-app/src/app.rs core/crates/guns-app/tests/crew.rs
---
## Why

Joining a jet can offer the hoist and start formation flying.

## Good looks like

Derive the words and the destination from the same decision. Use the joining device. A join press never starts a different activity. A live winch rescue gains an operator in place.

## Prove it

Extend the crew tests to compare the displayed offer with the resulting seats in free flight and rescue. Test remote and pad in both orders.

## Done

266778a0 on f20496fe. Quick gate passed. Compiled the game and crew tests on Linux against cached dependencies. All 16 passed. Both TV remote and pad orders, jet and helicopter, live rescue after idle, third controller, disconnect and expiry. Before the fix a third pad changed the remote prompt to A. Full workspace gate and physical TV play remain unverified.
