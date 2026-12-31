title: Hear a soft wingtip, brake pressure and line tension in a dive
area: world
rank: 90
size: 2h
state: done
needs: alpine-canopy
skills: rust, sound, web
files: core/crates/guns-app/src/wheels/winter/ core/crates/guns-audio/src/ core/crates/guns-audio/tests/sound.rs core/crates/guns-audio/examples/hear.rs apps/web/test-alpine.mjs tools/qa/alpine-descent.mjs tools/qa/alpine-input.mjs tools/qa/alpine-grabs.mjs
---
## Why

An inflated wing always beats at the same rate for a given ground speed. Steering, flaring and a soft tip in a gust all sound alike.

## Good looks like

Line noise follows relative airspeed. A soft tip flaps on its side and a pulled toggle changes the sound before the pilot banks. A deep flare, release and clean glide are distinct. Folding the wing stops those voices.

## Prove it

Measure stereo, spectra, peaks and pause at device rates. Check old captures. Exercise the controls in a silent browser and finish the stunt course.

## Done

Runtime 5b80a83d. 99 winter tests, 5 snow audio tests at device rates, offline cue replay and worklet parity passed. Rendered 10 seconds of a storm flight at 48 kHz, 24 bit with a true peak of -10.7 dB. Silent Metal Skyline and wing flights passed, as did sled and ski recovery after fixing test sampling. Web entry and Mac package and signature checked. Lints, demo and pictures passed. Full suite retains the two dogfight failures.
