title: Build only the views needed when a second driver joins
area: world
rank: 98
size: 1h
state: underway
needs: gravel-power
skills: rust
files: core/crates/guns-app/src/screen.rs core/crates/guns-render/src/panes.rs apps/apple/Shared/Log.swift apps/apple/scripts/check-history.swift
branch: integration/rally-device
---

## Why

The transition to two cars rebuilt the old full-screen targets at the
new resolution just before throwing them away. Returning to one driver
also resized both outgoing views.

## Good looks like

Apply the new render scale directly to the incoming views. Keep the
same quality and camera layout. Record setup time, drawable wait and
draw time on the transition even when the new timing window starts at zero.

## Prove it

Check the solo, shared and unchanged paths. Run the frame history test,
the full gate and a silent rally on the television. Compare the first
second and steady pacing separately.
