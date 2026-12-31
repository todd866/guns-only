title: Spend the extra face detail where a player can see it
area: people
rank: 109
size: 2h
state: open
needs: alpine-portrait
skills: rust, art
files: core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/portrait.rs core/crates/guns-app/src/wheels/winter/athlete/distance.rs core/crates/guns-app/src/wheels/winter/view.rs docs/game/alyeska-art.md
---
## Why

Compare c821fc37 and d1b0052b in the timed snowpack runs. In the clear split turn the median upload across both panes increased from 2,836,064 to 3,057,304 bytes per frame. The profile is useful on the chair. On a distant rider only the helmet and lens are readable.

## Good looks like

Count which heads are drawn per pane and shadow pass and record their height on screen. Keep the near profile and the current public skier distance levels. Use fewer vertices where the nose, strap binding and fleece no longer resolve. Preserve the outline, lens colour, head reaction and helmet view of a neighbour. Check the back of the head too. Avoid a sudden change when a rider tucks, crosses a threshold or looks back. Keep physics and shadow placement fixed.

## Prove it

Compare d1b0052b with the candidate at the same screen size. Report bytes per head, frequency and total per pane, then repeat chair and snowpack in both orders. The total median upload should fall on both split turns without a rise on either chair sample. Inspect consecutive frames during approach, passing and separation. Require the same contacts, restraint clearance and helmet sightlines. Include both frame percentiles even on slower runs.
