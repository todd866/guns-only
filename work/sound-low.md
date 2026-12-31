title: Low over a river
area: sound
rank: 204
size: 2h
state: done
needs: sound-engine life-engine
skills: rust, sound
files: core/crates/guns-audio/
---
## Why

What the ground does to the sound is half of feeling low.

## Good looks like

The jet's own noise coming back from hills and trees, stronger when low and near, and the thump of crossing a ridge. Subtle: nobody should be able to name it.

## Prove it

The same pass at 200 and 2,000 ft written to files and compared.

## Done

Rendered the same eight seconds at 200 and 2,000 ft with the flight bank (hear FOLDER river). The crest measured -25.1 and -25.3 LUFS. On a level pass across the Alaska height map near Knik, the low run picked up the ridge and banks, the high run neither. Focused standalone tests passed for direction, altitude, camera distance, aircraft, callback sizes and zero allocations. Legacy and current test traces rendered byte-identical WAVs. The app type-checked against cached dependencies. No playback. Full workspace checks still pending.
