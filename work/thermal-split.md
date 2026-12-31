title: Hold frame pacing when the living room TV is hot
area: world
rank: 99
size: 1h
state: underway
needs: jade-body
skills: rust graphics
files: apps/apple/Shared/Game.swift core/crates/guns-app/src/pace.rs core/crates/guns-app/src/screen.rs core/crates/guns-ffi/include/guns.h core/crates/guns-ffi/src/lib.rs core/crates/guns-ffi/tests/header.rs
branch: integration/rally-device
---
## Why
The last hot two-player run lost 17 display slots at 80 percent and two at 75 percent.
## Good looks like
Reserve one resolution step while a shared 4K TV reports serious heat. Keep instruments sharp and restore detail after stable frames when cool.
## Prove it
Exercise joining, lower resolutions, heat changes and recovery. Verify the bridge and compare the silent rally on the device.
