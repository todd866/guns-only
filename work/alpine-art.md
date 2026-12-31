title: Set the visual target for a complete run at Refinery Park
area: testing
rank: 99
size: 1h
state: done
needs: alpine-saddle
skills: art, python
files: docs/game/alyeska-art.md docs/game/alyeska.md tools/qa/alpine-art.py work/alpine-handwear.md work/alpine-sunlight.md work/alpine-snowpack.md work/alpine-treeline.md work/alpine-sightline.md
---
## Why

The current game passes movement checks while the clothing, trail and background still look unfinished.

## Good looks like

Pick one playable run and identify the visible defects in matched views. Set the work order, reference, hardware budgets and visual review before extending new art across the mountain.

## Prove it

Capture the existing run at 1920 by 1080. Inspect the actual frames and prepare a repeatable comparison. Check every planned job against the current engine and project budgets.

## Done

Rendered all 59 standard TV-profile winter shots at 1920 by 1080 from runtime fe99f8bd in software. Reviewed 20 frames and inspected the grab and ski tip at full size. Polygonal cuffs and fingers are visible, the far slope blends into the valley, and the three HUD backplates occupy about 23 percent of park. The report linked all eleven selected images, matched eleven identical pairs, refused wrong-size and missing files, incomplete pair arguments and overwrites. Five open jobs cover the landing view, fitted handwear, material response, snow contact and valley depth. These are targets for future runtime changes. Hardware acceptance for the new art remains open.
