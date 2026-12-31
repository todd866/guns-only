title: Keep the car in frame across a slide and over a crest
area: world
rank: 93
size: 2h
state: underway
needs: rally-couch
skills: rust graphics
files: core/crates/guns-app/src/wheels/view.rs
branch: native-rally-couch
---

## Why

The chase view lags behind on a long slope, jumps as a slide
crosses walking speed and can lose the car behind a high bank.

## Good looks like

Let the suspension work under a steady camera. Keep the car
in shot on a grade. Ease out of following the slide as the car
spins. A cut to the seat at speed should feel steady too.

## Prove it

Measure the boom through a washboard, a grade and a landing at
three display rates. Cross both slide thresholds in both directions.
Check the view over a bank, including a sideways glance. Drive
the stage from the chase view and inspect each picture.

## Review

At 30, 60 and 120 Hz the four centimetre corrugations moved the
camera by less than 1.6 centimetres after settling. The long descent
stayed within a centimetre and the landing within thirty. At all
five marks in the software replay the car stays clear of the arch
or bend signs. The hillside still shows the road beyond the crest.
The clock at the finish still reads 2:45.7.
