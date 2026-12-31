title: Carry the rope over a visible row of wheels at Ted’s Express
area: world
rank: 107
size: 3h
state: open
needs: alpine-crossarms
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/village.rs core/crates/guns-app/src/wheels/winter/village/tower.rs core/crates/guns-app/src/wheels/winter/lift.rs core/crates/guns-app/src/wheels/winter/athlete/chair.rs
---
## Why

The chair jolts and the roller clicks arrive in sequence. The three solid blocks above each rope give the player no visible reason for either effect.

## Good looks like

Use the existing rope samples and roller timing. Shape the crossarm, wheel flanges, hanger clearance and support braces at a single tower. Terminate the cable at the platform, with a guide wheel and a clear unloading path. Keep the equipment planted in the slope. Retain the timing and alignment on all other lifts.

Check the direction of the first boot motion in world space. The roller response returns positive deflection for a positive hanger impulse. In db4e67f2 the pose feeds that angle straight into the leg basis. Its negative up vector then moves the ankle in the same direction as the knee. Verify the velocity on both sides of the roller and make the equipment lag the knee. Preserve the measured limb lengths, binding sockets and deck clearances. Keep the existing tests for the response itself.

## Prove it

Follow a chair past two successive crossarms in both directions. Match the wheel centres, grip, sway and audio event times on the same ticks. Include chair-view from under the tower and glide looking back across the rope. Check cost in both panes and thin edges above the multisampling cutoff. Follow docs/game/alyeska-art.md.
