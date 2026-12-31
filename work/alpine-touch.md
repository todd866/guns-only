title: Alternate the downhill pole through linked ski turns
area: world
rank: 105
size: 2h
state: done
needs: alpine-poles
skills: rust
files: core/crates/guns-app/src/wheels/winter/traverse.rs core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/poles.rs core/crates/guns-app/src/wheels/winter/athlete/helmet.rs core/crates/guns-tools/src/drive.rs docs/game/alyeska.md
---
## Why

A skier pushes with both poles at the start, then trails both baskets through every change of edge.

## Good looks like

Swing the next basket forward, touch briefly beside the downhill ski and let the wrist follow the basket back. Alternate sides with the turn. Keep the two-pole push from rest and leave the player's steering, speed and timing alone.

## Prove it

Trace two changes of edge on a slope and check fixed contact, shaft and arm lengths and release. Watch the hands and the full skier. Check that a jump, a board and a long held turn cannot keep planting.

## Done

Runtime 7b278555. In the 32 touch pictures the first basket swings into the left side of the helmet view as the skis flatten. The next touch is on the right. From behind, the first wrist rises again before the next edge loads. The longer linked turns matched the frames before the short-turn fix.

Across starts at 8, 13 and 19 m/s the two touches held for 5 and 5, 4 and 4, then 4 and 3 physics ticks. Both views kept each tip within 0.01 mm of the same mark. The tests check both arm lengths, the 1.08 m shaft, ground clearance and an unchanged rider state during the gesture. Reversing after 24 ticks at 7 m/s still picks up the next hand from either side. The correction, jump, snowboard and two-pole push checks pass.

All 235 resort tests passed along with 20 snow physics, nine resort renderer and eight snow audio tests. The silent browser runs covered a ski push, turn and skid, a four-jump public snowboard lap and a wing landing with the chair back. Checked light and dark at phone and laptop sizes. Web and Mac release builds passed. The full check still reports the two dogfight failures recorded on alpine-chugach.
