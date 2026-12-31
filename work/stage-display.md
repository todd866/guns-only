title: Time Hatcher Pass on the television display clock
area: world
rank: 98
size: 1h
state: underway
needs: stage-duel
skills: rust swift
files: apps/apple/tvOS/GameViewController.swift apps/apple/Shared/Game.swift apps/apple/Shared/Log.swift core/crates/guns-app/src/rally/guest.rs core/crates/guns-app/tests/rally.rs core/crates/guns-ffi/include/guns.h core/crates/guns-ffi/src/abi.rs core/crates/guns-ffi/src/lib.rs core/crates/guns-ffi/tests/header.rs
branch: integration/rally-device
---

## Why

The simulator input trace advances its own clock. A television needs real display timing.

## Good looks like

Start two local rally drivers with their own cameras, leave audio off and saved games alone.
Tag the frame history separately and retain normal display timing.

## Prove it

Run the display clock trial and header tests. Verify the signed package and check two-pane
rally samples on a physical television.

The first physical launch exceeded the scene creation deadline in the shader compiler.
Move engine creation off the television main actor and start display ticks only when active.
