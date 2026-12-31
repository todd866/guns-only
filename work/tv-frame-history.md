title: Keep full detail on a fifty hertz television and record recent frame costs
area: speed
rank: 30
size: 2h
state: underway
needs:
skills: swift rust
files: apps/apple/Shared/Log.swift apps/apple/Shared/Game.swift apps/apple/tvOS/GameViewController.swift apps/apple/scripts/ core/crates/guns-ffi/ core/crates/guns-app/src/pace.rs core/crates/guns-app/src/screen.rs core/crates/guns-app/src/timing.rs core/crates/guns-app/src/app.rs
branch: native-driving-cadence
---
## Why

A steady fifty pictures per second sent the scene down to half size, then
back to full. Use the period from the display, independent of dropped frames.

## Good looks like

Keep full detail at the refresh rate. Still react to sustained misses.
Keep recent timing samples locally without recording controller inputs.

## Prove it

Run pace tests, the C header check and the Swift history test. Type check
the TV target. Use apps/apple/scripts/tv-frames.py with --device and a
paired device name or --log and an existing console capture.

## Review

The counters cover pictures submitted by the game. A television may do
more processing after submission. The cache holds two one MiB files and
can be reclaimed by the system. A new process starts a new session.

In the shared driving build, split the samples by activity, seat count,
display target and scale. Count a single 80 ms gap at 50 Hz as one
late picture and three missed slots. Keep the last submitted timestamp
across failed acquisitions. Give a lower scale one chance to step back
up after fifteen healthy windows. Check the report with
apps/apple/scripts/check-tv-frames.py and the cache with check-history.swift.

Replaying twenty-four one-second averages at the recorded rates
reproduced 85%, 72%, 60%, 50% and back to full under the old target.
The same averages at a declared 50 Hz kept full size. This used
uniform intervals within each sample, not a fresh hardware run.
The full gate, browser target check, cache and report tests, and
unsigned television package check passed. All 63 packaged files matched.
