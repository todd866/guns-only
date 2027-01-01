title: One page for every ride on the ski hill
area: pages
rank: 120
size: 3h
state: done
branch: sub/skipage
skills: rust, words
files: core/crates/guns-app/src/wheels/winter/page.rs
---
## Why
A rider should be able to change kit or cameras and still know where to look for the next gate, speed and time.

## Good looks like
One ticket at the start and finish. During the run the next thing is at the left, the clock at the right and a single short instruction low in the middle. Both people can see their own instruments. The snow, riding and scores stay the same.

## Prove it
From core run `./gpu-env target/quick/guns winter target/hill 1280x720 pages`. Add `tv pair` or `helmet`, or use `touch` at 390x844 and 844x390.

The original desktop sheet showed full bars above and below the rider. The park and powered wing used different corners for speed. The first new pictures show the gate needle under its distance and the park timing window below the landing. The four jumps and the lift key fit beside the board at the finish.

The chair study disconnected the rider who stayed on the lift, silencing their cable. With both pads present the two probes reached the same unload tick, 32770. The study saved nine pictures.

## Picture review
I looked through the scripted rides at 1280×720 from behind and in the helmet, in two panes at 1280×720 and with the remote at 1920×1080. I checked the phone at 390×844 and 844×390 with the glass edges set. The tour rides thirteen routes across the ten kits and saves a sheet alongside the individual pictures.

- On the television the first flare cue covered the ski tips. Lowering it left a gap above the cue. In the helmet the timing line crosses the board during a grab. The landing stays clear and the line stays in the same place in both cameras.
- In two panes each clock and gate fits on its own side. The reconnect prompt sits above the second rider. Neither the first rider nor the second disappears behind it.
- On the upright phone the first tickets covered boots and machinery. Moving those tickets up left the whole rider or vehicle visible. On the wide phone Reset touched the top of the four-jump result. It now sits across from the card. The four scores and Lift are separate and legible.
- The lift shows its name, remaining minutes and seconds, Skip and View. In the chair study both riders are visible together.

The phone now reads the same rectangles it draws for kit, run, rival or client, Start, grab choice, Accept, View, Reset, Exit, rating and the lift. The second finger still has to start and finish on the same offer. Reset leads back to the start where Exit is available. The pause menu has Leave. The early race gap and wing gap use the trailing rider's pace until a shared time is available.

## Checks
From core, the final runs were

- `cargo test --locked --profile quick -p guns-app -p guns-tools` with 1921 passed, 24 ignored and no failures.
- `cargo clippy --locked --all-targets -p guns-app -p guns-tools -- -D warnings` finished cleanly.
- `cargo clippy --locked --package guns-web --target wasm32-unknown-unknown -- --deny warnings` finished cleanly.

The word list gained kph. Winter tests now read the shorter flare and recovery cues, the wind component along the flight and the part that clipped a gate. Start and park layout tests follow the new cards and protect the middle in the helmet. The old sign and its lettering measurements went away together. The front, player view, drive, rally, save, first drive and couch tests were left alone.

These were software pictures and headless tests. A couch check on the device remains. The full gate reads private material outside the worktree and was left to the lead.

## Since
The start ticket had two lines in one row. Now that row says what there is to do and what is in the pocket, and the price of the lift stands on the button that spends it. The dial reads MPH, as on the road up here. Requests and offers are in whole miles inside the same limits.

Left: when both players are guides the two inner guests stand in the same place at the start (each is 1.55 m from a guide, and the guides are 3.2 m apart).
