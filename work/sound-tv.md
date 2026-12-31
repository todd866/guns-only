title: Loud enough and never tiring on a television
area: sound
rank: 206
size: 1h
state: done
needs: sound-engine
skills: sound, rust
files: core/crates/guns-audio/
---
## Why

Television speakers have no bass, and jets are mostly bass.

## Good looks like

A ten-minute flight measured through a small-speaker filter: every event stands at least 6 dB clear in some band above 250 Hz, average loudness near -24 LUFS, no peaks over -1 dB.

## Prove it

The table of measurements before and after.

## Small-speaker measurements

Two silent ten-minute renders at 3dc11ce9 and 4e5591c0, through the same television filter. Each entry is the strongest band above 250 Hz in the first half second of the cue, measured against the same sound without the cue. The comparison floor is −60 dB.

| Flight cue | Before | After |
|---|---:|---:|
| Gate passed | 16.10 dB at 4 kHz | 16.10 dB at 4 kHz |
| Gate missed | 8.44 dB at 500 Hz | 8.44 dB at 500 Hz |
| Gear unlocks | 0.53 dB at 500 Hz | 8.69 dB at 2 kHz |
| Gear locks | 3.98 dB at 1 kHz | 6.27 dB at 2 kHz |
| Touchdown | 6.67 dB at 2 kHz | 6.67 dB at 2 kHz |
| Medal | 31.16 dB at 1 kHz | 31.16 dB at 1 kHz |
| New best | 31.64 dB at 1 kHz | 31.64 dB at 1 kHz |

Both flights measured −23.84 LUFS and −8.58 dBTP through the filter. Both source peaks were −7.18 dBTP. The gear latch clears the background without turning up the whole mix. These are filtered renders, with no playback on a physical television.

## Done

The silent hear --tv renders failed the cue threshold before the change and passed afterwards. All seven flight cues now clear 6 dB. The quieter gear cue reached 6.27 dB. See the table above.
