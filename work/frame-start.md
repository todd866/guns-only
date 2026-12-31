title: Trace a TV launch to its first display tick
area: world
rank: 99
size: 1h
state: underway
needs: free-flick
skills: swift python
files: apps/apple/Shared/Game.swift apps/apple/Shared/Log.swift apps/apple/tvOS/GameViewController.swift apps/apple/scripts/check-history.swift apps/apple/scripts/check-tv-frames.py apps/apple/scripts/tv-frames.py
branch: integration/rally-device
---
## Why
The renderer can finish warming up without producing a frame sample. Older sessions must not stand in for a new run.
## Good looks like
Record the native scene and display link transitions through the first returned frame, without controller or player data. Respect inactive scenes.
## Prove it
Test history filtering and session isolation. Build a signed TV package, check the installed revision and compare the launch console against the device cache.
