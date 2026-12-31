title: Give the opening explorer a believable silhouette from behind
area: people
rank: 1
size: 3h
state: done
needs:
skills: Blender, character modelling, Rust
files: tools/art/explorer.py core/crates/guns-models/src/living/explorer.rs
---
## Why

In the opening split view the player spends most of the time looking at a back. The current coat, arms and legs read as stacked cylinders, the pack sits square on the spine and both feet point straight ahead. The stripes carry more of the image than the shape of the person. Start with one original young adult in practical cold-weather kit. The native game draws Shape::Explorer. Changes to the browser pilot cannot change this shot.

## Good looks like

Build a plain clay study in Blender from front, profile and rear three-quarter views. Fit it to the existing hip, knee and shoulder pivots. Give the coat a sloping shoulder, a shoulder blade under tension from the pack, a bent sleeve with compressed cloth inside the elbow and a hem that clears the thigh. Let the pack pull into the coat and sag at its base. Check the gap between the glove and the hip in silhouette. Keep the feet planted.

Bake the study into the native explorer using the Kodiak export as a starting point. Preserve the moving joint assignments, player tint and surface types. Leave the current distant mesh in place for the first comparison. Keep the TV close mesh within 4,000 triangles. Defer buckles, extra stripes and Mac-only detailing until the shape reads at couch distance.

## Prove it

Capture the same views before and after with the native guns tool. Use a fresh output directory per command.

    guns drive TV 1920x1080 seward walkers
    guns drive MAC 1920x1080 seward walkers mac
    guns drive DAY 1920x1080 seward apart day
    guns drive NIGHT 1920x1080 seward apart night

Review walk, run and swap at normal split-screen size first. Compare the blue and orange players against pavement and shadow. Check pack and face for glove and strap intersections. Compare near-back with far-back and near-front with far-front for a jump in apparent height or width. Record the triangle count and the original and revised in-game frames. A Blender render alone cannot pass this review.

## Done

Blender 5.2 builds the editable winter shell with `blender -b --factory-startup -t 1 --python-exit-code 1 -P tools/art/explorer.py -- build /tmp/Explorer.blend`. Use a fresh filename. After editing, run `blender -b /tmp/Explorer.blend -t 1 --python-exit-code 1 -P tools/art/explorer.py -- bake`. Reopening and baking reproduced the same bytes. Keep the arm property, palette names and positive object scales. The rig supplies the gloves and fasteners.

At 47643436 the TV explorer has 3,932 triangles nearby and 440 at distance. In both native quality settings the shoulders slope, the hands clear the hips and the two resting stances lead into separate strides. The distance change still drops the straps and pocket. Day and night split views keep the two team colours distinct under headlights. Three tvOS simulator journeys passed including return to a walker and driver after backing the aircraft. The full gate still fails scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot. Lints and demo passed.
