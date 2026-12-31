title: Show which ski the rider catches in the air
area: people
rank: 92
size: 2h
state: done
needs: alpine-nose-profile
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/view.rs core/crates/guns-app/src/wheels/winter/athlete/helmet/sight/depth.rs
---
## Why

In the four jumps of the ski contest at 187872db, the elbow hides most of the catching glove on one and four. Two has the same problem on the right. On three the double looks like a straight tuck. In the shared run the yellow skier's raised tip and glove disappear behind the sleeve. The score accepts all four grabs.

## Good looks like

Watch the approach with the trick name covered. Tell left, right and double apart by following the hands to the tips and back. Keep both poles attached and clear of the skier. Keep the next flags in view and the legs ready to take the landing. Watch for shoulders turning past the chin or a camera jump as the grip closes.

## Prove it

Replay the paid ski contest with `tipski` and the side-by-side grabs with `ALPINE_PAIR_NOSE=1` and `snowpack`. Inspect the full approach, reach, hold, release and ride out in both views and both kinds of weather. Check the visible area of each held glove against the drawn rider, skis and poles. Check the gap to the tip through the hold. Keep the normal and switch landings, score and snowboard profile tests.

## What we tried

At 187872db, a depth check on the rendered gloves across four jumps, two riders, three frame shapes and four hold times gave 2.5–3.5 percent visibility for the single grabs. Both gloves disappeared in all 96 double views. Check each hand against the whole rider, poles and both skis. Count only the hand in question when removing triangles for the depth test.

Lifting both tips another 0.28 radians put nearly the whole catching glove in view on the first jump. In the full picture the knees went wide apart and the glove looked like a wave at the temple. Reject that pose. Let the free ski trail and keep the knee bend independent of tip pitch. One experiment with more sideways rotation helped the single in chase but broke reach, helmet clearance and head tracking. Inspect each view and unwind before relying on any measured gain.

## Done

At f826e1789 I inspected the left, right and double from both cameras, from forward and switch entries. The lifted tip and free arm now distinguish the singles with the score covered. In a forward double the hands catch ahead of the toe pieces. In a switch double the boots swing forward and the hands catch behind the brakes. The landing flags stay visible through the goggles. From behind the jacket still hides some of the grip. A camera offset hid a tip or crossed the face, so I kept the centred view.

The depth check covers 768 held gloves across riders, jumps, frame shapes and hold times. The smallest visible share was 36.1% on the singles, 44.7% on the forward double and 39.6% on switch. The palm test covers the entire hold in both directions of a switch 540. The ski print reads 180 and 92 from either end. Packed snow masks the foil highlight and the scratches differ between skis.

With the timing checks at 5ff6da2ff all seven silent hardware browser runs passed. In tipski and grabs each rider won 550 to 200 without falling. In switchski the skier landed four half turns and won 1,870 to 1,485. With ALPINE_PAIR_NOSE=1 the ski glove and board nose both show in snowpack in clear and snowy weather. I checked the helmet release and the phone view. Summit Dive cleared eleven gates and paid once after the ski finish. Earlier runs under heavy load missed an input window and timed out over the valley. The checks now use game time and verify progress across the valley.

The 332 winter checks, 913 workspace library tests, lints, demo, seven reference comparisons and web, Mac and unsigned television builds passed. The full gate still stops at two unrelated dogfight failures, scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot.
