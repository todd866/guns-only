title: Landing with keys comes down firm
area: teaching
rank: 210
size: 3h
state: open
needs:
skills: rust, flying
files: core/crates/guns-app/src/hands.rs core/crates/guns-app/src/runway.rs core/crates/guns-app/tests/play.rs
---
## Why

Whoever lands by hand at a keyboard comes down at more than 3 metres a second and is graded in the sixties, however well they follow the
marks. Keys are how many people first meet the game.

## What was found

Thirty-two landings each, begun a quarter of a second apart, by a hand that follows the marks: the F-22 of before had a mean grade of 63 and
reached 70 in 14 of them; the F-15EX has 62 and reaches 70 in 7. So the jet is not what makes it hard. The test
`landing_practice_can_be_flown_from_the_keyboard_and_again` asks for 70 from one start, which used to be a good one and now is not. It is left
as it is and fails until this is done. The hand in that test also pushes the nose down for a second when it is told to flare.

Two things cost the grade. The speed swings five to eight knots either side of the mark, because a tap of the power key moves the lever a long
way and the engines follow late; the landing falls anywhere in the swing. And a held pull key takes a second to break the descent.

## Good looks like

A tap of the power key near the runway is a small change, and a held pull in the flare breaks the descent in time. Nothing changes for the
other devices, in a fight, or for the marks and the grade.

## Prove it

The same thirty-two landings: a median of 80 or more, and none under 60. `tests/play.rs` and `tests/landing.rs` pass unchanged.
