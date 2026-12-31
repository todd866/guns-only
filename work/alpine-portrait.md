title: Give the two lift passengers distinct faces beneath their goggles
area: people
rank: 108
size: 3h
state: done
needs: alpine-chair-frame
skills: art, rust
files: core/crates/guns-app/src/wheels/winter/athlete.rs core/crates/guns-app/src/wheels/winter/athlete/chair.rs core/crates/guns-app/src/wheels/winter/athlete/goggles.rs core/crates/guns-app/src/wheels/winter/athlete/portrait.rs core/crates/guns-render/src/alpine.rs docs/game/alyeska-art.md
---
## Why

Look at both faces in chair-sway at db4e67f2. A flat patch of skin hangs below each visor. Turning the head reveals a sharp edge from cheek to neck. At split-screen distance the two people are recognisable by their kit alone.

## Good looks like

Give the existing two characters distinct profiles. Fit the lower edge of each lens over a shaped nose and cheek. Bring the soft upper edge of the gaiter round the jaw and model the shadow at the collar. Keep the helmet shell, its strap and the edge of the liner in contact as the head turns. Keep the eyes behind the lens. Make the two riders react differently to the first roller, using the existing sway and glance timing. Preserve the solver for shoulder, mitten and boot contacts.

## Prove it

Render chair-study and terminals from docs/game/alyeska-art.md with the same cameras as db4e67f2. Follow the gasket, cheek and gaiter as each rider looks away. Check both profiles at playing distance and enlarged. Repeat in clear light and a storm on the slope. The camera must never see inside the face in helmet view. Keep the restraint and pack tests passing. Compare moving bytes and frame intervals in chair and snowpack.

## Done

Runtime d1b0052b. Compared the chair with c821fc37 and the earlier db4e67f2 reference. Reviewed nine chair views, 96 frames over the first tower, 168 at the terminals and clear and storm runs. The upper seals first reached their largest offsets ten frames apart. Both riders left on tick 32770. All 160 landing samples matched. Four fitting exports had 477 correctly paired edges each. Passed 358 targeted tests including 112 athlete tests, lints, demo and seven reference pictures. Verified 75 web files, a signed Mac package and an unsigned TV package. Ten silent hardware browser trials passed. Clear split turn uploads rose from 2,836,064 to 3,057,304 bytes. Loading measured 18.6 and 18.2 ms at p95. One startup gap reached 1.5 s. No TV device timing. The full gate still fails scripted_pilots_on_keys and whoever_does_nothing_about_him_is_shot, both reproduced at c821fc37.
