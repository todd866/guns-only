title: Walk the apron, race past the forest and free the valley drakes
area: world
rank: 15
size: 4h
state: underway
branch: native-raptor-view
needs:
skills: rust, graphics, web
files: core/crates/guns-app/src/storm.rs apps/spellrun/
---
## Why
Start with a pilot walking past real aircraft. At the far side of the field the ordinary world starts to change. A child can fly out and lift a spell without shooting people.

## Good looks like
A fresh visit to the web game opens on the north apron. Saved flights and explicit destinations go straight through. WASD walks. Q and R turn the view. Enter flies, or boards the kart beside it. E goes straight to the race. Drag on the left to walk and on the right to look. The project pilot comes from living-world revision a1e85b2f. The web pack takes its jet and paint from the same files as the flight simulator.

The apron is a separate WebGL scene. Opening a flight loads the main simulator. Walking on the apron does not move a pilot in the native Alaska map. The first flight still opens as usual on Apple devices.

## Storm Wings
Fly 225 metres from the start to meet the valley drakes. Returning to the inner circle clears all encounters. Turn the nose to put the blue marks round one. Hold Space on keys or A on a pad. On touch or a remote the player flies and the bolts fire on their own. Two hits break a spell. Losing the shield starts that wave again. Bolts only interact with the drakes and the shield.

## Kart trials
Race five others for three laps. Use the arrows to drive, hold Shift through a bend and let go to boost. Cast with Space. Tailwind speeds you up, Briar leaves a trap, Ward absorbs a hit and Frost chases the kart ahead. On a pad use the triggers, right shoulder and A. Touch has automatic throttle. The grid stays clear of pickups. Suspended rock appears beyond the tree line.

## Prove it
Use the picture tool with `go OUT canyon-storm 1280x720 1`. The first frame looks out over the field. In the third cockpit capture the drakes bank over the runway. On M5 Metal the scripted flight freed five by then. Tests cover breaking a spell, starting another wave and losing the shield without breaking the aircraft.

Run `node --test apps/spellrun/test/race.test.mjs`. Headless Chromium on M5 Metal covered walking to the kart, stopping beside it, boarding, pausing, flying again and opening the helicopter. The standalone race finished three laps and restarted. Laptop and phone captures exercise the two aspect ratios and touch controls.

## What still sets the quality limit
Keep a fixed set of daylight, overcast and low-sun captures at eye height and from the chase camera. At each camera, compare the same seed and pose. The apron still needs better skinning at the elbows, less angular fir silhouettes, a higher detail hangar kit and a continuous transition to the simulator. Keep the apron physically ordinary in every version.

For the next material pass, work from authorised reference photos of concrete, painted metal and rubber. Build matching albedo, normal and roughness maps at measured scale. Remove baked shadows and check the material at glancing angles under two sun positions. [Ubisoft La Forge](https://www.ubisoft.com/en-us/studio/laforge/news/1i3YOvQX2iArLlScBPqBZs/generative-base-material-an-opensource-prototype-for-pbr-material-estimation-debuting-at-siggraph-asia-2025) describes a prototype for estimating these maps. The current apron uses procedural surface variation.

For walking, record a small set of licensed starts, stops and turns. Compare sole contact and foot slide across the same walk before investing in learned clip selection. [Ubisoft's production account](https://news.ubisoft.com/en-gb/article/27176jslYNMPt7vBfCaRQ1) explains why the capture library matters. [Epic's Electric Dreams sample](https://dev.epicgames.com/documentation/en-us/unreal-engine/electric-dreams-environment-in-unreal-engine) shows how to keep art-directed landmarks while scattering the supporting vegetation procedurally.
