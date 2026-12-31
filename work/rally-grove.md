title: Prepare the woods in parallel on a large camera cut
area: world
rank: 99
size: 2h
state: underway
needs: rally-pace
skills: rust graphics
files: core/crates/guns-render/src/land/plants.rs
branch: integration/rally-device
---
## Why
Jumping from the base to the rally start asks for hundreds of vegetation squares in one frame.
## Good looks like
Keep all near and distant vegetation present from the first picture. Spread large batches across at most three native threads. Preserve serial streaming for ordinary driving.
## Prove it
Compare placement bytes, shadows, groups and origin assignments across Alaska and with a short origin pool. Inspect the shared rally and measure the device transition.
