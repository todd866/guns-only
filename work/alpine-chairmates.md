title: Let dangling skis and boards swing past the tower
area: world
rank: 97
size: 2h
state: done
needs: alpine-sleeves
skills: rust, web
files: core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/ core/crates/guns-app/src/wheels/winter/lift.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-tools/src/drive.rs docs/game/alyeska.md
---
## Why

The chair rocks over the wheels, but the passenger and skis are rigidly attached to the bench. Two sideways boards can overlap on the way up.

## Good looks like

Keep the hips on the cushion and the hands on the legs. Let the eyes settle before the equipment. A board hangs from the front binding, clear of the other passenger. The upright tram passenger stays on the cabin floor.

## Prove it

Sample the crossing at different picture rates. Check arm and leg lengths, binding contact, separation on a shared chair and the view through the tower. Play a park contest and ride back to the start.

## Done

Runtime 1acf9778. Each of the three rollers drives a damped response through the shins and back. Front boots stay in their bindings, rear boots swing freely, arms keep both lengths and the hands stay on the lap. Checked the response from 5 to 120 fps. In 55 offscreen views only the three chair pictures changed, plus a new pair. The two hanging boards stay apart and above the lift readout in both panes through the four-second crossing. Inspected both sports on phone and laptop in light and dark. Both silent Metal park runs scored 550 to 200 without a fall, collected five credits and returned from the chair. The slow crossing spanned seven pictures, the other 37. A 100-frame resort sample averaged 60.1 fps. Web and signed Mac Release built. All 141 winter, 20 snow and 7 alpine rendering tests passed. Lints, picture checks and demo passed. The full suite reports the same two dogfight failures as before, scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
