title: Feel the turn at your wrists in helmet view
area: world
rank: 96
size: 3h
state: done
needs: alpine-pressure
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/ core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-tools/src/drive.rs tools/qa/alpine-slide.mjs docs/game/alyeska.md
---
## Why

In helmet view the elbows stay put while the sleeves stretch to the outside pose. A push with poles can look like two stiff blue sticks. The board rider holds both hands in front regardless of stance, and the wing toggles can move beyond reach.

## Good looks like

Keep the elbows bent and arms the right length. Show the pull through both grips, the load and release of a turn, staggered board hands and the separate brakes of the wing. Preserve the path ahead, both local players and the outside view.

## Prove it

Check limb reach and contacts through linked turns, a push, a grab and a bank. Review moving hands in helmet view and compare the outside view. Ride in the browser and build for the Mac.

## Done

Runtime 6a80656c. Both near arms keep their measured lengths. The hands follow pole plants, the board stance and separate brake pulls. I inspected the two changed helmet shots among 54 views, 28 poses each at wide and phone sizes, and a 312-frame sequence. The shoulders stay below the lens and the grip stays on the nose and ski tip. Both silent Metal park contests finished 550 to 200 with no falls, collected five credits and returned by chair. One ride forced five pictures a second through a tower. A free flight predicted 41 metres long and touched down 40.9 metres out. Both screen sizes and colour schemes fit. A 100-frame resort sample averaged 60 fps. All 136 winter, 20 snow and 7 alpine rendering tests passed. Web, Mac Release, signature, lint, demo and picture checks passed. The full suite still reports scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot as on the previous two builds.
