title: Let the player see the nose grab on a straight jump
area: people
rank: 93
size: 2h
state: done
needs: alpine-stance
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/athlete/spin.rs
---
## Why

On the first and fourth jumps in the browser grabs run at a591d262, the nose points away along the camera axis. The blue tail, one boot and the rider’s back form a single upright shape. The front leg hides the reaching glove. Both grabs earn full points, and the same problem is visible at 80c90bee.

## Good looks like

Watch at playing size with the score covered. Read the lifted nose, the lead hand on the tip, both feet and the space between the knees. Follow the next landing through the entire move. Keep the helmet grip attached, the free arm bent and the shoulders moving. Avoid an abrupt camera swing when the hand closes or releases.

## Prove it

Compare grabs one and four with the tail on two and Indy on three. Replay a short reach, a held nose and a release in regular and switch for both riders. Measure the visible hand and projected binding separation in the chase view. Keep the same simulation, scores, grip tests and camera continuity checks. Review the full approach, release and landing in both cameras and the side-by-side ride in snow.

## Done

Game 187872db9. In the old chase frame the glove disappeared and one boot hid the other. Saw both boots, the lifted nose and lead hand on jumps one and four, and followed the same flags through release and touchdown. Compared the tail on two and Indy on three. The switch pose is less clear against trees and the long hold still looks stiff. Sampled both 136-frame replays, the short reach, 52 matched moments, and two controllers in clear and falling snow. At least 58.6 percent of the glove was visible across 192 chase samples. The park contest ended 550 to 200 with no falls. All six silent browser journeys and 848 library tests passed. The full gate still fails the two existing dogfight cases. The separate ski failure is recorded in alpine-ski-tips.
