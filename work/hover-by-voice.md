title: Hold still, by voice alone
area: helicopters
rank: 60
size: 3h
state: underway
needs: helicopter-flight mission-engine
skills: rust, flight
files: core/crates/guns-app/src/mission/list.rs core/crates/guns-app/src/mission/
story: chapter-05 radio checks
branch: native-helo-2
---
## Why

The pilot can't see the hook. They can only do what the voice in the door says.

Built on branch native-helo-2: two scenes, on every device, with the plain words. On a Tesla T4 its pictures take 5.5 ms at the Mac setting, as long as the jet's steady view.

## Good looks like

"Forward two. One. Stop." The calls come from the real distance and drift, one breath each, and every movement called is ended aloud (`facts.md`). Drift too far and the operator stops and starts again. Playable with one thumb.

## Prove it

Script flies steady, drifts, and does nothing; each ends well. The calls printed with the true offsets beside them.
