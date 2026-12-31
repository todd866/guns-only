title: Start a ski run without a hitch on the first press
area: speed
rank: 90
size: 2h
state: done
needs: alpine-late-controls
skills: web, sound
files: apps/web/main.js apps/web/sound.js apps/web/test-alpine.mjs tools/qa/alpine-wake.mjs tools/qa/alpine-sound.test.mjs docs/game/alyeska.md
---
## Why

A long browser task in the sound handler can keep the first key or tap from reaching the helicopter for more than a quarter of a second.

## Good looks like

A press reaches the controls promptly. Do the costly setup while the resort opens. Keep playback locked to input, leave the rest of the game lazy, let a failed setup recover and preserve silent playtests.

## Prove it

Measure the separate costs before and after. Start with a key, a touch and a controller. Check the sound on both sides of the mute, test the first press after a pause, fly the whole charter and take the included ride.

## Done

49cfeef9c. Moved audio device setup into resort loading. Three keyboard launches per build gave median first input to frame of 144.6 ms before and 14.4 ms after. First picture median rose from 1.30 s to 1.61 s. Verified silent worklet and suspension, keyboard, emulated touch and pad, strict browser permission and fallback after early setup was refused. Flew two three-tip charters to 415 and took the skis. Cleared both gate runs, landed the wing in the ring and rode out the powered course on skis. One park check missed a jump before input. Both traced repeats landed all four grabs and scored 550 to 200. Reviewed light and dark, phone and wide views with the helicopter and canopy in frame. The 26 browser input and sound tests, 922 library tests and 81 integration tests passed along with lints, demo and seven reference views. Two previous dogfight failures remain.
